//! VisioCraft export (L4): SVG, PDF and PNG from the same scene the canvas draws.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::fmt::Write as _;

use visiocraft_doc::kurbo::{Affine, BezPath, PathEl, Point, Rect};
use visiocraft_doc::{Document, Page};
use visiocraft_render::{Cap, Item, Paint, Scene, SceneOptions, View, build, encode_png, rasterize};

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
    for (i, item) in scene.items.iter().enumerate() {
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
                        let cap = match s.cap {
                            Cap::Flat => "",
                            Cap::Round => " stroke-linecap=\"round\"",
                            Cap::Extended => " stroke-linecap=\"square\"",
                        };
                        format!(
                            " stroke=\"{c}\" stroke-width=\"{}\" stroke-linejoin=\"round\"{}{cap}{dash}",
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
                let deco = match (run.underline, run.strike) {
                    (true, true) => " text-decoration=\"underline line-through\"",
                    (true, false) => " text-decoration=\"underline\"",
                    (false, true) => " text-decoration=\"line-through\"",
                    _ => "",
                };
                let family = if run.font.is_empty() { "Ubuntu, sans-serif".to_string() } else { format!("{}, Ubuntu, sans-serif", esc(&run.font)) };
                let (col, o) = rgba(&run.paint);
                let _ = writeln!(
                    out,
                    "<text data-shape=\"{shape}\" transform=\"matrix({} {} {} {} {} {})\" font-family=\"{family}\" font-size=\"{}\" fill=\"{col}\"{o}{weight}{style}{deco} xml:space=\"preserve\">{}</text>",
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
            Item::Image { shape, rect, png, clip } => {
                use base64::Engine;
                let data = base64::engine::general_purpose::STANDARD.encode(png);
                let group = clip.as_ref().map(|c| {
                    let _ = write!(out, "<clipPath id=\"c{i}\"><path d=\"{}\"/></clipPath><g clip-path=\"url(#c{i})\">", svg_d(c));
                });
                let _ = writeln!(
                    out,
                    "<image data-shape=\"{shape}\" transform=\"matrix(1 0 0 -1 0 {})\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"data:image/png;base64,{data}\"/>",
                    f(rect.y0 + rect.y1),
                    f(rect.x0),
                    f(rect.y0),
                    f(rect.width()),
                    f(rect.height())
                );
                if group.is_some() {
                    out.push_str("</g>\n");
                }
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

/// What the pages of a PDF share: pictures and degrees of transparency.
#[derive(Default)]
struct Shared {
    /// Hash, width, height, colours and opacity (compressed) of each picture.
    images: Vec<(u64, u32, u32, Vec<u8>, Vec<u8>)>,
    alphas: std::collections::BTreeSet<u8>,
}

fn squeeze(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = e.write_all(data);
    e.finish().unwrap_or_default()
}

impl Shared {
    fn image(&mut self, png: &[u8]) -> Option<usize> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        png.hash(&mut h);
        let key = h.finish();
        if let Some(i) = self.images.iter().position(|x| x.0 == key) {
            return Some(i);
        }
        let (w, h, data) = visiocraft_render::decode_png(png)?;
        let (mut rgb, mut alpha) = (Vec::new(), Vec::new());
        for p in data.as_chunks::<4>().0 {
            let a = u32::from(p[3]);
            for c in &p[..3] {
                rgb.push((u32::from(*c) * 255).checked_div(a).unwrap_or(0).min(255) as u8);
            }
            alpha.push(p[3]);
        }
        self.images.push((key, w, h, squeeze(&rgb), squeeze(&alpha)));
        Some(self.images.len() - 1)
    }
    /// The operator that sets the opacity of what follows.
    fn alpha(&mut self, a: f32) -> String {
        let a = (a.clamp(0.0, 1.0) * 100.0).round() as u8;
        self.alphas.insert(a);
        format!("/G{a} gs")
    }
}

/// The content stream drawing a scene (page units: inches, y-up, already scaled by the caller).
fn pdf_content(scene: &Scene, shared: &mut Shared) -> String {
    let mut out = String::new();
    for item in &scene.items {
        match item {
            Item::Path { path, fill, stroke, .. } => {
                let path = pdf_quads_to_cubics(path);
                if fill.is_none() && stroke.is_none() {
                    continue;
                }
                // The state comes before the path. Fill and line may differ in opacity.
                let see = |p: &Option<Paint>| p.map_or(1.0, |p| p.a);
                let (fa, sa) = (see(fill), see(&stroke.as_ref().map(|s| s.paint)));
                if fill.is_some() && stroke.is_some() && (fa - sa).abs() > 0.005 {
                    let (Some(fl), Some(st)) = (fill, stroke) else { continue };
                    let parts = [(Some(*fl), None), (None, Some(st.clone()))].map(|(fill, stroke)| Item::Path {
                        shape: visiocraft_doc::ShapeId(0),
                        path: path.clone(),
                        fill,
                        stroke,
                    });
                    out.push_str(&pdf_content(&Scene { items: parts.to_vec(), ..Scene::default() }, shared));
                    continue;
                }
                let _ = writeln!(out, "{}", shared.alpha(if fill.is_some() { fa } else { sa }));
                if let Some(s) = stroke {
                    let cap = match s.cap {
                        Cap::Flat => 0,
                        Cap::Round => 1,
                        Cap::Extended => 2,
                    };
                    let _ = writeln!(out, "{} {} w 1 j {cap} J", color_op(&s.paint, true), f(s.width.max(0.003)));
                    if s.dash.is_empty() {
                        out.push_str("[] 0 d\n");
                    } else {
                        let _ = writeln!(out, "[{}] 0 d", s.dash.iter().map(|d| f(*d)).collect::<Vec<_>>().join(" "));
                    }
                }
                if let Some(fl) = fill {
                    let _ = writeln!(out, "{}", color_op(fl, false));
                }
                pdf_path(&mut out, &path);
                match (fill, stroke) {
                    (Some(_), Some(_)) => out.push_str("B\n"),
                    (Some(_), None) => out.push_str("f\n"),
                    (None, Some(_)) => out.push_str("S\n"),
                    (None, None) => {}
                }
            }
            Item::Text { run, .. } => {
                // Text as outlines: exact, and no font embedding needed.
                let p = pdf_quads_to_cubics(&(run.transform * visiocraft_text::outline_in(&run.font, &run.text, run.size, Point::ZERO)));
                let _ = writeln!(out, "{}", shared.alpha(run.paint.a));
                pdf_path(&mut out, &p);
                let _ = writeln!(out, "{} f", color_op(&run.paint, false));
                for (on, height) in [(run.underline, -0.12), (run.strike, 0.26)] {
                    if on {
                        let w = visiocraft_text::measure_in(&run.font, &run.text, run.size);
                        let bar = visiocraft_doc::kurbo::Rect::new(0.0, run.size * (height - 0.03), w, run.size * (height + 0.03));
                        pdf_path(&mut out, &(run.transform * visiocraft_doc::kurbo::Shape::to_path(&bar, 1e-3)));
                        let _ = writeln!(out, "{} f", color_op(&run.paint, false));
                    }
                }
            }
            Item::Image { rect, png, clip, .. } => {
                let Some(i) = shared.image(png) else { continue };
                let _ = writeln!(out, "q {}", shared.alpha(1.0));
                if let Some(c) = clip {
                    pdf_path(&mut out, &pdf_quads_to_cubics(c));
                    out.push_str("W n\n");
                }
                let _ = writeln!(out, "{} 0 0 {} {} {} cm /Im{i} Do Q", f(rect.width()), f(rect.height()), f(rect.x0), f(rect.y0));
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
        None => {
            let mut shared = Shared::default();
            let sheets = pages
                .iter()
                .map(|page| {
                    let scene = build(doc, page, &SceneOptions { printing: true, ..SceneOptions::default() });
                    let r = export_rect(page, &scene);
                    let body = pdf_content(&scene, &mut shared);
                    let (x, y, w, h) = (f(r.x0), f(r.y0), f(r.width()), f(r.height()));
                    let content = format!(
                        "q 72 0 0 72 0 0 cm 1 0 0 1 {} {} cm {x} {y} {w} {h} re W n\n1 1 1 rg {x} {y} {w} {h} re f\n{body}Q\n",
                        f(-r.x0),
                        f(-r.y0)
                    );
                    (content, r.width() * 72.0, r.height() * 72.0)
                })
                .collect();
            pdf_sheets(sheets, &shared)
        }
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
    let mut shared = Shared::default();
    for page in pages {
        let scene = build(doc, page, &SceneOptions { printing: true, ..SceneOptions::default() });
        let r = export_rect(page, &scene);
        let body = pdf_content(&scene, &mut shared);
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
    let sheets = sheets
        .into_iter()
        .enumerate()
        .map(|(i, (mut content, name))| {
            let top = Band { sheet: i + 1, count, page_name: &name, x: m, y: ph - m - 0.18, w: pw - 2.0 * m };
            let bottom = Band { y: m + 0.06, ..top };
            content.push_str(&header_footer(&o.header, o, &top));
            content.push_str(&header_footer(&o.footer, o, &bottom));
            content.push_str("Q\n");
            (content, pw * 72.0, ph * 72.0)
        })
        .collect();
    pdf_sheets(sheets, &shared)
}

/// Assembles a PDF from (content stream, width pt, height pt) sheets.
fn pdf_sheets(sheets: Vec<(String, f64, f64)>, shared: &Shared) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = Vec::new();
    // 1 catalog, 2 pages, then (page, content) pairs, then the pictures with their masks.
    let kids: Vec<String> = (0..sheets.len()).map(|i| format!("{} 0 R", 3 + i * 2)).collect();
    let first = 3 + sheets.len() * 2;
    let images: String = (0..shared.images.len()).map(|i| format!("/Im{i} {} 0 R ", first + i * 2)).collect();
    let states: String = shared.alphas.iter().map(|a| format!("/G{a} << /ca {0} /CA {0} >> ", f(f64::from(*a) / 100.0))).collect();
    let resources = format!("<< /XObject << {images}>> /ExtGState << {states}>> >>");
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), sheets.len()).into());
    for (i, (content, w, h)) in sheets.iter().enumerate() {
        objects.push(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R /Resources {resources} >>", f(*w), f(*h), 4 + i * 2).into(),
        );
        objects.push(format!("<< /Length {} >>\nstream\n{content}endstream", content.len()).into());
    }
    for (i, (_, w, h, rgb, alpha)) in shared.images.iter().enumerate() {
        let mask = format!(" /SMask {} 0 R", first + i * 2 + 1);
        for (space, extra, data) in [("DeviceRGB", mask.as_str(), rgb), ("DeviceGray", "", alpha)] {
            let mut o = format!(
                "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /{space} /BitsPerComponent 8 /Interpolate true /Filter /FlateDecode{extra} /Length {} >>\nstream\n",
                data.len()
            )
            .into_bytes();
            o.extend_from_slice(data);
            o.extend_from_slice(b"\nendstream");
            objects.push(o);
        }
    }
    let mut pdf = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(o);
        pdf.extend_from_slice(b"\nendobj\n");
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

    /// Pictures came out as grey boxes and transparent colours as solid ones; every object must
    /// also start where the cross-reference table says.
    #[test]
    fn a_pdf_has_its_pictures_and_transparency() {
        use base64::Engine;
        let mut d = doc();
        let mut a = Shape::new(ShapeId(2), ShapeKind::Image);
        for (n, v) in [(names::PIN_X, 5.0), (names::PIN_Y, 5.0), (names::WIDTH, 1.0), (names::HEIGHT, 1.0)] {
            a.set(n, v);
        }
        a.image = Some(base64::engine::general_purpose::STANDARD.encode(png(&d, &d.pages[0], 10.0).unwrap()));
        d.pages[0].add(a);
        d.pages[0].shapes.get_mut(&ShapeId(1)).unwrap().set(names::FILL_TRANSPARENCY, 0.4);
        let p = pdf(&d, &[&d.pages[0]], None, 0.0);
        let text = String::from_utf8_lossy(&p);
        assert!(text.contains("/Subtype /Image") && text.contains("/SMask") && text.contains("/Im0 Do"));
        assert!(text.contains("/G60 << /ca 0.6 /CA 0.6 >>") && text.contains("/G60 gs"), "no transparency");
        let find = |what: &[u8]| p.windows(what.len()).position(|w| w == what).unwrap();
        let table = String::from_utf8_lossy(&p[find(b"xref\n")..]).into_owned();
        for (i, line) in table.lines().skip(3).take_while(|l| l.ends_with("n ") || l.ends_with(" n")).enumerate() {
            let at: usize = line[..10].parse().unwrap();
            assert!(p[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "object {}", i + 1);
        }
    }
}
