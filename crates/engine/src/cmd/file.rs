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
pub struct ExportParams {
    /// Output path; the extension picks the format (`svg`, `pdf`, `png`, `vsdx`, `mmd`…).
    pub path: String,
    /// PNG resolution (default 150).
    #[serde(default)]
    pub dpi: Option<f64>,
    /// Which page (default the current one; PDF: every foreground page).
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrintParams {
    /// Where to write the print-ready PDF.
    pub path: String,
    /// `letter`, `a4`, `a3`, `legal`, `tabloid`.
    #[serde(default)]
    pub paper: Option<String>,
    /// Overlap between tiles (inches).
    #[serde(default)]
    pub overlap: Option<f64>,
    /// Only the current page.
    #[serde(default)]
    pub current: bool,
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
        m("file.export", "Export", "Exportar", "File", "").ro().doc("Exports the drawing: SVG/PNG (a page), PDF (all pages) or another format."),
        |s, p: ExportParams| {
            let page = p.page.unwrap_or(s.page);
            let bytes = if p.path.to_ascii_lowercase().ends_with(".png") {
                let pg = s.doc.page(page).ok_or_else(|| CmdError::Failed(format!("no page {page}")))?;
                visiocraft_export::png(&s.doc, pg, p.dpi.unwrap_or(150.0)).ok_or_else(|| CmdError::Failed("could not render".into()))?
            } else {
                crate::cmd::io::write_any(&p.path, &s.doc, page)?
            };
            write_file(&p.path, &bytes)?;
            Ok(json!({"path": p.path, "bytes": bytes.len()}))
        },
    );
    r.add(
        m("file.print", "Print", "Imprimir", "File", "")
            .key("Ctrl+P")
            .ro()
            .doc("Writes a print-ready PDF, tiling large drawings over sheets of the paper size."),
        |s, p: PrintParams| {
            let paper = visiocraft_export::paper(p.paper.as_deref().unwrap_or("letter"));
            let pages: Vec<&visiocraft_doc::Page> = s.doc.pages.iter().filter(|x| !x.background && (!p.current || x.id == s.page)).collect();
            let overlap = p.overlap.filter(|o| o.is_finite()).unwrap_or(0.25).clamp(0.0, 2.0);
            let bytes = visiocraft_export::pdf(&s.doc, &pages, Some(paper), overlap);
            write_file(&p.path, &bytes)?;
            Ok(json!({"path": p.path, "bytes": bytes.len()}))
        },
    );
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
