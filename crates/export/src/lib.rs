//! VisioCraft export (L4): SVG, PDF and PNG from the same scene the canvas draws.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::fmt::Write as _;

use visiocraft_doc::kurbo::{Affine, BezPath, PathEl, Point, Rect};
use visiocraft_doc::{Document, Page};
use visiocraft_render::{Item, Paint, Scene, SceneOptions, View, build, encode_png, rasterize};

mod dxf;
mod icon;
pub use dxf::dxf;
pub use icon::{app_icon_icns, app_icon_ico, app_icon_png, app_icon_rgba};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn f(v: f64) -> String {
    let r = (v * 10000.0).round() / 10000.0;
    if r == 0.0 { "0".into() } else { format!("{r}") }
}

fn svg_d(p: &BezPath) -> String {
    let mut d = String::new();
    for el in p.elements() {
        let _ = match el {
            PathEl::MoveTo(a) => write!(d, "M{} {}", f(a.x), f(a.y)),
            PathEl::LineTo(a) => write!(d, "L{} {}", f(a.x), f(a.y)),
            PathEl::QuadTo(c, a) => write!(d, "Q{} {} {} {}", f(c.x), f(c.y), f(a.x), f(a.y)),
            PathEl::CurveTo(c1, c2, a) => write!(d, "C{} {} {} {} {} {}", f(c1.x), f(c1.y), f(c2.x), f(c2.y), f(a.x), f(a.y)),
            PathEl::ClosePath => write!(d, "Z"),
        };
    }
    d
}

fn rgba(p: &Paint) -> (String, String) {
    (p.hex(), if p.a < 0.999 { format!(" opacity=\"{}\"", f(p.a as f64)) } else { String::new() })
}

/// The area to export: the page, grown to hold everything drawn (infinite boards: just the content).
pub fn export_rect(page: &Page, scene: &Scene) -> Rect {
    let pr = Rect::new(0.0, 0.0, page.width, page.height);
    match scene.content_bounds() {
        Some(c) if page.infinite => c.inflate(0.5, 0.5),
        Some(c) => pr.union(c.inflate(0.1, 0.1)),
        None => pr,
    }
}

