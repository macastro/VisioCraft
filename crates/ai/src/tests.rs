use serde_json::json;
use visiocraft_engine::Session;

use super::*;
use crate::providers::Format;
use crate::transport::Scripted;
use crate::wire::{Message, Role, parse_reply, request_body, text_calls};

fn chat_tool_reply(name: &str, args: serde_json::Value) -> serde_json::Value {
    json!({"choices": [{"message": {"role": "assistant", "content": "", "tool_calls": [{"id": "c1", "type": "function", "function": {"name": name, "arguments": args.to_string()}}]}}], "usage": {"prompt_tokens": 100, "completion_tokens": 20}})
}

fn chat_text(t: &str) -> serde_json::Value {
    json!({"choices": [{"message": {"role": "assistant", "content": t}}], "usage": {"prompt_tokens": 50, "completion_tokens": 10}})
}

fn settings(mode: Mode) -> Settings {
    Settings { provider: "deepseek".into(), model: "m".into(), key: Some("sk-test-1234567890".into()), mode, ..Settings::default() }
}

#[test]
fn formats_build_and_parse() {
    let msgs = vec![Message::new(Role::System, "s"), Message::new(Role::User, "u")];
    let tools = tools::specs(Mode::Propose, false);
    for f in [Format::ChatCompletions, Format::Responses, Format::Anthropic] {
        let b = request_body(f, "m", &msgs, &tools, false, 100);
        assert!(b.to_string().contains("propose_graph"), "{f:?}");
    }
    let r = parse_reply(Format::Anthropic, &json!({"content": [{"type": "text", "text": "hola"}, {"type": "tool_use", "id": "t", "name": "diagram_summary", "input": {}}], "usage": {"input_tokens": 3, "output_tokens": 4}})).unwrap();
    assert_eq!((r.text.as_str(), r.tool_calls.len(), r.input_tokens), ("hola", 1, 3));
    let r = parse_reply(Format::Responses, &json!({"output": [{"type": "function_call", "call_id": "x", "name": "validate", "arguments": "{}"}, {"type": "message", "content": [{"type": "output_text", "text": "ok"}]}]})).unwrap();
    assert_eq!(r.tool_calls[0].name, "validate");
    assert!(parse_reply(Format::ChatCompletions, &json!({"error": {"message": "bad key"}})).is_err());
    let calls = text_calls(
        "Voy a llamar: {\"tool\": \"diagram_summary\", \"arguments\": {}} y luego {\"name\": \"validate\", \"args\": {\"type\": \"flowchart\"}}",
    );
    assert_eq!(calls.len(), 2);
    assert_eq!(keys::masked("sk-abcdefghijklmnop"), "sk-…mnop");
    assert_eq!(providers::PROVIDERS.len(), 13);
    assert!(providers::endpoint(providers::provider("glm").unwrap(), "https://api.z.ai/api").ends_with("/api/v1/responses"));
}

/// Edit mode: the model proposes a graph; the engine builds and lays it out; one undo step.
#[test]
fn agent_builds_a_flowchart_from_a_graph() {
    let mut s = Session::new();
    let mut t = Scripted::default();
    t.push_json(200, chat_tool_reply("diagram_summary", json!({})));
    t.push_json(
        200,
        chat_tool_reply(
            "propose_graph",
            json!({"kind": "flowchart", "nodes": [{"id": "a", "label": "Inicio", "shape": "terminator"}, {"id": "b", "label": "¿Hay agua?", "shape": "decision"}, {"id": "c", "label": "Hervir", "shape": "process"}, {"id": "d", "label": "Comprar agua", "shape": "process"}, {"id": "e", "label": "Fin", "shape": "terminator"}],
                   "edges": [{"from": "a", "to": "b"}, {"from": "b", "to": "c", "label": "Sí"}, {"from": "b", "to": "d", "label": "No"}, {"from": "d", "to": "b"}, {"from": "c", "to": "e"}]}),
        ),
    );
    t.push_json(200, chat_text("Listo: creé el flujograma."));
    let mut agent = Agent::new(settings(Mode::Edit), &agent::context(&mut s), "Flujograma para preparar café");
    let mut events = Vec::new();
    let out = run(&mut s, &mut agent, &mut t, &mut |e| events.push(e), &|| false).unwrap();
    assert_eq!(out, Outcome::Answer("Listo: creé el flujograma.".into()));
    let task = eval::tasks().into_iter().find(|t| t.id == "flow-coffee").unwrap();
    (task.check)(&mut s, "").unwrap();
    // One undo step for the whole turn.
    assert_eq!(s.undo_depth(), 1);
    // The request carried the key as a bearer token, never in the body.
    let req = &t.requests[0];
    assert!(req.headers.iter().any(|(k, v)| k == "Authorization" && v.ends_with("1234567890")));
    assert!(!req.body.to_string().contains("1234567890"));
    assert!(events.iter().any(|e| matches!(e, Event::Usage { input: 250, .. })));
}

