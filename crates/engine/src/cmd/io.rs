//! Dispatch by extension: `formats` for drawings and diagram code, `export` for SVG/PDF/PNG.

use visiocraft_doc::Document;

use crate::{CmdError, fail};

pub fn read_any(path: &str, bytes: &[u8]) -> Result<Document, CmdError> {
    Ok(visiocraft_formats::read(path, bytes)?)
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
