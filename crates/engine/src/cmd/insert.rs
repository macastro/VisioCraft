//! Insert: pictures (PNG) and user stencil shapes from SVG.

use base64::Engine;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::{Shape, ShapeId, ShapeKind, names};

use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImageParams {
    /// A PNG file (native) …
    #[serde(default)]
    pub path: Option<String>,
    /// … or its bytes in base64.
    #[serde(default)]
    pub base64: Option<String>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    /// Width in inches (height keeps the aspect ratio).
    #[serde(default)]
    pub width: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SvgMasterParams {
    #[serde(default)]
    pub path: Option<String>,
    /// The SVG text.
    #[serde(default)]
    pub svg: Option<String>,
    pub name: String,
}

fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || &b[1..4] != b"PNG" {
        return None;
    }
    let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
    (w > 0 && h > 0).then_some((w, h))
}

pub fn register(r: &mut Registry) {
    r.add(m("insert.image", "Picture", "Imagen", "Insert", "Illustrations"), |s, p: ImageParams| {
        let bytes = match (&p.path, &p.base64) {
            (Some(path), _) => crate::cmd::file::read_file(path)?,
            (None, Some(b)) => base64::engine::general_purpose::STANDARD.decode(b.as_bytes()).map_err(|e| CmdError::Params(e.to_string()))?,
            _ => return Err(CmdError::Params("give `path` or `base64`".into())),
        };
        let (w, h) = png_size(&bytes).ok_or_else(|| CmdError::Params("only PNG pictures are supported".into()))?;
        if bytes.len() > 32 * 1024 * 1024 {
            return fail("picture too large");
        }
        let width = p.width.filter(|v| v.is_finite() && *v > 0.0).unwrap_or((f64::from(w) / 96.0).min(6.0));
        let height = width * f64::from(h) / f64::from(w);
        let id = ShapeId(s.doc.next_id);
        s.apply(Op::SetNextId { next: id.0 + 1 })?;
        let mut sh = Shape::new(id, ShapeKind::Image);
        sh.image = Some(base64::engine::general_purpose::STANDARD.encode(&bytes));
        let (cx, cy) = (p.x.unwrap_or(3.0), p.y.unwrap_or(5.0));
        sh.set(names::PIN_X, cx);
        sh.set(names::PIN_Y, cy);
        sh.set(names::WIDTH, width);
        sh.set(names::HEIGHT, height);
        sh.name = format!("Imagen.{}", id.0);
        s.apply(Op::AddShape { page: s.page, shape: Box::new(sh) })?;
        s.selection = vec![id];
        Ok(json!({"id": id.0}))
    });
    r.add(
        m("stencil.importSvg", "Import SVG shape", "Importar forma SVG", "Developer", "Shape Design")
            .doc("Adds an SVG icon to the user's stencil as a master (your own or properly licensed icons)."),
        |s, p: SvgMasterParams| {
            let bytes = match (&p.path, &p.svg) {
                (Some(path), _) => crate::cmd::file::read_file(path)?,
                (None, Some(t)) => t.clone().into_bytes(),
                _ => return Err(CmdError::Params("give `path` or `svg`".into())),
            };
            let slug: String = p.name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
            if slug.is_empty() {
                return Err(CmdError::Params("bad name".into()));
            }
            let id = format!("user.{slug}");
            let m = visiocraft_formats::svg::to_master(&bytes, &id, &p.name)?;
            let mut masters = s.doc.masters.clone();
            masters.insert(id.clone(), m);
            s.apply(Op::SetDoc { part: DocPart::Masters, value: serde_json::to_value(&masters).unwrap_or_default() })?;
            Ok(json!({"master": id}))
        },
    );
}
