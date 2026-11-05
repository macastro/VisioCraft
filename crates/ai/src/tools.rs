//! The model's tools (plan §4.4): compact graph views instead of the whole tree, and changes
//! expressed as graphs or typed commands. Mutations go to a previewed branch in Propose mode.

use serde_json::{Value, json};
use visiocraft_engine::Session;

use crate::wire::{ToolCall, ToolSpec};

/// How much the assistant may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    /// Read only.
    Ask,
    /// Read and add comments.
    Comment,
    /// Changes go to a preview the user applies or discards.
    #[default]
    Propose,
    /// Changes apply directly.
    Edit,
}

impl Mode {
    pub fn parse(s: &str) -> Mode {
        match s {
            "ask" | "preguntar" => Mode::Ask,
            "comment" | "comentar" => Mode::Comment,
            "edit" | "editar" => Mode::Edit,
            _ => Mode::Propose,
        }
    }
}

/// Largest tool result sent back to the model.
pub const MAX_RESULT: usize = 6000;

fn obj(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn graph_schema() -> Value {
    obj(
        json!({
            "kind": {"type": "string", "enum": ["flowchart", "class", "er", "state", "sequence", "mindmap"]},
            "direction": {"type": "string", "enum": ["TD", "LR"]},
            "nodes": {"type": "array", "items": obj(json!({
                "id": {"type": "string"},
                "label": {"type": "string"},
                "shape": {"type": "string", "enum": ["process", "decision", "terminator", "data", "database", "subprocess", "preparation", "document", "circle", "class", "table", "state", "start", "end", "actor", "usecase", "lifeline", "topic", "central", "component"]},
                "group": {"type": "string"}
            }), &["id", "label"])},
            "edges": {"type": "array", "items": obj(json!({
                "from": {"type": "string"}, "to": {"type": "string"}, "label": {"type": "string"},
                "style": {"type": "string", "enum": ["arrow", "line", "dotted", "thick", "inherit", "depends", "message", "reply", "composition", "aggregation", "one-many", "one-one", "many-many"]}
            }), &["from", "to"])},
            "groups": {"type": "array", "items": {"type": "array", "items": {"type": "string"}, "minItems": 2, "maxItems": 2}},
            "replace": {"type": "boolean", "description": "Replace the page's contents."}
        }),
        &["nodes"],
    )
}

/// The tools for a mode (vision adds `view_region`).
pub fn specs(mode: Mode, vision: bool) -> Vec<ToolSpec> {
    let t = |name: &str, description: &str, schema: Value| ToolSpec { name: name.into(), description: description.into(), schema };
    let mut v = vec![
        t("diagram_summary", "Pages, diagram type, counts by role, and validation issues. Start here.", obj(json!({}), &[])),
        t(
            "query_shapes",
            "Find shapes (paged) by role, master, text, kind, region [x0,y0,x1,y1] or layer.",
            obj(
                json!({"role": {"type": "string"}, "master": {"type": "string"}, "text": {"type": "string"}, "kind": {"type": "string"}, "region": {"type": "array", "items": {"type": "number"}}, "offset": {"type": "integer"}, "limit": {"type": "integer"}}),
                &[],
            ),
        ),
        t("get_shape", "One shape: text, data, relevant cells, connections.", obj(json!({"id": {"type": "integer"}}), &["id"])),
        t(
            "graph_view",
            "Nodes (id, role, text) and edges (from → to, label) of the page or a container.",
            obj(json!({"container": {"type": "integer"}}), &[]),
        ),
        t("validate", "Checks the diagram against its type's rules (flowchart, BPMN, UML, ER, org).", obj(json!({"type": {"type": "string"}}), &[])),
        t("list_commands", "Every command id with its label (use run_command only as a last resort).", obj(json!({}), &[])),
    ];
    if vision {
        v.push(t(
            "view_region",
            "A small image of a page region (models with vision only).",
            obj(json!({"region": {"type": "array", "items": {"type": "number"}}}), &["region"]),
        ));
    }
    if mode != Mode::Ask {
        v.push(t(
            "add_comment",
            "Adds a comment, anchored to a shape if given.",
            obj(json!({"text": {"type": "string"}, "shape": {"type": "integer"}}), &["text"]),
        ));
    }
    if matches!(mode, Mode::Propose | Mode::Edit) {
        v.push(t(
            "propose_graph",
            "Describe a diagram as a graph (nodes with a shape kind, edges, groups); VisioCraft picks the shapes and lays it out. Prefer this to placing shapes by coordinates.",
            graph_schema(),
        ));
        v.push(t(
            "propose_changes",
            "Typed command changes, e.g. {\"command\": \"shape.setText\", \"params\": {\"id\": 3, \"text\": \"…\"}} or connector.add / format.fill / shape.delete.",
            obj(json!({"changes": {"type": "array", "items": obj(json!({"command": {"type": "string"}, "params": {"type": "object"}}), &["command"])}, "label": {"type": "string"}}), &["changes"]),
        ));
        v.push(t("import_as_code", "Builds a diagram from Mermaid, PlantUML or DOT.", obj(json!({"lang": {"type": "string", "enum": ["mermaid", "plantuml", "dot"]}, "code": {"type": "string"}, "replace": {"type": "boolean"}}), &["lang", "code"])));
        v.push(t("layout", "Re-lays the page out.", obj(json!({"algo": {"type": "string", "enum": ["layered", "tree", "compactTree", "radial", "circular", "force", "mindMap"]}, "direction": {"type": "string", "enum": ["TB", "LR"]}}), &[])));
        v.push(t(
            "cluster_notes",
            "Groups sticky notes by shared words, tag or colour.",
            obj(json!({"by": {"type": "string", "enum": ["text", "tag", "color"]}}), &[]),
        ));
        v.push(t(
            "run_command",
            "Runs any allowed command by id (last resort).",
            obj(json!({"command": {"type": "string"}, "params": {"type": "object"}}), &["command"]),
        ));
    }
    v
}

fn cap(v: Value) -> String {
    let s = v.to_string();
    if s.len() <= MAX_RESULT {
        return s;
    }
    let mut cut = MAX_RESULT;
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}… (truncated: narrow the query or use offset/limit)", &s[..cut])
}

