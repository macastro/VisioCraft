//! Dispatch by extension across `formats` (readers/writers).

use visiocraft_doc::Document;

use crate::CmdError;

pub fn read_any(path: &str, bytes: &[u8]) -> Result<Document, CmdError> {
    Ok(visiocraft_formats::read(path, bytes)?)
}

pub fn write_any(path: &str, doc: &Document, _page: u32) -> Result<Vec<u8>, CmdError> {
    Ok(visiocraft_formats::write(path, doc)?)
}
