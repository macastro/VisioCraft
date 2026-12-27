//! The agent: a conversation that calls tools until it answers. Pure state plus a [`run`] loop
//! over a [`Transport`], so the CLI runs it inline and the desktop app on a worker thread.

use serde_json::{Value, json};
use visiocraft_engine::Session;

use crate::providers::{Format, Provider, endpoint, provider};
use crate::tools::{Mode, execute, specs};
use crate::transport::{HttpRequest, Transport};
use crate::wire::{Message, Reply, Role, StreamState, ToolCall, request_body, text_calls};

/// Assistant settings.
#[derive(Clone, Debug)]
pub struct Settings {
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    /// The key for this run (never stored by the agent).
    pub key: Option<String>,
    pub mode: Mode,
    pub max_steps: usize,
    /// Stop when input + output tokens exceed this.
    pub budget_tokens: u64,
    /// Send images of regions to models with vision (off by default: cost and privacy).
    pub vision: bool,
    pub stream: bool,
    /// The model writes tool calls as text (local models without native tool calling).
    pub text_tools: bool,
    /// USD per million input / output tokens, for the cost counter.
    pub price: (f64, f64),
    /// Answer in this language.
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            provider: "openai".into(),
            model: String::new(),
            base_url: None,
            key: None,
            mode: Mode::Propose,
            max_steps: 24,
            budget_tokens: 600_000,
            vision: false,
            stream: false,
            text_tools: false,
            price: (0.0, 0.0),
            language: "es".into(),
        }
    }
}

/// What happened during a run (for the pane and the CLI).
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Text(String),
    Tool { name: String, ok: bool, summary: String },
    Waiting(f64),
    Usage { input: u64, output: u64, cost: f64 },
    Error(String),
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Answer(String),
    /// Quota exhausted (429): the conversation is kept and can continue.
    Resumable(String),
    Stopped,
}

const SYSTEM: &str = "You are the assistant inside VisioCraft, a diagramming and whiteboard app. Think in graphs, not pixels: \
to create or rework a diagram, call propose_graph with nodes (each with a shape kind such as process, decision, terminator, data, class, table, state, topic) \
and edges (with labels for decision branches), and let VisioCraft pick shapes, lay them out and route connectors. \
Use import_as_code if you have Mermaid/PlantUML/DOT. Use propose_changes for targeted edits (text, data, colours, connections) with typed commands; \
never invent parameters — errors name the field. Read compactly: diagram_summary first, then graph_view or query_shapes; don't ask for everything. \
Check your work with validate. When done, answer briefly in the user's language, saying what you changed.";

/// A conversation with the model.
#[derive(Clone)]
pub struct Agent {
    pub settings: Settings,
    pub messages: Vec<Message>,
    pub steps: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// Characters of an earlier tool result kept when the conversation goes on.
const OLD_RESULT: usize = 600;

fn system_prompt(settings: &Settings) -> String {
    let mut system = SYSTEM.to_string();
    system.push_str(&format!(" Answer in language `{}`.", settings.language));
    if settings.text_tools {
        system.push_str(" To call a tool, write a JSON object {\"tool\": \"name\", \"arguments\": {…}} and stop; you will get the result.");
    }
    system
}

fn user_turn(context: &str, prompt: &str) -> Message {
    Message::new(Role::User, format!("{prompt}\n\n[Current drawing]\n{context}"))
}

impl Agent {
    pub fn new(settings: Settings, context: &str, prompt: &str) -> Agent {
        let messages = vec![Message::new(Role::System, system_prompt(&settings)), user_turn(context, prompt)];
        Agent { settings, messages, steps: 0, input_tokens: 0, output_tokens: 0 }
    }

    /// The next question of the same conversation. Steps and the token budget start again; the
    /// results tools gave before are shortened and old pictures dropped, since the drawing has
    /// moved on and is described afresh.
    pub fn follow_up(&mut self, settings: Settings, context: &str, prompt: &str) {
        self.messages.retain(|m| m.role != Role::Assistant || !m.content.is_empty() || !m.tool_calls.is_empty());
        for m in &mut self.messages {
            m.image = None;
            if m.role == Role::Tool && m.content.chars().count() > OLD_RESULT {
                m.content = m.content.chars().take(OLD_RESULT).chain("…".chars()).collect();
            }
        }
        if let Some(m) = self.messages.first_mut().filter(|m| m.role == Role::System) {
            m.content = system_prompt(&settings);
        }
        self.settings = settings;
        self.messages.push(user_turn(context, prompt));
        (self.steps, self.input_tokens, self.output_tokens) = (0, 0, 0);
    }

