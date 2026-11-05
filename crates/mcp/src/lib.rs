//! VisioCraft MCP server (L6): JSON-RPC 2.0 messages in, responses out. Transport-free — the CLI
//! runs it over stdio (`visiocraft-cli mcp`) and the desktop app can bridge it to a live session.
//!
//! Every registered command is a tool (`.` becomes `_` in the tool name) whose `inputSchema` is
//! the command's exact parameter schema (ADR-5), plus `list_commands` and `run_command`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde_json::{Value, json};
use visiocraft_engine::Session;

pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// Something that runs commands: a local session or a bridge to the app.
pub trait Backend {
    fn run(&mut self, id: &str, params: &Value) -> Result<Value, String>;
    /// `(id, label, description, schema)` of every command.
    fn commands(&mut self) -> Vec<(String, String, String, Value)>;
}

impl Backend for Session {
    fn run(&mut self, id: &str, params: &Value) -> Result<Value, String> {
        Session::run(self, id, params).map_err(|e| e.to_string())
    }
    fn commands(&mut self) -> Vec<(String, String, String, Value)> {
        self.registry.all().iter().map(|c| (c.id.to_string(), c.label.to_string(), c.description.to_string(), c.schema.clone())).collect()
    }
}

/// Tool name for a command id.
pub fn tool_name(id: &str) -> String {
    id.replace('.', "_")
}

pub struct Server<B: Backend> {
    pub backend: B,
}

fn ok(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn err(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn text_result(v: &Value, is_error: bool) -> Value {
    let text = if let Value::String(s) = v { s.clone() } else { serde_json::to_string(v).unwrap_or_default() };
    json!({"content": [{"type": "text", "text": text}], "isError": is_error})
}

impl<B: Backend> Server<B> {
    pub fn new(backend: B) -> Self {
        Server { backend }
    }

    fn tools(&mut self) -> Value {
        let mut tools: Vec<Value> = self
            .backend
            .commands()
            .into_iter()
            .map(|(id, label, desc, schema)| {
                let mut schema = schema;
                if let Some(o) = schema.as_object_mut() {
                    o.remove("$schema");
                    o.remove("title");
                    o.entry("type").or_insert(json!("object"));
                }
                json!({"name": tool_name(&id), "description": if desc.is_empty() { format!("{label} ({id})") } else { format!("{label} ({id}): {desc}") }, "inputSchema": schema})
            })
            .collect();
        tools.push(json!({"name": "list_commands", "description": "Every VisioCraft command with its parameter schema.", "inputSchema": {"type": "object", "properties": {}}}));
        tools.push(json!({
            "name": "run_command",
            "description": "Runs any VisioCraft command by id with JSON params.",
            "inputSchema": {"type": "object", "properties": {"command": {"type": "string"}, "params": {"type": "object"}}, "required": ["command"]}
        }));
        json!({"tools": tools})
    }

    fn call(&mut self, name: &str, args: &Value) -> Value {
        if name == "list_commands" {
            let list: Vec<Value> = self
                .backend
                .commands()
                .into_iter()
                .map(|(id, label, desc, schema)| json!({"id": id, "label": label, "description": desc, "params": schema}))
                .collect();
            return text_result(&Value::Array(list), false);
        }
        let (id, params) = if name == "run_command" {
            (args.get("command").and_then(Value::as_str).unwrap_or("").to_string(), args.get("params").cloned().unwrap_or(Value::Null))
        } else {
            let id = self.backend.commands().into_iter().map(|c| c.0).find(|c| tool_name(c) == name).unwrap_or_default();
            (id, args.clone())
        };
        if id.is_empty() {
            return text_result(&json!(format!("unknown tool {name}")), true);
        }
        match self.backend.run(&id, &params) {
            Ok(v) => text_result(&v, false),
            Err(e) => text_result(&json!(e), true),
        }
    }

    /// Handles one JSON-RPC message; notifications get no response.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let id = id?;
        Some(match method {
            "initialize" => ok(
                &id,
                json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "visiocraft", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": "VisioCraft diagrams. Think in graphs: add shapes (shape_add with a master id from stencil_list), connect them (connector_add), then layout_apply; check with diagram_validate. Use diagram_summary/graph_view/query_shapes instead of reading everything.",
                }),
            ),
            "ping" => ok(&id, json!({})),
            "tools/list" => ok(&id, self.tools()),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(Value::Null);
                ok(&id, self.call(name, &args))
            }
            "resources/list" => ok(&id, json!({"resources": []})),
            "prompts/list" => ok(&id, json!({"prompts": []})),
            _ => err(&id, -32601, &format!("method not found: {method}")),
        })
    }

    /// Handles one line of input (a JSON message); malformed input gets a parse error.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let resp = match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(batch)) => {
                let out: Vec<Value> = batch.iter().filter_map(|m| self.handle(m)).collect();
                if out.is_empty() {
                    return None;
                }
                Value::Array(out)
            }
            Ok(m) => self.handle(&m)?,
            Err(e) => err(&Value::Null, -32700, &format!("parse error: {e}")),
        };
        serde_json::to_string(&resp).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_calls_tools() {
        let mut s = Server::new(Session::new());
        let init = s.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "visiocraft");
        let tools = s.handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
        let list = tools["result"]["tools"].as_array().unwrap();
        assert!(list.iter().any(|t| t["name"] == "shape_add" && t["inputSchema"]["properties"]["master"].is_object()));
        let r = s.handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "shape_add", "arguments": {"master": "flow.process", "text": "A"}}})).unwrap();
        assert_eq!(r["result"]["isError"], false, "{r}");
        let r = s.handle(&json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "run_command", "arguments": {"command": "diagram.summary"}}})).unwrap();
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("\"nodes\":1"));
        let bad = s
            .handle(&json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "shape_add", "arguments": {"master": "nope"}}}))
            .unwrap();
        assert_eq!(bad["result"]["isError"], true);
        assert!(s.handle_line("{not json").unwrap().contains("-32700"));
        assert!(s.handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    }
}