/// A mutating command, to the branch (Propose) or the drawing (Edit).
fn change(s: &mut Session, mode: Mode, command: &str, params: Value) -> Result<Value, String> {
    if s.vetoed.contains(command) {
        return Err(format!("`{command}` is not available to the assistant"));
    }
    match mode {
        Mode::Edit => s.run(command, &params).map_err(|e| e.to_string()),
        _ => s.run("ai.propose", &json!({"changes": [{"command": command, "params": params}]})).map_err(|e| e.to_string()),
    }
}

/// Runs one tool call; the result (or error) goes back to the model as text.
pub fn execute(s: &mut Session, mode: Mode, call: &ToolCall) -> (bool, String) {
    let a = if call.args.is_object() { call.args.clone() } else { json!({}) };
    let read_only =
        matches!(call.name.as_str(), "diagram_summary" | "query_shapes" | "get_shape" | "graph_view" | "validate" | "list_commands" | "view_region");
    if !read_only && mode == Mode::Ask {
        return (false, "Ask mode: read-only tools only".into());
    }
    if mode == Mode::Comment && !read_only && call.name != "add_comment" {
        return (false, "Comment mode: you may only add comments".into());
    }
    let r: Result<Value, String> = match call.name.as_str() {
        "diagram_summary" => s.run("diagram.summary", &json!({})).map_err(|e| e.to_string()),
        "query_shapes" => s.run("query.shapes", &a).map_err(|e| e.to_string()),
        "get_shape" => s.run("shape.get", &a).map_err(|e| e.to_string()),
        "graph_view" => s.run("graph.view", &a).map_err(|e| e.to_string()),
        "validate" => s.run("diagram.validate", &a).map_err(|e| e.to_string()),
        "list_commands" => Ok(Value::Array(s.registry.all().iter().filter(|c| !s.vetoed.contains(c.id)).map(|c| json!([c.id, c.label])).collect())),
        "view_region" => view_region(s, &a),
        "add_comment" => s.run("comment.add", &a).map_err(|e| e.to_string()),
        "propose_graph" => match mode {
            Mode::Edit => s.run("ai.proposeGraph", &a).and_then(|_| s.run("ai.apply", &json!({}))).map_err(|e| e.to_string()),
            _ => s.run("ai.proposeGraph", &a).map_err(|e| e.to_string()),
        },
        "propose_changes" => {
            let changes = a.get("changes").cloned().unwrap_or(json!([]));
            match mode {
                Mode::Edit => {
                    let mut out = Vec::new();
                    let mut err = None;
                    for c in changes.as_array().into_iter().flatten().take(500) {
                        let cmd = c.get("command").and_then(Value::as_str).unwrap_or("");
                        match change(s, mode, cmd, c.get("params").cloned().unwrap_or(json!({}))) {
                            Ok(v) => out.push(v),
                            Err(e) => {
                                err = Some(format!("{cmd}: {e}"));
                                break;
                            }
                        }
                    }
                    match err {
                        Some(e) => Err(e),
                        None => Ok(Value::Array(out)),
                    }
                }
                _ => s.run("ai.propose", &json!({"changes": changes, "label": a.get("label")})).map_err(|e| e.to_string()),
            }
        }
        "import_as_code" => change(s, mode, "code.import", a),
        "layout" => change(s, mode, "layout.apply", a),
        "cluster_notes" => change(s, mode, "board.cluster", a),
        "run_command" => {
            let cmd = a.get("command").and_then(Value::as_str).unwrap_or("").to_string();
            let params = a.get("params").cloned().unwrap_or(json!({}));
            match s.registry.get(&cmd) {
                Some(spec) if !spec.mutates => {
                    if s.vetoed.contains(cmd.as_str()) {
                        Err(format!("`{cmd}` is not available to the assistant"))
                    } else {
                        s.run(&cmd, &params).map_err(|e| e.to_string())
                    }
                }
                Some(_) => change(s, mode, &cmd, params),
                None => Err(format!("unknown command `{cmd}` (see list_commands)")),
            }
        }
        other => Err(format!("unknown tool `{other}`")),
    };
    match r {
        Ok(v) => (true, cap(v)),
        Err(e) => (false, format!("error: {e}")),
    }
}

