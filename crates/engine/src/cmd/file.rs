//! File: new, open, save, load from text (web/MCP), serialize, templates.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::ok;
use crate::registry::{Registry, m};
use crate::{CmdError, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewParams {
    /// Template id (`blank`, `flowchart`, `crossFunctional`, `bpmn`, `retro`, `brainstorm`…).
    #[serde(default)]
    pub template: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PathParams {
    pub path: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveParams {
    /// Where to save (default: the current path). The extension picks the format.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LoadParams {
    /// File content (text formats) or base64 (binary formats such as VSDX).
    pub data: String,
    /// A file name or extension that says the format (`x.vsdx`, `mmd`…).
    pub name: String,
    #[serde(default)]
    pub base64: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SerializeParams {
    /// Format extension: `vcraft`, `vsdx`, `svg`, `mmd`, `puml`, `dot`…
    pub format: String,
}

/// Reads a file (native only; the browser loads through `file.load`).
pub fn read_file(path: &str) -> Result<Vec<u8>, CmdError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let meta = std::fs::metadata(path).map_err(|e| CmdError::Failed(format!("{path}: {e}")))?;
        if meta.len() as usize > visiocraft_formats::MAX_INPUT {
            return fail("file too large");
        }
        std::fs::read(path).map_err(|e| CmdError::Failed(format!("{path}: {e}")))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        fail("files are opened through the browser")
    }
}

/// Writes a file (native only).
pub fn write_file(path: &str, bytes: &[u8]) -> Result<(), CmdError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Write next to the target, then rename: a crash mid-write never truncates a drawing.
        let tmp = format!("{path}.tmp-visiocraft");
        std::fs::write(&tmp, bytes).map_err(|e| CmdError::Failed(format!("{path}: {e}")))?;
        std::fs::rename(&tmp, path).map_err(|e| CmdError::Failed(format!("{path}: {e}")))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (path, bytes);
        fail("files are saved through the browser")
    }
}

/// Replaces the session's document.
pub fn replace_document(s: &mut Session, doc: visiocraft_doc::Document, path: Option<String>) {
    *s = Session { path, user: std::mem::take(&mut s.user), view: s.view.clone(), ..Session::with_document(doc) };
    s.reset_history();
}

/// Bytes of the document in a format (by extension).
pub fn serialize(s: &Session, format: &str) -> Result<Vec<u8>, CmdError> {
    let name = format!("x.{}", format.trim_start_matches('.'));
    crate::cmd::io::write_any(&name, &s.doc, s.page)
}

pub fn register(r: &mut Registry) {
    r.add(m("file.new", "New", "Nuevo", "File", "").key("Ctrl+N").ro(), |s, p: NewParams| {
        let doc = crate::sample::template(p.template.as_deref().unwrap_or("blank")).ok_or_else(|| CmdError::Params("unknown template".into()))?;
        replace_document(s, doc, None);
        ok()
    });
    r.add(m("file.open", "Open", "Abrir", "File", "").key("Ctrl+O").ro(), |s, p: PathParams| {
        let bytes = read_file(&p.path)?;
        let doc = crate::cmd::io::read_any(&p.path, &bytes)?;
        replace_document(s, doc, Some(p.path));
        Ok(json!({"pages": s.doc.pages.len(), "shapes": s.doc.shape_count()}))
    });
    r.add(m("file.load", "Load from data", "Cargar desde datos", "", "").ro(), |s, p: LoadParams| {
        let bytes = if p.base64 {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.decode(p.data.as_bytes()).map_err(|e| CmdError::Params(format!("base64: {e}")))?
        } else {
            p.data.into_bytes()
        };
        let doc = crate::cmd::io::read_any(&p.name, &bytes)?;
        replace_document(s, doc, None);
        Ok(json!({"pages": s.doc.pages.len(), "shapes": s.doc.shape_count()}))
    });
    r.add(m("file.save", "Save", "Guardar", "File", "").key("Ctrl+S").ro(), |s, p: SaveParams| {
        let path = p.path.or_else(|| s.path.clone()).ok_or_else(|| CmdError::Params("give `path` (the drawing was never saved)".into()))?;
        let bytes = crate::cmd::io::write_any(&path, &s.doc, s.page)?;
        write_file(&path, &bytes)?;
        if path.ends_with(".vcraft") || path.ends_with(".vsdx") {
            s.path = Some(path.clone());
            s.dirty = false;
        }
        Ok(json!({"path": path, "bytes": bytes.len()}))
    });
    r.add(
        m("file.serialize", "Serialize", "Serializar", "", "").ro().doc("Returns the drawing in a format: text, or base64 for binary formats."),
        |s, p: SerializeParams| {
            let bytes = serialize(s, &p.format)?;
            match String::from_utf8(bytes) {
                Ok(t) => Ok(json!({"text": t})),
                Err(e) => {
                    use base64::Engine;
                    Ok(json!({"base64": base64::engine::general_purpose::STANDARD.encode(e.as_bytes())}))
                }
            }
        },
    );
    r.add(m("file.templates", "Templates", "Plantillas", "File", "").ro(), |_, _: super::NoParams| {
        Ok(json!(crate::sample::TEMPLATES.iter().map(|(id, en, es)| json!({"id": id, "name": en, "name_es": es})).collect::<Vec<_>>()))
    });
}
