//! `.vcraft`: the native format — ordered, pretty JSON that diffs well in git.
//!
//! Only the masters the drawing uses are stored (the file is self-contained); built-in masters
//! missing from an old file are added back on load.

use serde::{Deserialize, Serialize};
use visiocraft_doc::{Document, stencils};

use crate::FormatError;

pub const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    document: Document,
}

pub fn write(doc: &Document) -> Result<Vec<u8>, FormatError> {
    let mut d = doc.clone();
    let used: std::collections::BTreeSet<String> = d.pages.iter().flat_map(|p| p.shapes.values().filter_map(|s| s.master.clone())).collect();
    d.masters = d.masters.into_iter().filter(|(k, _)| used.contains(k)).collect();
    let f = File { format: "vcraft".into(), version: VERSION, document: d };
    let mut out = serde_json::to_vec_pretty(&f).map_err(|e| FormatError::Invalid(e.to_string()))?;
    out.push(b'\n');
    Ok(out)
}

pub fn read(bytes: &[u8]) -> Result<Document, FormatError> {
    let f: File = serde_json::from_slice(bytes).map_err(|e| FormatError::Invalid(e.to_string()))?;
    if f.format != "vcraft" {
        return Err(FormatError::Invalid("not a .vcraft file".into()));
    }
    if f.version > VERSION {
        return Err(FormatError::Invalid(format!("made by a newer VisioCraft (format {})", f.version)));
    }
    let mut d = f.document;
    for m in stencils::all() {
        if !d.masters.contains_key(&m.id) {
            d.masters.insert(m.id.clone(), m);
        }
    }
    if d.pages.is_empty() {
        d.pages.push(visiocraft_doc::Page::new(1, "Página-1"));
    }
    // Ids must stay ahead of every shape.
    let max = d.pages.iter().flat_map(|p| p.shapes.keys()).map(|id| id.0).max().unwrap_or(0);
    d.next_id = d.next_id.max(max + 1);
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_hostile() {
        let mut d = Document::new();
        let id = d.alloc_id();
        let mut s = visiocraft_doc::Shape::new(id, visiocraft_doc::ShapeKind::Shape);
        s.master = Some("flow.process".into());
        d.pages[0].add(s);
        let bytes = write(&d).unwrap();
        let back = read(&bytes).unwrap();
        assert_eq!(back.pages, d.pages);
        assert!(read(b"{}").is_err());
        assert!(read(b"\xff\xfe").is_err());
        assert!(read(br#"{"format":"vcraft","version":99,"document":{}}"#).is_err());
    }
}