/// A PNG (base64) of a page region, at most 768 px on its long side.
fn view_region(s: &Session, a: &Value) -> Result<Value, String> {
    let r: Vec<f64> = a.get("region").and_then(Value::as_array).map(|v| v.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    if r.len() != 4 || r.iter().any(|v| !v.is_finite()) {
        return Err("region must be [x0, y0, x1, y1]".into());
    }
    let rect = visiocraft_doc::kurbo::Rect::new(r[0], r[1], r[2], r[3]).abs();
    let page = s.page().ok_or("no page")?;
    let scene = visiocraft_render::build(&s.doc, page, &visiocraft_render::SceneOptions::default());
    let (w, h) = if rect.width() >= rect.height() {
        (768, ((768.0 * rect.height() / rect.width().max(1e-6)) as u32).max(16))
    } else {
        (((768.0 * rect.width() / rect.height().max(1e-6)) as u32).max(16), 768)
    };
    let v = visiocraft_render::View::fit(rect, w, h, 4.0);
    let pm = visiocraft_render::rasterize(&scene, &v, Some(visiocraft_render::Paint::WHITE)).ok_or("render failed")?;
    let png = visiocraft_render::encode_png(&pm).ok_or("encode failed")?;
    use base64::Engine;
    Ok(json!({"image_png_base64": base64::engine::general_purpose::STANDARD.encode(png)}))
}
