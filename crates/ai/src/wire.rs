//! Messages and the three wire formats: building requests and parsing replies (whole or
//! streamed as server-sent events). No I/O here.

use serde_json::{Value, json};

use crate::providers::Format;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

/// A tool call from the model.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}

/// A conversation message.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub tool_call_id: Option<String>,
    /// A PNG (base64) attached for models with vision.
    pub image: Option<String>,
}

impl Message {
    pub fn new(role: Role, content: impl Into<String>) -> Message {
        Message { role, content: content.into(), tool_calls: vec![], tool_call_id: None, image: None }
    }
}

/// A tool the model may call.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub schema: Value,
}

/// A parsed reply.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

fn chat_messages(msgs: &[Message]) -> Vec<Value> {
    msgs.iter()
        .map(|m| match m.role {
            Role::System => json!({"role": "system", "content": m.content}),
            Role::User => match &m.image {
                Some(img) => json!({"role": "user", "content": [{"type": "text", "text": m.content}, {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{img}")}}]}),
                None => json!({"role": "user", "content": m.content}),
            },
            Role::Assistant => {
                let mut v = json!({"role": "assistant", "content": m.content});
                if !m.tool_calls.is_empty() {
                    v["tool_calls"] = Value::Array(
                        m.tool_calls.iter().map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.args.to_string()}})).collect(),
                    );
                }
                v
            }
            Role::Tool => json!({"role": "tool", "tool_call_id": m.tool_call_id, "content": m.content}),
        })
        .collect()
}

fn responses_input(msgs: &[Message]) -> Vec<Value> {
    let mut out = Vec::new();
    for m in msgs {
        match m.role {
            Role::System => out.push(json!({"role": "system", "content": m.content})),
            Role::User => match &m.image {
                Some(img) => out.push(json!({"role": "user", "content": [{"type": "input_text", "text": m.content}, {"type": "input_image", "image_url": format!("data:image/png;base64,{img}")}]})),
                None => out.push(json!({"role": "user", "content": m.content})),
            },
            Role::Assistant => {
                if !m.content.is_empty() {
                    out.push(json!({"role": "assistant", "content": m.content}));
                }
                for c in &m.tool_calls {
                    out.push(json!({"type": "function_call", "call_id": c.id, "name": c.name, "arguments": c.args.to_string()}));
                }
            }
            Role::Tool => out.push(json!({"type": "function_call_output", "call_id": m.tool_call_id, "output": m.content})),
        }
    }
    out
}

fn anthropic_messages(msgs: &[Message]) -> (String, Vec<Value>) {
    let system = msgs.iter().filter(|m| m.role == Role::System).map(|m| m.content.clone()).collect::<Vec<_>>().join("\n\n");
    let mut out: Vec<Value> = Vec::new();
    for m in msgs.iter().filter(|m| m.role != Role::System) {
        let (role, block) = match m.role {
            Role::User => (
                "user",
                match &m.image {
                    Some(img) => vec![
                        json!({"type": "text", "text": m.content}),
                        json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": img}}),
                    ],
                    None => vec![json!({"type": "text", "text": m.content})],
                },
            ),
            Role::Assistant => {
                let mut b = Vec::new();
                if !m.content.is_empty() {
                    b.push(json!({"type": "text", "text": m.content}));
                }
                for c in &m.tool_calls {
                    b.push(json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.args}));
                }
                ("assistant", b)
            }
            Role::Tool => ("user", vec![json!({"type": "tool_result", "tool_use_id": m.tool_call_id, "content": m.content})]),
            Role::System => continue,
        };
        // Consecutive same-role messages merge (tool results after a multi-call turn).
        match out.last_mut() {
            Some(last) if last["role"] == role => {
                if let Some(arr) = last["content"].as_array_mut() {
                    arr.extend(block);
                }
            }
            _ => out.push(json!({"role": role, "content": block})),
        }
    }
    (system, out)
}