/// SVG of a page (text stays text; sizes in inches).
pub fn svg(doc: &Document, page: &Page) -> String {
    let scene = build(doc, page, &SceneOptions { printing: true, ..SceneOptions::default() });
    let r = export_rect(page, &scene);
    let mut out = String::new();
    let _ = write!(
        out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}in\" height=\"{}in\" viewBox=\"{} {} {} {}\">\n<title>{}</title>\n<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>\n<g transform=\"matrix(1 0 0 -1 0 {})\">\n",
        f(r.width()),
        f(r.height()),
        f(r.x0),
        f(-r.y1),
        f(r.width()),
        f(r.height()),
        esc(&page.name),
        f(r.x0),
        f(-r.y1),
        f(r.width()),
        f(r.height()),
        f(0.0)
    );
    for item in &scene.items {
        match item {
            Item::Path { shape, path, fill, stroke } => {
                let fill_attr = match fill {
                    Some(p) => {
                        let (c, o) = rgba(p);
                        format!("fill=\"{c}\"{}", o.replace("opacity", "fill-opacity"))
                    }
                    None => "fill=\"none\"".into(),
                };
                let stroke_attr = match stroke {
                    Some(s) => {
                        let (c, o) = rgba(&s.paint);
                        let dash = if s.dash.is_empty() {
                            String::new()
                        } else {
                            format!(" stroke-dasharray=\"{}\"", s.dash.iter().map(|d| f(*d)).collect::<Vec<_>>().join(" "))
                        };
                        format!(
                            " stroke=\"{c}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{}{dash}",
                            f(s.width.max(0.005)),
                            o.replace("opacity", "stroke-opacity")
                        )
                    }
                    None => String::new(),
                };
                let _ = writeln!(out, "<path data-shape=\"{shape}\" d=\"{}\" {fill_attr}{stroke_attr}/>", svg_d(path));
            }
            Item::Text { shape, run } => {
                let t = run.transform * Affine::scale_non_uniform(1.0, -1.0);
                let c = t.as_coeffs();
                let weight = if run.bold { " font-weight=\"bold\"" } else { "" };
                let style = if run.italic { " font-style=\"italic\"" } else { "" };
                let deco = if run.underline { " text-decoration=\"underline\"" } else { "" };
                let (col, o) = rgba(&run.paint);
                let _ = writeln!(
                    out,
                    "<text data-shape=\"{shape}\" transform=\"matrix({} {} {} {} {} {})\" font-family=\"Ubuntu, sans-serif\" font-size=\"{}\" fill=\"{col}\"{o}{weight}{style}{deco} xml:space=\"preserve\">{}</text>",
                    f(c[0]),
                    f(c[1]),
                    f(c[2]),
                    f(c[3]),
                    f(c[4]),
                    f(c[5]),
                    f(run.size),
                    esc(&run.text)
                );
            }
            Item::Image { shape, rect, png } => {
                use base64::Engine;
                let data = base64::engine::general_purpose::STANDARD.encode(png);
                let _ = writeln!(
                    out,
                    "<image data-shape=\"{shape}\" transform=\"matrix(1 0 0 -1 0 {})\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"data:image/png;base64,{data}\"/>",
                    f(rect.y0 + rect.y1),
                    f(rect.x0),
                    f(rect.y0),
                    f(rect.width()),
                    f(rect.height())
                );
            }
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

/// PNG of a page at `dpi`.
pub fn png(doc: &Document, page: &Page, dpi: f64) -> Option<Vec<u8>> {
    let scene = build(doc, page, &SceneOptions { printing: true, ..SceneOptions::default() });
    let r = export_rect(page, &scene);
    let dpi = if dpi.is_finite() { dpi.clamp(10.0, 1200.0) } else { 96.0 };
    let mut w = (r.width() * dpi).ceil().max(1.0);
    let mut h = (r.height() * dpi).ceil().max(1.0);
    let mut scale = dpi;
    // Keep within 16k pixels.
    let k = (16000.0 / w.max(h)).min(1.0);
    w = (w * k).ceil();
    h = (h * k).ceil();
    scale *= k;
    let v = View { origin: Point::new(r.x0, r.y1), scale, width: w as u32, height: h as u32 };
    rasterize(&scene, &v, Some(Paint::WHITE)).and_then(|pm| encode_png(&pm))
}

/// Paper sizes in inches.
pub fn paper(name: &str) -> (f64, f64) {
    match name.to_ascii_lowercase().as_str() {
        "a4" => (8.27, 11.69),
        "a3" => (11.69, 16.54),
        "legal" => (8.5, 14.0),
        "tabloid" => (11.0, 17.0),
        _ => (8.5, 11.0),
    }
}

fn pdf_path(out: &mut String, p: &BezPath) {
    for el in p.elements() {
        let _ = match el {
            PathEl::MoveTo(a) => writeln!(out, "{} {} m", f(a.x), f(a.y)),
            PathEl::LineTo(a) => writeln!(out, "{} {} l", f(a.x), f(a.y)),
            PathEl::QuadTo(c, a) => {
                // Quadratic → cubic.
                writeln!(out, "{} {} {} {} {} {} v", f(c.x), f(c.y), f(c.x), f(c.y), f(a.x), f(a.y)).and(Ok(()))
            }
            PathEl::CurveTo(c1, c2, a) => writeln!(out, "{} {} {} {} {} {} c", f(c1.x), f(c1.y), f(c2.x), f(c2.y), f(a.x), f(a.y)),
            PathEl::ClosePath => writeln!(out, "h"),
        };
    }
}

fn pdf_quads_to_cubics(p: &BezPath) -> BezPath {
    let mut out = BezPath::new();
    let mut cur = Point::ZERO;
    for el in p.elements() {
        match el {
            PathEl::QuadTo(c, a) => {
                let c1 = cur + (*c - cur) * (2.0 / 3.0);
                let c2 = *a + (*c - *a) * (2.0 / 3.0);
                out.curve_to(c1, c2, *a);
                cur = *a;
            }
            PathEl::MoveTo(a) | PathEl::LineTo(a) | PathEl::CurveTo(_, _, a) => {
                out.push(*el);
                cur = *a;
            }
            PathEl::ClosePath => out.push(*el),
        }
    }
    out
}

fn color_op(p: &Paint, stroke: bool) -> String {
    format!("{} {} {} {}", f(p.r as f64), f(p.g as f64), f(p.b as f64), if stroke { "RG" } else { "rg" })
}

/// The content stream drawing a scene (page units: inches, y-up, already scaled by the caller).
fn pdf_content(scene: &Scene) -> String {
    let mut out = String::new();
    for item in &scene.items {
        match item {
            Item::Path { path, fill, stroke, .. } => {
                let path = pdf_quads_to_cubics(path);
                if fill.is_none() && stroke.is_none() {
                    continue;
                }
                pdf_path(&mut out, &path);
                if let Some(s) = stroke {
                    let _ = writeln!(out, "{} {} w 1 j", color_op(&s.paint, true), f(s.width.max(0.003)));
                    if s.dash.is_empty() {
                        out.push_str("[] 0 d\n");
                    } else {
                        let _ = writeln!(out, "[{}] 0 d", s.dash.iter().map(|d| f(*d)).collect::<Vec<_>>().join(" "));
                    }
                }
                match (fill, stroke) {
                    (Some(fl), Some(_)) => {
                        let _ = writeln!(out, "{} B", color_op(fl, false));
                    }
                    (Some(fl), None) => {
                        let _ = writeln!(out, "{} f", color_op(fl, false));
                    }
                    (None, Some(_)) => out.push_str("S\n"),
                    (None, None) => {}
                }
            }
            Item::Text { run, .. } => {
                // Text as outlines: exact, and no font embedding needed.
                let p = pdf_quads_to_cubics(&(run.transform * visiocraft_text::outline(&run.text, run.size, Point::ZERO)));
                pdf_path(&mut out, &p);
                let _ = writeln!(out, "{} f", color_op(&run.paint, false));
            }
            Item::Image { rect, .. } => {
                let _ = writeln!(out, "0.85 0.85 0.85 rg {} {} {} {} re f", f(rect.x0), f(rect.y0), f(rect.width()), f(rect.height()));
            }
        }
    }
    out
}

/// Print settings (Visio's Page Setup → Print Setup).
#[derive(Clone, Debug)]
pub struct PrintOptions {
    /// Sheet size in inches (already landscape-swapped by the caller if wanted).
    pub paper: (f64, f64),
    /// Margins in inches.
    pub margin: f64,
    /// Overlap between tiles (inches of drawing).
    pub overlap: f64,
    /// Print scale (1 = actual size); ignored when `fit` is set.
    pub scale: f64,
    /// Fit the drawing on this many sheets across and down.
    pub fit: Option<(u32, u32)>,
    /// Header and footer; `&p` page number, `&n` sheet count, `&f` drawing name, `&g` page name.
    pub header: String,
    pub footer: String,
    pub name: String,
    /// Print the grid.
    pub gridlines: bool,
    /// Centre the drawing on a single sheet.
    pub center: bool,
}

impl Default for PrintOptions {
    fn default() -> Self {
        PrintOptions {
            paper: (8.5, 11.0),
            margin: 0.25,
            overlap: 0.25,
            scale: 1.0,
            fit: None,
            header: String::new(),
            footer: String::new(),
            name: String::new(),
            gridlines: false,
            center: true,
        }
    }
}

/// A vector PDF of pages. With `paper`, each drawing is tiled over sheets of that size (inches,
/// with `overlap` between tiles) — Visio's tiled printing.
pub fn pdf(doc: &Document, pages: &[&Page], paper: Option<(f64, f64)>, overlap: f64) -> Vec<u8> {
    match paper {
        Some(paper) => pdf_print(doc, pages, &PrintOptions { paper, overlap, margin: 0.0, center: false, ..PrintOptions::default() }),
        None => pdf_sheets(pages.iter().map(|page| {
            let scene = build(doc, page, &SceneOptions { printing: true, ..SceneOptions::default() });
            let r = export_rect(page, &scene);
            let body = pdf_content(&scene);
            let (x, y, w, h) = (f(r.x0), f(r.y0), f(r.width()), f(r.height()));
            let content =
                format!("q 72 0 0 72 0 0 cm 1 0 0 1 {} {} cm {x} {y} {w} {h} re W n\n1 1 1 rg {x} {y} {w} {h} re f\n{body}Q\n", f(-r.x0), f(-r.y0));
            (content, r.width() * 72.0, r.height() * 72.0)
        })),
    }
}

/// Where a header or footer line goes: sheet number, count, page name, and its box (x, baseline, width).
struct Band<'a> {
    sheet: usize,
    count: usize,
    page_name: &'a str,
    x: f64,
    y: f64,
    w: f64,
}

fn header_footer(text: &str, o: &PrintOptions, b: &Band<'_>) -> String {
    let (sheet, count, page_name, x, y, w) = (b.sheet, b.count, b.page_name, b.x, b.y, b.w);
    if text.trim().is_empty() {
        return String::new();
    }
    let t: String = text
        .replace("&p", &sheet.to_string())
        .replace("&n", &count.to_string())
        .replace("&f", &o.name)
        .replace("&g", page_name)
        .chars()
        .take(200)
        .collect();
    let size = 0.12;
    let width = visiocraft_text::measure(&t, size);
    let path = visiocraft_text::outline(&t, size, Point::new(x + (w - width).max(0.0) / 2.0, y));
    let mut out = String::new();
    pdf_path(&mut out, &pdf_quads_to_cubics(&path));
    out.push_str("0.25 0.25 0.25 rg f\n");
    out
}

fn grid(r: Rect) -> String {
    let mut out = String::from("0.85 0.85 0.85 RG 0.004 w [] 0 d\n");
    let step = 0.25;
    let mut x = (r.x0 / step).floor() * step;
    while x <= r.x1 && out.len() < 2_000_000 {
        let _ = writeln!(out, "{} {} m {} {} l S", f(x), f(r.y0), f(x), f(r.y1));
        x += step;
    }
    let mut y = (r.y0 / step).floor() * step;
    while y <= r.y1 && out.len() < 4_000_000 {
        let _ = writeln!(out, "{} {} m {} {} l S", f(r.x0), f(y), f(r.x1), f(y));
        y += step;
    }
    out
}

/// Print-ready PDF: margins, scale or fit-to-sheets, tiling with overlap, centring, header and
/// footer, optional grid.
pub fn pdf_print(doc: &Document, pages: &[&Page], o: &PrintOptions) -> Vec<u8> {
    let (pw, ph) = (o.paper.0.clamp(1.0, 200.0), o.paper.1.clamp(1.0, 200.0));
    let m = if o.margin.is_finite() { o.margin.clamp(0.0, pw.min(ph) / 3.0) } else { 0.25 };
    let band = if o.header.trim().is_empty() && o.footer.trim().is_empty() { 0.0 } else { 0.3 };
    let (aw, ah) = (pw - 2.0 * m, (ph - 2.0 * m - 2.0 * band).max(0.5));
    let overlap = if o.overlap.is_finite() { o.overlap.clamp(0.0, 2.0) } else { 0.25 };
    // (content, page name) per sheet; header/footer are added once the count is known.
    let mut sheets: Vec<(String, String)> = Vec::new();
    for page in pages {
        let scene = build(doc, page, &SceneOptions { printing: true, ..SceneOptions::default() });
        let r = export_rect(page, &scene);
        let body = pdf_content(&scene);
        let gridlines = if o.gridlines { grid(r) } else { String::new() };
        let k = match o.fit {
            Some((nx, ny)) => {
                let (nx, ny) = (f64::from(nx.clamp(1, 50)), f64::from(ny.clamp(1, 50)));
                (nx * aw / r.width().max(1e-6)).min(ny * ah / r.height().max(1e-6))
            }
            None if o.scale.is_finite() && o.scale > 0.0 => o.scale.clamp(0.01, 100.0),
            None => 1.0,
        };
        // A tile in drawing units.
        let (tw, th) = (aw / k, ah / k);
        let (sw, sh) = ((tw - overlap).max(tw * 0.25), (th - overlap).max(th * 0.25));
        let nx = ((r.width() - overlap).max(1e-9) / sw).ceil().clamp(1.0, 50.0) as usize;
        let ny = ((r.height() - overlap).max(1e-9) / sh).ceil().clamp(1.0, 50.0) as usize;
        for j in 0..ny {
            for i in 0..nx {
                let mut x0 = r.x0 + i as f64 * sw;
                let mut y1 = r.y1 - j as f64 * sh;
                if o.center && nx == 1 && ny == 1 {
                    x0 = r.center().x - tw / 2.0;
                    y1 = r.center().y + th / 2.0;
                }
                let t = Rect::new(x0, y1 - th, x0 + tw, y1);
                let (cx, cy, cw, ch) = (f(t.x0), f(t.y0), f(t.width()), f(t.height()));
                let content = format!(
                    "q 72 0 0 72 0 0 cm q 1 0 0 1 {} {} cm {k} 0 0 {k} 0 0 cm 1 0 0 1 {} {} cm {cx} {cy} {cw} {ch} re W n\n{gridlines}{body}Q\n",
                    f(m),
                    f(m + band),
                    f(-t.x0),
                    f(-t.y0),
                    k = f(k)
                );
                sheets.push((content, page.name.clone()));
            }
        }
    }
    let count = sheets.len();
    pdf_sheets(sheets.into_iter().enumerate().map(|(i, (mut content, name))| {
        let top = Band { sheet: i + 1, count, page_name: &name, x: m, y: ph - m - 0.18, w: pw - 2.0 * m };
        let bottom = Band { y: m + 0.06, ..top };
        content.push_str(&header_footer(&o.header, o, &top));
        content.push_str(&header_footer(&o.footer, o, &bottom));
        content.push_str("Q\n");
        (content, pw * 72.0, ph * 72.0)
    }))
}

/// Assembles a PDF from (content stream, width pt, height pt) sheets.
fn pdf_sheets(sheets: impl Iterator<Item = (String, f64, f64)>) -> Vec<u8> {
    let sheets: Vec<(String, f64, f64)> = sheets.collect();
    let mut objects: Vec<String> = Vec::new();
    // 1 catalog, 2 pages, then (page, content) pairs.
    let kids: Vec<String> = (0..sheets.len()).map(|i| format!("{} 0 R", 3 + i * 2)).collect();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), sheets.len()));
    for (i, (content, w, h)) in sheets.iter().enumerate() {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R /Resources << >> >>", f(*w), f(*h), 4 + i * 2));
        objects.push(format!("<< /Length {} >>\nstream\n{content}endstream", content.len()));
    }
    let mut pdf = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = pdf.len();
    let mut x = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for o in offsets {
        let _ = writeln!(x, "{o:010} 00000 n ");
    }
    let _ = write!(x, "trailer\n<< /Size {} /Root 1 0 R /Producer (VisioCraft) >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1);
    pdf.extend_from_slice(x.as_bytes());
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;
    use visiocraft_doc::{Shape, ShapeId, ShapeKind, names};

    fn doc() -> Document {
        let mut d = Document::new();
        let mut a = Shape::new(ShapeId(1), ShapeKind::Shape);
        a.master = Some("flow.process".into());
        a.set(names::PIN_X, 3.0);
        a.set(names::PIN_Y, 3.0);
        a.text = Some("Hola <mundo> & más".into());
        d.pages[0].add(a);
        d
    }

    #[test]
    fn svg_pdf_png() {
        let d = doc();
        let s = svg(&d, &d.pages[0]);
        assert!(s.starts_with("<?xml") && s.contains("&lt;mundo&gt;") && s.contains("<path"));
        let p = pdf(&d, &[&d.pages[0]], None, 0.0);
        assert!(p.starts_with(b"%PDF-1.4") && p.ends_with(b"%%EOF\n"));
        let tiled = pdf(&d, &[&d.pages[0]], Some(paper("a4")), 0.25);
        let count = String::from_utf8_lossy(&tiled).matches("/Type /Page ").count();
        assert!(count >= 2, "tiled into {count} sheets");
        let img = png(&d, &d.pages[0], 72.0).unwrap();
        assert_eq!(&img[1..4], b"PNG");
    }
}