/// Propose mode: nothing changes until the user applies.
#[test]
fn propose_mode_previews_on_a_branch() {
    let mut s = Session::new();
    let mut t = Scripted::default();
    t.push_json(
        200,
        chat_tool_reply(
            "propose_graph",
            json!({"nodes": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}], "edges": [{"from": "a", "to": "b"}]}),
        ),
    );
    t.push_json(200, chat_text("Propuesta lista."));
    let mut agent = Agent::new(settings(Mode::Propose), "", "A → B");
    run(&mut s, &mut agent, &mut t, &mut |_| {}, &|| false).unwrap();
    assert_eq!(s.doc.shape_count(), 0, "nothing applied yet");
    let d = s.run("ai.preview", &json!({})).unwrap();
    assert_eq!(d["added"].as_array().unwrap().len(), 3);
    s.run("ai.apply", &json!({})).unwrap();
    assert_eq!(s.graph().edges.len(), 1);
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(s.doc.shape_count(), 0);
}

#[test]
fn modes_vetoes_quota_and_steps() {
    // Ask mode can't change anything.
    let mut s = Session::new();
    let (ok, msg) =
        tools::execute(&mut s, Mode::Ask, &crate::wire::ToolCall { id: "1".into(), name: "propose_graph".into(), args: json!({"nodes": []}) });
    assert!(!ok && msg.contains("Ask"));
    // Vetoed commands.
    let (ok, msg) = tools::execute(
        &mut s,
        Mode::Edit,
        &crate::wire::ToolCall { id: "1".into(), name: "run_command".into(), args: json!({"command": "file.save", "params": {"path": "/tmp/x"}}) },
    );
    assert!(!ok && msg.contains("not available"), "{msg}");
    // 429: waits per Retry-After, then succeeds.
    let mut t = Scripted::default();
    t.replies.push_back(crate::transport::HttpResponse { status: 429, headers: vec![("Retry-After".into(), "7".into())], body: "{}".into() });
    t.push_json(200, chat_text("hola"));
    let mut agent = Agent::new(settings(Mode::Ask), "", "hola");
    let out = run(&mut s, &mut agent, &mut t, &mut |_| {}, &|| false).unwrap();
    assert_eq!(out, Outcome::Answer("hola".into()));
    assert_eq!(t.slept, 7.0);
    // Persistent 429: resumable, conversation kept.
    let mut t = Scripted::default();
    for _ in 0..4 {
        t.replies.push_back(crate::transport::HttpResponse { status: 429, headers: vec![], body: "{}".into() });
    }
    let mut agent = Agent::new(settings(Mode::Ask), "", "hola");
    assert!(matches!(run(&mut s, &mut agent, &mut t, &mut |_| {}, &|| false).unwrap(), Outcome::Resumable(_)));
    // Step limit: a final turn without tools summarizes.
    let mut t = Scripted::default();
    for _ in 0..2 {
        t.push_json(200, chat_tool_reply("diagram_summary", json!({})));
    }
    t.push_json(200, chat_text("resumen"));
    let mut agent = Agent::new(Settings { max_steps: 2, ..settings(Mode::Ask) }, "", "x");
    assert_eq!(run(&mut s, &mut agent, &mut t, &mut |_| {}, &|| false).unwrap(), Outcome::Answer("resumen".into()));
    assert!(t.requests.last().unwrap().body.get("tools").is_none(), "the last turn has no tools");
    // Stop.
    let mut agent = Agent::new(settings(Mode::Ask), "", "x");
    assert_eq!(run(&mut s, &mut agent, &mut Scripted::default(), &mut |_| {}, &|| true).unwrap(), Outcome::Stopped);
}