    pub fn provider(&self) -> Result<&'static Provider, String> {
        provider(&self.settings.provider).ok_or_else(|| format!("unknown provider `{}`", self.settings.provider))
    }

    pub fn cost(&self) -> f64 {
        (self.input_tokens as f64 * self.settings.price.0 + self.output_tokens as f64 * self.settings.price.1) / 1e6
    }

    /// The next request (with or without tools).
    pub fn request(&self, with_tools: bool) -> Result<HttpRequest, String> {
        let p = self.provider()?;
        let base = self.settings.base_url.clone().unwrap_or_else(|| p.base_url.to_string());
        let model = if self.settings.model.is_empty() { p.default_model.to_string() } else { self.settings.model.clone() };
        let tools = if with_tools && !self.settings.text_tools { specs(self.settings.mode, self.settings.vision) } else { vec![] };
        let mut msgs = self.messages.clone();
        if with_tools && self.settings.text_tools {
            let list: Vec<String> = specs(self.settings.mode, self.settings.vision)
                .iter()
                .map(|t| format!("- {}: {} params {}", t.name, t.description, t.schema))
                .collect();
            if let Some(m) = msgs.first_mut() {
                m.content.push_str(&format!("\nTools:\n{}", list.join("\n")));
            }
        }
        let body = request_body(p.format, &model, &msgs, &tools, self.settings.stream, 8192);
        let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        if let Some(k) = &self.settings.key {
            match p.format {
                Format::Anthropic => {
                    headers.push(("x-api-key".into(), k.clone()));
                    headers.push(("anthropic-version".into(), "2023-06-01".into()));
                }
                _ => headers.push(("Authorization".into(), format!("Bearer {k}"))),
            }
        }
        Ok(HttpRequest { url: endpoint(p, &base), headers, body })
    }

    /// Records the model's reply; returns the tool calls to run (empty = it answered).
    pub fn on_reply(&mut self, mut reply: Reply) -> Vec<ToolCall> {
        self.input_tokens += reply.input_tokens;
        self.output_tokens += reply.output_tokens;
        if reply.tool_calls.is_empty() && self.settings.text_tools {
            reply.tool_calls = text_calls(&reply.text);
        }
        let mut m = Message::new(Role::Assistant, reply.text.clone());
        m.tool_calls = reply.tool_calls.clone();
        self.messages.push(m);
        reply.tool_calls
    }

    /// Records a tool's result.
    pub fn on_tool_result(&mut self, call: &ToolCall, result: String) {
        if self.settings.text_tools {
            self.messages.push(Message::new(Role::User, format!("[result of {}]\n{result}", call.name)));
        } else {
            let mut m = Message::new(Role::Tool, result);
            m.tool_call_id = Some(call.id.clone());
            self.messages.push(m);
        }
    }
}

/// Seconds to wait after a 429: `Retry-After`, or a reset time, else 20.
fn retry_after(resp: &crate::transport::HttpResponse) -> f64 {
    resp.header("retry-after")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .or_else(|| resp.header("x-ratelimit-reset-requests").and_then(|v| v.trim_end_matches('s').parse::<f64>().ok()))
        .unwrap_or(20.0)
        .clamp(1.0, 120.0)
}

/// Sends one request, waiting out rate limits (up to three times); streams text to `on_event`.
fn exchange(agent: &Agent, t: &mut dyn Transport, with_tools: bool, on_event: &mut dyn FnMut(Event)) -> Result<Result<Reply, String>, String> {
    let req = agent.request(with_tools)?;
    let format = agent.provider()?.format;
    for _attempt in 0..4 {
        let mut stream = StreamState::default();
        let streaming = agent.settings.stream;
        let resp = {
            // Each piece is told as it arrives, not at the end.
            let mut on_line = |line: &str| {
                if streaming && let Some(data) = line.strip_prefix("data:") {
                    stream.feed(format, data.trim(), &mut |t| on_event(Event::Text(t.to_string())));
                }
            };
            t.post(&req, &mut on_line)?
        };
        if resp.status == 429 {
            let wait = retry_after(&resp);
            on_event(Event::Waiting(wait));
            t.sleep(wait);
            continue;
        }
        if resp.status >= 400 {
            let detail: String = resp.body.chars().take(400).collect();
            return Err(format!("HTTP {}: {detail}", resp.status));
        }
        if streaming {
            return Ok(Ok(stream.finish()));
        }
        let body: Value = serde_json::from_str(&resp.body).map_err(|e| format!("bad JSON from the provider: {e}"))?;
        return Ok(crate::wire::parse_reply(format, &body));
    }
    Ok(Err("rate limited (429) after retries".into()))
}

