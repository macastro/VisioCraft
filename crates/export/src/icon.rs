//! The application icon, drawn in code (no image files in the repository): a blue tile with a
//! small white flowchart. Also writes it as Windows `.ico` and macOS `.icns` containers.

use visiocraft_doc::kurbo::Point;
use visiocraft_doc::{Cell, Document, GeomSection, RowKind, Shape, ShapeId, ShapeKind, geom_cell, names};
use visiocraft_render::{SceneOptions, View, build, encode_png, rasterize};

fn node(id: u64, master: &str, x: f64, y: f64, w: f64, h: f64) -> Shape {
    let mut s = Shape::new(ShapeId(id), ShapeKind::Shape);
    s.master = Some(master.into());
    for (n, v) in [(names::PIN_X, x), (names::PIN_Y, y), (names::WIDTH, w), (names::HEIGHT, h)] {
        s.set(n, v);
    }
    s.set(names::FILL_FOREGND, "#FFFFFF");
    s.set(names::LINE_PATTERN, 0.0);
    s.text = Some(String::new());
    s
}

fn icon_document() -> Document {
    let mut d = Document::new();
    let Some(page) = d.pages.first_mut() else { return d };
    page.width = 1.0;
    page.height = 1.0;
    let mut bg = node(1, "basic.roundedRectangle", 0.5, 0.5, 0.92, 0.92);
    bg.set(names::FILL_FOREGND, "#2F6FD0");
    page.add(bg);
    page.add(node(2, "basic.roundedRectangle", 0.5, 0.73, 0.36, 0.18));
    page.add(node(3, "basic.ellipse", 0.27, 0.29, 0.22, 0.22));
    page.add(node(4, "flow.decision", 0.73, 0.29, 0.26, 0.26));
    // The connectors: a tree of lines in local geometry (page = local, 1×1).
    let mut lines = Shape::new(ShapeId(5), ShapeKind::Shape);
    for (n, v) in [(names::PIN_X, 0.5), (names::PIN_Y, 0.5), (names::WIDTH, 1.0), (names::HEIGHT, 1.0)] {
        lines.set(n, v);
    }
    let pts = [
        (0.5, 0.64, true),
        (0.5, 0.5, false),
        (0.27, 0.5, true),
        (0.73, 0.5, false),
        (0.27, 0.5, true),
        (0.27, 0.4, false),
        (0.73, 0.5, true),
        (0.73, 0.42, false),
    ];
    let mut sec = GeomSection { rows: Vec::new(), no_fill: true, no_line: false, shade: 0 };
    for (i, (x, y, mv)) in pts.iter().enumerate() {
        sec.rows.push(if *mv { RowKind::MoveTo } else { RowKind::LineTo });
        lines.cells.insert(geom_cell(1, "X", i + 1), Cell::value(*x));
        lines.cells.insert(geom_cell(1, "Y", i + 1), Cell::value(*y));
    }
    lines.geometry = Some(vec![sec]);
    lines.set(names::LINE_COLOR, "#FFFFFF");
    lines.set(names::LINE_WEIGHT, 0.045);
    page.add(lines);
    visiocraft_cells::Recalc::new().full(&mut d, 1);
    d
}

/// The icon as RGBA (straight alpha), `px` × `px`.
pub fn app_icon_rgba(px: u32) -> Option<Vec<u8>> {
    let pm = icon_pixmap(px)?;
    Some(
        pm.pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect(),
    )
}

fn icon_pixmap(px: u32) -> Option<visiocraft_render::Pixmap> {
    let px = px.clamp(16, 1024);
    let d = icon_document();
    let page = d.pages.first()?;
    let scene = build(&d, page, &SceneOptions { printing: true, ..SceneOptions::default() });
    rasterize(&scene, &View { origin: Point::new(0.0, 1.0), scale: f64::from(px), width: px, height: px }, None)
}

/// The icon as PNG.
pub fn app_icon_png(px: u32) -> Option<Vec<u8>> {
    encode_png(&icon_pixmap(px)?)
}

/// A Windows `.ico` with PNG images (16–256 px).
pub fn app_icon_ico() -> Option<Vec<u8>> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let images: Vec<(u32, Vec<u8>)> = sizes.iter().filter_map(|s| app_icon_png(*s).map(|p| (*s, p))).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (s, png) in &images {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[b, b, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in images {
        out.extend_from_slice(&png);
    }
    Some(out)
}

/// A macOS `.icns` with PNG images (`icp4`…`ic10`).
pub fn app_icon_icns() -> Option<Vec<u8>> {
    let kinds: [(&[u8; 4], u32); 7] = [(b"icp4", 16), (b"icp5", 32), (b"icp6", 64), (b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024)];
    let mut body = Vec::new();
    for (k, s) in kinds {
        let png = app_icon_png(s)?;
        body.extend_from_slice(k);
        body.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_formats() {
        let rgba = app_icon_rgba(64).unwrap();
        assert_eq!(rgba.len(), 64 * 64 * 4);
        // Corners transparent, centre-ish blue tile opaque.
        assert_eq!(rgba[3], 0);
        let mid = (10 * 64 + 10) * 4;
        assert_eq!(rgba[mid + 3], 255);
        let ico = app_icon_ico().unwrap();
        assert_eq!(&ico[..4], &[0, 0, 1, 0]);
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 7);
        let icns = app_icon_icns().unwrap();
        assert_eq!(&icns[..4], b"icns");
        assert_eq!(u32::from_be_bytes([icns[4], icns[5], icns[6], icns[7]]) as usize, icns.len());
    }
}