#[test]
fn streaming_and_text_tools() {
    // Streamed Chat Completions with a tool call split across chunks.
    let mut st = crate::wire::StreamState::default();
    let mut seen = String::new();
    for d in [
        r#"{"choices":[{"delta":{"content":"Ho"}}]}"#,
        r#"{"choices":[{"delta":{"content":"la"}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c","function":{"name":"valid","arguments":"{\"ty"}}]}}]}"#,
        r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"ate","arguments":"pe\":\"er\"}"}}]}}]}"#,
        "[DONE]",
    ] {
        st.feed(Format::ChatCompletions, d, &mut |t| seen.push_str(t));
    }
    let r = st.finish();
    assert_eq!((seen.as_str(), r.tool_calls[0].name.as_str()), ("Hola", "validate"));
    assert_eq!(r.tool_calls[0].args["type"], "er");
    // A local model that writes calls as text.
    let mut s = Session::new();
    let mut t = Scripted::default();
    t.push_json(200, chat_text(r#"{"tool": "propose_graph", "arguments": {"nodes": [{"id": "x", "label": "Uno"}]}}"#));
    t.push_json(200, chat_text("hecho"));
    let mut agent = Agent::new(Settings { provider: "ollama".into(), key: None, text_tools: true, ..settings(Mode::Edit) }, "", "un nodo");
    run(&mut s, &mut agent, &mut t, &mut |_| {}, &|| false).unwrap();
    assert_eq!(s.doc.shape_count(), 1);
    assert!(t.requests[0].body.get("tools").is_none() && t.requests[0].headers.iter().all(|(k, _)| k != "Authorization"));
}

/// The bench's verifiers tell right from wrong (checked with scripted answers).
#[test]
fn eval_verifiers_discriminate() {
    let tasks = eval::tasks();
    assert_eq!(tasks.len(), 40);
    let t = tasks.iter().find(|t| t.id == "insert-step").unwrap();
    let mut s = eval::setup(t);
    assert!((t.check)(&mut s, "").is_err(), "fails before the change");
    let a = s.graph().nodes.values().find(|n| n.text == "A").unwrap().id.0;
    let b = s.graph().nodes.values().find(|n| n.text == "B").unwrap().id.0;
    let e = s.graph().edges.keys().next().copied().unwrap();
    s.run("shape.delete", &json!({"ids": [e.0]})).unwrap();
    let r = s.run("shape.add", &json!({"master": "flow.process", "text": "Revisar"})).unwrap()["id"].as_u64().unwrap();
    s.run("connector.add", &json!({"from": a, "to": r})).unwrap();
    s.run("connector.add", &json!({"from": r, "to": b})).unwrap();
    assert!((t.check)(&mut s, "").is_ok());
    // Every setup runs.
    for t in &tasks {
        let _ = eval::setup(t);
    }
}

/// A second question goes on with the same conversation, without old pictures or long results.
#[test]
fn a_follow_up_keeps_the_conversation_short() {
    use crate::wire::{Message, Role};
    let mut a = crate::Agent::new(crate::Settings::default(), "{}", "primera");
    a.messages.push(Message::new(Role::Assistant, ""));
    let mut long = Message::new(Role::Tool, "x".repeat(5000));
    long.tool_call_id = Some("1".into());
    a.messages.push(long);
    a.messages.push(Message::new(Role::Assistant, "respuesta"));
    (a.steps, a.input_tokens) = (9, 500);
    a.follow_up(crate::Settings { language: "en".into(), ..crate::Settings::default() }, "{}", "segunda");
    let roles: Vec<Role> = a.messages.iter().map(|m| m.role).collect();
    assert_eq!(roles, [Role::System, Role::User, Role::Tool, Role::Assistant, Role::User], "an empty answer is dropped");
    assert!(a.messages[2].content.chars().count() < 700);
    assert!(a.messages[0].content.contains("`en`") && a.messages[4].content.starts_with("segunda"));
    assert_eq!((a.steps, a.input_tokens), (0, 0), "each question has its own limits");
}
