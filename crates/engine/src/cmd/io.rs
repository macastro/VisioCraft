//! Dispatch by extension: `formats` for drawings and diagram code, `export` for SVG/PDF/PNG.

use visiocraft_doc::Document;

use crate::{CmdError, fail};

pub fn read_any(path: &str, bytes: &[u8]) -> Result<Document, CmdError> {
    read_as(path, bytes, None)
}

/// Formats that are text, whatever the encoding.
const TEXT: &[&str] = &["mmd", "mermaid", "puml", "plantuml", "pu", "dot", "gv", "svg", "csv", "drawio", "dio", "vdx", "txt", "sql"];

/// Whether a file is text in an encoding it doesn't tell (not UTF-8, UTF-16 with its mark, nor
/// XML that names it): the reader has to choose one.
pub fn undeclared(path: &str, bytes: &[u8]) -> bool {
    TEXT.contains(&ext(path).as_str())
        && encoding_rs::Encoding::for_bom(bytes).is_none()
        && std::str::from_utf8(bytes).is_err()
        && xml_encoding(bytes).is_none()
}

fn xml_encoding(bytes: &[u8]) -> Option<&'static encoding_rs::Encoding> {
    let head = String::from_utf8_lossy(bytes.get(..bytes.len().min(200)).unwrap_or(bytes)).to_string();
    let decl = head.strip_prefix("<?xml")?.split("?>").next()?.to_string();
    let label = decl.split("encoding=").nth(1)?.get(1..)?.split(['"', '\'']).next()?.to_string();
    encoding_rs::Encoding::for_label(label.as_bytes())
}

/// The text of a file: UTF-8 (or what its mark or its XML says), else in `encoding`
/// (`windows-1250`, `iso-8859-7`…; Western Windows if not given).
pub fn decode(bytes: &[u8], encoding: Option<&str>) -> String {
    if let Some((e, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return e.decode(bytes).0.into_owned();
    }
    if let Ok(t) = std::str::from_utf8(bytes) {
        return t.to_string();
    }
    let given = encoding.and_then(|e| encoding_rs::Encoding::for_label(e.trim().as_bytes()));
    let e = xml_encoding(bytes).or(given).unwrap_or(encoding_rs::WINDOWS_1252);
    e.decode_without_bom_handling(bytes).0.into_owned()
}

/// [`read_any`] with the encoding of a text that doesn't tell its own.
pub fn read_as(path: &str, bytes: &[u8], encoding: Option<&str>) -> Result<Document, CmdError> {
    if bytes.len() > visiocraft_formats::MAX_INPUT {
        return fail("file too large");
    }
    let kind = ext(path);
    if !TEXT.contains(&kind.as_str()) {
        return Ok(visiocraft_formats::read(path, bytes)?);
    }
    let text = decode(bytes, encoding);
    if kind == "svg"
        && let Some(doc) = embedded(&text)
    {
        return Ok(doc);
    }
    Ok(visiocraft_formats::read(path, text.as_bytes())?)
}

const EMBED: &str = "<metadata id=\"visiocraft-drawing\">";

/// The page as SVG with the drawing itself inside, to go on editing it here: only this page and
/// its background, without comments nor data sources.
fn svg_with_drawing(doc: &Document, page: &visiocraft_doc::Page) -> Result<Vec<u8>, CmdError> {
    use base64::Engine;
    let mut only = doc.clone();
    let mut keep = vec![page.id];
    let mut at = page.background_page;
    while let Some(b) = at.filter(|b| !keep.contains(b)) {
        keep.push(b);
        at = doc.page(b).and_then(|p| p.background_page);
    }
    only.pages.retain(|p| keep.contains(&p.id));
    only.comments.clear();
    only.data.clear();
    let bytes = visiocraft_formats::write("x.vcraft", &only)?;
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    let svg = visiocraft_export::svg(doc, page);
    let Some(at) = svg.rfind("</svg>") else { return Ok(svg.into_bytes()) };
    let (head, tail) = svg.split_at(at);
    Ok(format!("{head}{EMBED}{data}</metadata>\n{tail}").into_bytes())
}

/// The drawing inside an SVG written by [`svg_with_drawing`].
fn embedded(svg: &str) -> Option<Document> {
    use base64::Engine;
    let data = svg.split_once(EMBED)?.1.split_once("</metadata>")?.0;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data.trim()).ok()?;
    visiocraft_formats::read("x.vcraft", &bytes).ok()
}

/// [`write_any`]; with `drawing`, an SVG also holds the drawing.
pub fn write_with(path: &str, doc: &Document, page: u32, drawing: bool) -> Result<Vec<u8>, CmdError> {
    match doc.page(page).or(doc.pages.first()) {
        Some(pg) if drawing && ext(path) == "svg" => svg_with_drawing(doc, pg),
        _ => write_any(path, doc, page),
    }
}

fn ext(path: &str) -> String {
    path.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

pub fn write_any(path: &str, doc: &Document, page: u32) -> Result<Vec<u8>, CmdError> {
    let pg = doc.page(page).or(doc.pages.first()).ok_or_else(|| CmdError::Failed("no page".into()))?;
    match ext(path).as_str() {
        "svg" => Ok(visiocraft_export::svg(doc, pg).into_bytes()),
        "png" => visiocraft_export::png(doc, pg, 150.0).ok_or_else(|| CmdError::Failed("could not render".into())),
        "dxf" => Ok(visiocraft_export::dxf(doc, pg, (pg.scale.ratio() - 1.0).abs() > 1e-9).into_bytes()),
        "pdf" => {
            let pages: Vec<&visiocraft_doc::Page> = doc.pages.iter().filter(|p| !p.background).collect();
            Ok(visiocraft_export::pdf(doc, &pages, None, 0.0))
        }
        _ => match visiocraft_formats::write(path, doc) {
            Ok(b) => Ok(b),
            Err(visiocraft_formats::FormatError::Unsupported(e)) => fail(format!("can't write .{e} files")),
            Err(e) => Err(e.into()),
        },
    }
}