/// The JSON body for a request.
pub fn request_body(format: Format, model: &str, msgs: &[Message], tools: &[ToolSpec], stream: bool, max_tokens: u32) -> Value {
    match format {
        Format::ChatCompletions => {
            let mut b = json!({"model": model, "messages": chat_messages(msgs), "stream": stream});
            if !tools.is_empty() {
                b["tools"] = Value::Array(
                    tools
                        .iter()
                        .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}}))
                        .collect(),
                );
            }
            if stream {
                b["stream_options"] = json!({"include_usage": true});
            }
            b
        }
        Format::Responses => {
            let mut b = json!({"model": model, "input": responses_input(msgs), "stream": stream});
            if !tools.is_empty() {
                b["tools"] = Value::Array(
                    tools.iter().map(|t| json!({"type": "function", "name": t.name, "description": t.description, "parameters": t.schema})).collect(),
                );
            }
            b
        }
        Format::Anthropic => {
            let (system, messages) = anthropic_messages(msgs);
            let mut b = json!({"model": model, "system": system, "messages": messages, "max_tokens": max_tokens, "stream": stream});
            if !tools.is_empty() {
                b["tools"] =
                    Value::Array(tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.schema})).collect());
            }
            b
        }
    }
}

fn args_of(v: &Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| json!({"_raw": s})),
        other => other.clone(),
    }
}

/// Parses a whole (non-streamed) reply.
pub fn parse_reply(format: Format, body: &Value) -> Result<Reply, String> {
    if let Some(e) = body.get("error") {
        return Err(e.get("message").and_then(Value::as_str).map(String::from).unwrap_or_else(|| e.to_string()));
    }
    let mut r = Reply::default();
    match format {
        Format::ChatCompletions => {
            let m = body.pointer("/choices/0/message").ok_or("no choices in the reply")?;
            r.text = m.get("content").and_then(Value::as_str).unwrap_or("").to_string();
            for c in m.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
                r.tool_calls.push(ToolCall {
                    id: c.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                    name: c.pointer("/function/name").and_then(Value::as_str).unwrap_or("").to_string(),
                    args: c.pointer("/function/arguments").map(args_of).unwrap_or(Value::Null),
                });
            }
            r.input_tokens = body.pointer("/usage/prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
            r.output_tokens = body.pointer("/usage/completion_tokens").and_then(Value::as_u64).unwrap_or(0);
        }
        Format::Responses => {
            for item in body.get("output").and_then(Value::as_array).into_iter().flatten() {
                match item.get("type").and_then(Value::as_str) {
                    Some("message") => {
                        for c in item.get("content").and_then(Value::as_array).into_iter().flatten() {
                            if let Some(t) = c.get("text").and_then(Value::as_str) {
                                r.text.push_str(t);
                            }
                        }
                    }
                    Some("function_call") => r.tool_calls.push(ToolCall {
                        id: item.get("call_id").or(item.get("id")).and_then(Value::as_str).unwrap_or("").to_string(),
                        name: item.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                        args: item.get("arguments").map(args_of).unwrap_or(Value::Null),
                    }),
                    _ => {}
                }
            }
            if r.text.is_empty()
                && let Some(t) = body.get("output_text").and_then(Value::as_str)
            {
                r.text = t.to_string();
            }
            r.input_tokens = body.pointer("/usage/input_tokens").and_then(Value::as_u64).unwrap_or(0);
            r.output_tokens = body.pointer("/usage/output_tokens").and_then(Value::as_u64).unwrap_or(0);
        }
        Format::Anthropic => {
            for c in body.get("content").and_then(Value::as_array).into_iter().flatten() {
                match c.get("type").and_then(Value::as_str) {
                    Some("text") => r.text.push_str(c.get("text").and_then(Value::as_str).unwrap_or("")),
                    Some("tool_use") => r.tool_calls.push(ToolCall {
                        id: c.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                        name: c.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                        args: c.get("input").cloned().unwrap_or(Value::Null),
                    }),
                    _ => {}
                }
            }
            r.input_tokens = body.pointer("/usage/input_tokens").and_then(Value::as_u64).unwrap_or(0);
            r.output_tokens = body.pointer("/usage/output_tokens").and_then(Value::as_u64).unwrap_or(0);
        }
    }
    Ok(r)
}

/// Accumulates a streamed (SSE) reply; `on_text` sees text as it arrives.
#[derive(Default)]
pub struct StreamState {
    pub reply: Reply,
    calls: Vec<(String, String, String)>,
}

