//! VisioCraft file formats (L3).
//!
//! Readers turn bytes into a [`Document`]; writers turn a document into bytes. Every reader
//! treats its input as hostile: sizes, nesting and counts are bounded and nothing panics.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod code;
pub mod data;
pub mod drawio;
pub mod dxf;
pub mod fuzz;
pub mod svg;
pub mod vcraft;
pub mod vdx;
pub mod vsdx;
pub mod xml;

use visiocraft_doc::Document;

/// Largest input a reader accepts.
pub const MAX_INPUT: usize = 256 * 1024 * 1024;

/// Format errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FormatError {
    #[error("unsupported format: {0}")]
    Unsupported(String),
    #[error("invalid file: {0}")]
    Invalid(String),
    #[error("file too large")]
    TooLarge,
}

/// Formats by extension: (extension, name, can read, can write).
pub const FORMATS: &[(&str, &str, bool, bool)] = &[
    ("vcraft", "VisioCraft drawing", true, true),
    ("vsdx", "Visio drawing (VSDX)", true, true),
    ("vdx", "Visio XML drawing 2003–2010 (VDX)", true, false),
    ("drawio", "draw.io", true, true),
    ("svg", "SVG (import; export through `export`)", true, true),
    ("mmd", "Mermaid", true, true),
    ("puml", "PlantUML", true, true),
    ("dot", "Graphviz DOT", true, true),
];

fn ext(path: &str) -> String {
    path.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

/// Reads a file's bytes by extension.
pub fn read(path: &str, bytes: &[u8]) -> Result<Document, FormatError> {
    if bytes.len() > MAX_INPUT {
        return Err(FormatError::TooLarge);
    }
    match ext(path).as_str() {
        "vcraft" | "json" => vcraft::read(bytes),
        "vsdx" | "vsdm" => vsdx::read(bytes),
        "drawio" | "dio" => drawio::read(bytes),
        "vdx" => vdx::read(bytes),
        "svg" => svg::read(bytes),
        "mmd" | "mermaid" => Ok(code::to_document(&code::parse_mermaid(&String::from_utf8_lossy(bytes))?)),
        "puml" | "plantuml" | "pu" => Ok(code::to_document(&code::parse_plantuml(&String::from_utf8_lossy(bytes))?)),
        "dot" | "gv" => Ok(code::to_document(&code::parse_dot(&String::from_utf8_lossy(bytes))?)),
        "vsd" | "vss" | "vst" => {
            Err(FormatError::Unsupported("binary Visio files (.vsd) have no public specification: save them as .vsdx in Visio first".into()))
        }
        e => Err(FormatError::Unsupported(e.to_string())),
    }
}

/// Writes a document by extension.
pub fn write(path: &str, doc: &Document) -> Result<Vec<u8>, FormatError> {
    match ext(path).as_str() {
        "vcraft" | "json" => vcraft::write(doc),
        "vsdx" => vsdx::write(doc),
        "drawio" | "dio" => drawio::write(doc),
        "mmd" | "mermaid" | "puml" | "plantuml" | "dot" | "gv" => {
            let page = doc.pages.iter().find(|p| !p.background).ok_or_else(|| FormatError::Invalid("no page".into()))?;
            Ok(code::emit(&ext(path), &code::from_page(doc, page))?.into_bytes())
        }
        e => Err(FormatError::Unsupported(e.to_string())),
    }
}
