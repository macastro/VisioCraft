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
    /// The encoding of a text file that doesn't tell it (`windows-1251`…; default Western).
    #[serde(default)]
    pub encoding: Option<String>,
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
    /// SVG: also keep the drawing of the page inside, so that VisioCraft can open it whole.
    #[serde(default)]
    pub drawing: bool,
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
    /// Page range, 1-based: `"1-3,5"`.
    #[serde(default)]
    pub pages: Option<String>,
    #[serde(default)]
    pub landscape: bool,
    /// Margins (inches; default 0.25).
    #[serde(default)]
    pub margin: Option<f64>,
    /// Print scale in percent (100 = actual size).
    #[serde(default)]
    pub scale: Option<f64>,
    /// Fit on `[across, down]` sheets.
    #[serde(default)]
    pub fit: Option<[u32; 2]>,
    /// Header and footer (`&p` sheet, `&n` count, `&f` drawing, `&g` page name).
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub footer: Option<String>,
    #[serde(default)]
    pub gridlines: bool,
}

/// Parses `"1-3,5"` into 1-based page positions (bounded).
pub fn page_range(spec: &str, count: usize) -> Result<Vec<usize>, CmdError> {
    let mut out = Vec::new();
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let a: usize = a.parse().map_err(|_| CmdError::Params(format!("bad page range `{part}`")))?;
        let b: usize = if b.is_empty() { count } else { b.parse().map_err(|_| CmdError::Params(format!("bad page range `{part}`")))? };
        if a == 0 || b < a {
            return Err(CmdError::Params(format!("bad page range `{part}`")));
        }
        for i in a..=b.min(count).min(a.saturating_add(10_000)) {
            if !out.contains(&i) {
                out.push(i);
            }
        }
    }
    Ok(out)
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
    *s = Session {
        path,
        user: std::mem::take(&mut s.user),
        view: s.view.clone(),
        spell: std::mem::take(&mut s.spell),
        undo_limit: s.undo_limit,
        automation: s.automation,
        plugins: std::mem::take(&mut s.plugins),
        plugins_off: std::mem::take(&mut s.plugins_off),
        ..Session::with_document(doc)
    };
    s.reset_history();
}

/// A diagram read from code starts at the top of the page, which grows if it does not fit.
fn place_code(doc: visiocraft_doc::Document, name: &str) -> Result<visiocraft_doc::Document, CmdError> {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "mmd" | "mermaid" | "puml" | "plantuml" | "pu" | "dot" | "gv") {
        return Ok(doc);
    }
    let mut s = Session::with_document(doc);
    super::data::settle(&mut s, &Default::default())?;
    super::graphics::auto_size(&mut s)?;
    Ok(s.doc)
}

/// Bytes of the document in a format (by extension).
pub fn serialize(s: &Session, format: &str) -> Result<Vec<u8>, CmdError> {
    let name = format!("x.{}", format.trim_start_matches('.'));
    crate::cmd::io::write_any(&name, &s.doc, s.page)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PropertiesParams {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

pub fn register(r: &mut Registry) {
    r.add(
        m("file.properties", "Properties", "Propiedades", "File", "").doc("Title, author and description of the drawing (what is left out stays)."),
        |s, p: PropertiesParams| {
            let mut meta = s.doc.meta.clone();
            for (to, v) in [(&mut meta.title, p.title), (&mut meta.author, p.author), (&mut meta.description, p.description)] {
                if let Some(v) = v {
                    *to = v.trim().chars().take(2000).collect();
                }
            }
            let shown = json!({"title": meta.title, "author": meta.author, "description": meta.description});
            if meta != s.doc.meta {
                s.apply(crate::Op::SetDoc { part: crate::DocPart::Meta, value: serde_json::to_value(meta).unwrap_or_default() })?;
            }
            Ok(shown)
        },
    );
    r.add(m("file.new", "New", "Nuevo", "File", "").key("Ctrl+N").ro(), |s, p: NewParams| {
        let doc = crate::sample::template(p.template.as_deref().unwrap_or("blank")).ok_or_else(|| CmdError::Params("unknown template".into()))?;
        replace_document(s, doc, None);
        ok()
    });
    r.add(m("file.open", "Open", "Abrir", "File", "").key("Ctrl+O").ro(), |s, p: PathParams| {
        let bytes = read_file(&p.path)?;
        let doc = crate::cmd::io::read_as(&p.path, &bytes, p.encoding.as_deref())?;
        replace_document(s, place_code(doc, &p.path)?, Some(p.path));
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
        replace_document(s, place_code(doc, &p.name)?, None);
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
                crate::cmd::io::write_with(&p.path, &s.doc, page, p.drawing)?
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
            let (w, h) = visiocraft_export::paper(p.paper.as_deref().unwrap_or("letter"));
            let paper = if p.landscape { (w.max(h), w.min(h)) } else { (w, h) };
            let fg: Vec<&visiocraft_doc::Page> = s.doc.pages.iter().filter(|x| !x.background).collect();
            let pages: Vec<&visiocraft_doc::Page> = match (&p.pages, p.current) {
                (_, true) => fg.iter().copied().filter(|x| x.id == s.page).collect(),
                (Some(r), false) => page_range(r, fg.len())?.into_iter().filter_map(|i| fg.get(i - 1).copied()).collect(),
                _ => fg,
            };
            if pages.is_empty() {
                return fail("no pages to print");
            }
            let o = visiocraft_export::PrintOptions {
                paper,
                margin: p.margin.filter(|m| m.is_finite()).unwrap_or(0.25),
                overlap: p.overlap.filter(|o| o.is_finite()).unwrap_or(0.25).clamp(0.0, 2.0),
                scale: p.scale.filter(|v| v.is_finite() && *v > 0.0).map(|v| v / 100.0).unwrap_or(1.0),
                fit: p.fit.map(|[a, b]| (a, b)),
                header: p.header.unwrap_or_default(),
                footer: p.footer.unwrap_or_default(),
                name: s.path.as_deref().and_then(|x| x.rsplit(['/', '\\']).next()).unwrap_or("dibujo").to_string(),
                gridlines: p.gridlines,
                center: true,
            };
            let bytes = visiocraft_export::pdf_print(&s.doc, &pages, &o);
            let sheets = String::from_utf8_lossy(&bytes).matches("/Type /Page ").count();
            write_file(&p.path, &bytes)?;
            Ok(json!({"path": p.path, "bytes": bytes.len(), "sheets": sheets}))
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