impl StreamState {
    /// Feeds one SSE `data:` payload.
    pub fn feed(&mut self, format: Format, data: &str, on_text: &mut dyn FnMut(&str)) {
        if data.trim() == "[DONE]" {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else { return };
        match format {
            Format::ChatCompletions => {
                if let Some(t) = v.pointer("/choices/0/delta/content").and_then(Value::as_str) {
                    self.reply.text.push_str(t);
                    on_text(t);
                }
                for c in v.pointer("/choices/0/delta/tool_calls").and_then(Value::as_array).into_iter().flatten() {
                    let i = c.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    while self.calls.len() <= i {
                        self.calls.push(Default::default());
                    }
                    if let Some(slot) = self.calls.get_mut(i) {
                        if let Some(id) = c.get("id").and_then(Value::as_str) {
                            slot.0 = id.to_string();
                        }
                        if let Some(n) = c.pointer("/function/name").and_then(Value::as_str) {
                            slot.1.push_str(n);
                        }
                        if let Some(a) = c.pointer("/function/arguments").and_then(Value::as_str) {
                            slot.2.push_str(a);
                        }
                    }
                }
                if let Some(u) = v.get("usage") {
                    self.reply.input_tokens = u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
                    self.reply.output_tokens = u.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0);
                }
            }
            Format::Anthropic => match v.get("type").and_then(Value::as_str) {
                Some("content_block_start") if v.pointer("/content_block/type").and_then(Value::as_str) == Some("tool_use") => {
                    self.calls.push((
                        v.pointer("/content_block/id").and_then(Value::as_str).unwrap_or("").to_string(),
                        v.pointer("/content_block/name").and_then(Value::as_str).unwrap_or("").to_string(),
                        String::new(),
                    ));
                }
                Some("content_block_delta") => {
                    if let Some(t) = v.pointer("/delta/text").and_then(Value::as_str) {
                        self.reply.text.push_str(t);
                        on_text(t);
                    }
                    if let (Some(p), Some(last)) = (v.pointer("/delta/partial_json").and_then(Value::as_str), self.calls.last_mut()) {
                        last.2.push_str(p);
                    }
                }
                Some("message_delta") => self.reply.output_tokens = v.pointer("/usage/output_tokens").and_then(Value::as_u64).unwrap_or(0),
                Some("message_start") => self.reply.input_tokens = v.pointer("/message/usage/input_tokens").and_then(Value::as_u64).unwrap_or(0),
                _ => {}
            },
            Format::Responses => match v.get("type").and_then(Value::as_str) {
                Some("response.output_text.delta") => {
                    if let Some(t) = v.get("delta").and_then(Value::as_str) {
                        self.reply.text.push_str(t);
                        on_text(t);
                    }
                }
                Some("response.completed") => {
                    if let Some(resp) = v.get("response")
                        && let Ok(r) = parse_reply(Format::Responses, resp)
                    {
                        self.reply.tool_calls = r.tool_calls;
                        self.reply.input_tokens = r.input_tokens;
                        self.reply.output_tokens = r.output_tokens;
                    }
                }
                _ => {}
            },
        }
    }

    /// The finished reply.
    pub fn finish(mut self) -> Reply {
        for (id, name, args) in self.calls {
            if !name.is_empty() {
                self.reply.tool_calls.push(ToolCall { id, name, args: serde_json::from_str(&args).unwrap_or_else(|_| json!({"_raw": args})) });
            }
        }
        self.reply
    }
}

/// Tool calls written as text by models without native tool calling: ```tool { "name": …,
/// "arguments": {…} } ``` or a bare JSON object with `tool`/`name` and `args`/`arguments`.
pub fn text_calls(text: &str) -> Vec<ToolCall> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut n = 0;
    while let Some(start) = rest.find('{') {
        // Find the matching brace.
        let mut depth = 0i32;
        let mut end = None;
        let mut in_str = false;
        let mut esc = false;
        for (i, c) in rest[start..].char_indices() {
            if in_str {
                match (esc, c) {
                    (true, _) => esc = false,
                    (false, '\\') => esc = true,
                    (false, '"') => in_str = false,
                    _ => {}
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(start + i + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        if let Ok(v) = serde_json::from_str::<Value>(&rest[start..end]) {
            let name = v.get("tool").or(v.get("name")).and_then(Value::as_str);
            let args = v.get("arguments").or(v.get("args")).or(v.get("parameters")).cloned();
            if let (Some(name), Some(args)) = (name, args) {
                n += 1;
                out.push(ToolCall { id: format!("text-{n}"), name: name.to_string(), args });
            }
        }
        rest = &rest[end..];
        if out.len() > 50 {
            break;
        }
    }
    out
}