/// A compact description of the drawing for the first message.
pub fn context(s: &mut Session) -> String {
    let summary = s.run("diagram.summary", &json!({})).unwrap_or_default();
    let mut ctx = summary.to_string();
    let sel: Vec<u64> = s.selection.iter().map(|i| i.0).collect();
    if !sel.is_empty() {
        ctx.push_str(&format!("\nSelected shape ids: {sel:?}"));
    }
    ctx
}

/// Runs the agent to an answer. In Edit mode the turn is one undo step; the user's page and
/// selection are restored.
pub fn run(
    s: &mut Session,
    agent: &mut Agent,
    t: &mut dyn Transport,
    on_event: &mut dyn FnMut(Event),
    stop: &dyn Fn() -> bool,
) -> Result<Outcome, String> {
    let page = s.page;
    let selection = s.selection.clone();
    let depth = s.undo_depth();
    let outcome = run_inner(s, agent, t, on_event, stop);
    if agent.settings.mode == Mode::Edit {
        s.merge_undo_since(depth, "Asistente");
    }
    if s.doc.page(page).is_some() {
        s.page = page;
    }
    s.selection = selection.into_iter().filter(|i| s.shape(*i).is_some()).collect();
    on_event(Event::Usage { input: agent.input_tokens, output: agent.output_tokens, cost: agent.cost() });
    outcome
}

fn run_inner(
    s: &mut Session,
    agent: &mut Agent,
    t: &mut dyn Transport,
    on_event: &mut dyn FnMut(Event),
    stop: &dyn Fn() -> bool,
) -> Result<Outcome, String> {
    while agent.steps < agent.settings.max_steps {
        if stop() {
            return Ok(Outcome::Stopped);
        }
        if agent.input_tokens + agent.output_tokens > agent.settings.budget_tokens {
            on_event(Event::Error("token budget reached".into()));
            break;
        }
        agent.steps += 1;
        let reply = match exchange(agent, t, true, on_event)? {
            Ok(r) => r,
            Err(e) if e.contains("429") => return Ok(Outcome::Resumable(e)),
            Err(e) => return Err(e),
        };
        if !reply.text.is_empty() && !agent.settings.stream {
            on_event(Event::Text(reply.text.clone()));
        }
        let calls = agent.on_reply(reply.clone());
        if calls.is_empty() {
            return Ok(Outcome::Answer(reply.text));
        }
        for c in calls {
            let (ok, result) = execute(s, agent.settings.mode, &c);
            let summary: String = result.chars().take(160).collect();
            on_event(Event::Tool { name: c.name.clone(), ok, summary });
            // Images go back as a user message for models with vision.
            if c.name == "view_region"
                && ok
                && let Ok(v) = serde_json::from_str::<Value>(&result)
                && let Some(img) = v.get("image_png_base64").and_then(Value::as_str)
            {
                agent.on_tool_result(&c, "image attached below".into());
                let mut m = Message::new(Role::User, "Region image:");
                m.image = Some(img.to_string());
                agent.messages.push(m);
                continue;
            }
            agent.on_tool_result(&c, result);
        }
    }
    // Out of steps or budget: one last turn without tools, to summarize.
    agent.messages.push(Message::new(Role::User, "Stop using tools now and summarize briefly what you did and what is left."));
    match exchange(agent, t, false, on_event)? {
        Ok(r) => {
            let text = r.text.clone();
            agent.on_reply(Reply { tool_calls: vec![], ..r });
            Ok(Outcome::Answer(text))
        }
        Err(e) => Ok(Outcome::Resumable(e)),
    }
}

/// The provider's model list.
pub fn models(p: &Provider, key: Option<&str>, base: Option<&str>, t: &mut dyn Transport) -> Result<Vec<String>, String> {
    let base = base.unwrap_or(p.base_url).trim_end_matches('/');
    let url = format!("{base}{}", p.models_path);
    let mut headers = vec![];
    if let Some(k) = key {
        match p.format {
            Format::Anthropic => {
                headers.push(("x-api-key".to_string(), k.to_string()));
                headers.push(("anthropic-version".to_string(), "2023-06-01".to_string()));
            }
            _ => headers.push(("Authorization".to_string(), format!("Bearer {k}"))),
        }
    }
    let resp = t.get(&url, &headers)?;
    if resp.status >= 400 {
        return Err(format!("HTTP {}", resp.status));
    }
    let v: Value = serde_json::from_str(&resp.body).map_err(|e| e.to_string())?;
    let list = v.get("data").or(v.get("models")).and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(list.iter().filter_map(|m| m.get("id").or(m.get("name")).and_then(Value::as_str).map(String::from)).collect())
}
