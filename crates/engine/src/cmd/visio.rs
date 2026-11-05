//! Visio extras: format painter, shadows, drawing tools, text boxes and callouts, borders &
//! titles, the pan & zoom window, accessibility and spelling checks, alt text, and queuing an
//! assistant request.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::{Cell, Color, ShapeId, ShapeKind, names};

use super::connector::{ConnectParams, connect};
use super::shape::{AddParams, add_master};
use super::{Ids, NoParams, Toggle, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

/// Cells the format painter copies.
const FORMAT_CELLS: &[&str] = &[
    names::FILL_FOREGND,
    names::FILL_PATTERN,
    names::FILL_TRANSPARENCY,
    names::LINE_COLOR,
    names::LINE_WEIGHT,
    names::LINE_PATTERN,
    names::ROUNDING,
    names::CHAR_SIZE,
    names::CHAR_COLOR,
    names::CHAR_STYLE,
    names::CHAR_FONT,
    names::PARA_HORZ_ALIGN,
    names::VERTICAL_ALIGN,
    "ShdwPattern",
    "ShdwOffsetX",
    "ShdwOffsetY",
    "ShdwForegnd",
    "ShdwForegndTrans",
    "BeginArrow",
    "EndArrow",
];

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PainterParams {
    /// Shapes to paint onto; omitted = pick up the format of the (first) selected shape.
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShadowParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `false` removes the shadow.
    #[serde(default)]
    pub on: Option<bool>,
    /// Offset in inches (x right, y up); default (0.06, -0.06).
    #[serde(default)]
    pub dx: Option<f64>,
    #[serde(default)]
    pub dy: Option<f64>,
    #[serde(default)]
    pub color: Option<String>,
    /// 0–1.
    #[serde(default)]
    pub transparency: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextBoxParams {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CalloutParams {
    #[serde(default)]
    pub text: Option<String>,
    /// The shape it points at (default: the selected shape).
    #[serde(default)]
    pub target: Option<u64>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TitleParams {
    /// Title text (default: the page name).
    #[serde(default)]
    pub title: Option<String>,
    /// `simple` (frame + title), `band` (coloured band) or `none` (removes them).
    #[serde(default)]
    pub style: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AltTextParams {
    #[serde(default)]
    pub id: Option<u64>,
    pub text: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpellParams {
    /// Words to accept (added to the document's dictionary).
    #[serde(default)]
    pub accept: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NextParams {
    /// Go backwards.
    #[serde(default)]
    pub back: bool,
}

/// Shapes in reading order (rows from the top, then left to right), connectors last.
pub fn reading_order(s: &Session) -> Vec<ShapeId> {
    let Some(page) = s.page() else { return vec![] };
    let mut v: Vec<(bool, f64, f64, ShapeId)> = page
        .shapes
        .values()
        .filter(|x| x.parent.is_none())
        .map(|x| {
            let b = visiocraft_doc::shape_bounds(&s.doc, page, x);
            (x.kind.is_one_d(), -(b.center().y * 4.0).round(), b.center().x, x.id)
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));
    v.into_iter().map(|x| x.3).collect()
}

/// A spoken description of a shape (for screen readers and the status bar).
pub fn describe(s: &Session, id: ShapeId) -> String {
    let Some(sh) = s.shape(id) else { return String::new() };
    let kind = s
        .doc
        .master_of(sh)
        .map(|m| if s.view.language == "en" { m.name.clone() } else { m.name_es.clone() })
        .unwrap_or_else(|| format!("{:?}", sh.kind));
    let text = s.doc.text(sh).replace('\n', " ");
    let alt = s.doc.value(sh, "User.AltText").text();
    let mut out = if text.trim().is_empty() { kind } else { format!("{kind} «{}»", text.trim()) };
    if sh.kind.is_one_d() {
        let name = |g: Option<visiocraft_doc::Glue>| g.and_then(|g| s.shape(g.shape)).map(|x| s.doc.text(x).trim().to_string()).unwrap_or_default();
        out = format!("{out}: {} → {}", name(sh.begin_glue), name(sh.end_glue));
    }
    if !alt.trim().is_empty() && !alt.starts_with('#') {
        out = format!("{out} — {alt}");
    }
    out
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AiRunParams {
    pub prompt: String,
    /// `ask`, `edit` (default) or `agent`.
    #[serde(default)]
    pub mode: Option<String>,
}

fn set_tool(s: &mut Session, t: &str) -> Result<Value, CmdError> {
    s.view.tool = t.to_string();
    Ok(json!({"tool": t}))
}

fn tagged(s: &mut Session, id: ShapeId, tag: &str) -> Result<(), CmdError> {
    s.set_cell(id, "User.vcTitle", Cell::value(tag))
}

fn title_block(s: &mut Session, p: TitleParams) -> Result<Value, CmdError> {
    let page = s.page;
    // Remove an existing border/title.
    let old: Vec<ShapeId> =
        s.page().map(|pg| pg.shapes.values().filter(|x| x.cells.contains_key("User.vcTitle")).map(|x| x.id).collect()).unwrap_or_default();
    for id in old {
        s.apply(Op::RemoveShape { page, id })?;
    }
    let style = p.style.as_deref().unwrap_or("simple");
    if style == "none" {
        return Ok(json!({"removed": true}));
    }
    let (w, h, name) = s.page().map(|pg| (pg.width, pg.height, pg.name.clone())).unwrap_or((8.5, 11.0, String::new()));
    let title: String = p.title.unwrap_or(name).chars().take(200).collect();
    let m = 0.25;
    let frame = add_master(
        s,
        &AddParams {
            master: "basic.rectangle".into(),
            x: Some(w / 2.0),
            y: Some(h / 2.0),
            width: Some(w - 2.0 * m),
            height: Some(h - 2.0 * m),
            text: Some(String::new()),
            container: None,
            select: Some(false),
        },
    )?;
    s.set_cell(frame, names::FILL_PATTERN, Cell::value(0.0))?;
    s.set_cell(frame, names::LINE_WEIGHT, Cell::value(2.0 / 72.0))?;
    tagged(s, frame, "border")?;
    let band_h = 0.6;
    let t = add_master(
        s,
        &AddParams {
            master: "basic.text".into(),
            x: Some(w / 2.0),
            y: Some(h - m - band_h / 2.0),
            width: Some(w - 2.0 * m),
            height: Some(band_h),
            text: Some(title.clone()),
            container: None,
            select: Some(false),
        },
    )?;
    s.set_cell(t, names::CHAR_SIZE, Cell::value(20.0 / 72.0))?;
    s.set_cell(t, names::CHAR_STYLE, Cell::value(1.0))?;
    if style == "band" {
        let accent = s.doc.theme.accent.first().cloned().unwrap_or_else(|| "#2F6FD0".into());
        s.set_cell(t, names::FILL_PATTERN, Cell::value(1.0))?;
        s.set_cell(t, names::FILL_FOREGND, Cell::value(accent.as_str()))?;
        s.set_cell(t, names::CHAR_COLOR, Cell::value("#FFFFFF"))?;
    }
    tagged(s, t, "title")?;
    // Behind everything else.
    s.selection = vec![frame, t];
    s.run("arrange.sendToBack", &json!({}))?;
    s.selection.clear();
    Ok(json!({"border": frame.0, "title": t.0, "text": title}))
}

/// WCAG relative luminance.
fn luminance(c: Color) -> f64 {
    let ch = |v: f32| {
        let v = f64::from(v.clamp(0.0, 1.0));
        if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
}

/// WCAG contrast ratio (1–21).
pub fn contrast(a: Color, b: Color) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn parse_color(v: &str) -> Option<Color> {
    serde_json::from_value(json!(v)).ok()
}

fn accessibility(s: &Session) -> Value {
    let mut issues = Vec::new();
    let doc = &s.doc;
    for pg in &doc.pages {
        if pg.name.starts_with("Page-") || pg.name.starts_with("Página-") {
            issues.push(json!({"page": pg.id, "kind": "pageName", "message": format!("la página «{}» tiene un nombre genérico", pg.name)}));
        }
        let bg = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        for sh in pg.shapes.values() {
            let text = doc.text(sh);
            let alt = doc.value(sh, "User.AltText").text();
            if sh.kind == ShapeKind::Image && alt.trim().is_empty() {
                issues.push(json!({"page": pg.id, "id": sh.id.0, "kind": "altText", "message": "imagen sin texto alternativo (shape.altText)"}));
            }
            if text.trim().is_empty() || sh.kind.is_one_d() {
                continue;
            }
            let size_pt = doc.num(sh, names::CHAR_SIZE) * 72.0;
            if size_pt.is_finite() && size_pt < 8.0 {
                issues.push(json!({"page": pg.id, "id": sh.id.0, "kind": "smallText", "message": format!("texto de {size_pt:.1} pt (mínimo recomendado 8 pt)")}));
            }
            let fg = parse_color(&doc.value(sh, names::CHAR_COLOR).text()).unwrap_or(Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
            let filled = doc.num(sh, names::FILL_PATTERN) > 0.0;
            let back = if filled { parse_color(&doc.value(sh, names::FILL_FOREGND).text()).unwrap_or(bg) } else { bg };
            let ratio = contrast(fg, back);
            if ratio < 4.5 {
                issues.push(json!({"page": pg.id, "id": sh.id.0, "kind": "contrast", "ratio": (ratio * 100.0).round() / 100.0, "message": format!("contraste {ratio:.2}:1 entre texto y fondo (WCAG pide 4.5:1)")}));
            }
        }
    }
    json!({"issues": issues, "count": issues.len()})
}

/// The words of a text (letters, apostrophes inside words).
fn words(t: &str) -> Vec<&str> {
    t.split(|c: char| !(c.is_alphabetic() || c == '\'')).filter(|w| w.chars().count() > 1).collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn system_words() -> &'static std::collections::HashSet<String> {
    use std::sync::OnceLock;
    static WORDS: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        // The user's own system dictionaries (never shipped with VisioCraft).
        let mut paths: Vec<String> = std::env::var("VISIOCRAFT_DICT").map(|v| v.split(':').map(str::to_string).collect()).unwrap_or_default();
        paths.extend(
            [
                "/usr/share/dict/words",
                "/usr/share/dict/spanish",
                "/usr/share/hunspell/es_ES.dic",
                "/usr/share/hunspell/en_US.dic",
                "/usr/share/myspell/es_ES.dic",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        let mut set = std::collections::HashSet::new();
        for p in paths {
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            for line in text.lines().take(2_000_000) {
                let w = line.split('/').next().unwrap_or("").trim().to_lowercase();
                if !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit()) {
                    set.insert(w);
                }
            }
        }
        set
    })
}

#[cfg(target_arch = "wasm32")]
fn system_words() -> &'static std::collections::HashSet<String> {
    use std::sync::OnceLock;
    static WORDS: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(std::collections::HashSet::new)
}

fn known(w: &str, dict: &std::collections::HashSet<String>, own: &[String]) -> bool {
    let l = w.to_lowercase();
    if own.iter().any(|o| o.eq_ignore_ascii_case(&l)) || dict.contains(&l) {
        return true;
    }
    // Simple inflections (plural, verb endings) on both languages.
    ["s", "es", "ed", "ing", "ly", "'s"].iter().any(|suf| l.strip_suffix(suf).is_some_and(|b| b.len() > 2 && dict.contains(b)))
}

fn spelling(s: &mut Session, p: SpellParams) -> Result<Value, CmdError> {
    let mut own: Vec<String> = s.doc.meta.dictionary.clone();
    if !p.accept.is_empty() {
        own.extend(
            p.accept.iter().map(|w| w.chars().filter(|c| c.is_alphabetic() || *c == '\'').take(60).collect::<String>()).filter(|w| !w.is_empty()),
        );
        own.sort();
        own.dedup();
        let mut meta = s.doc.meta.clone();
        meta.dictionary = own.clone();
        s.apply(Op::SetDoc { part: crate::DocPart::Meta, value: serde_json::to_value(meta).unwrap_or_default() })?;
    }
    let dict = system_words();
    let mut issues = Vec::new();
    for pg in &s.doc.pages {
        for sh in pg.shapes.values() {
            let text = s.doc.text(sh);
            let ws = words(text);
            for pair in ws.windows(2) {
                if let [a, b] = pair
                    && a.eq_ignore_ascii_case(b)
                {
                    issues
                        .push(json!({"page": pg.id, "id": sh.id.0, "kind": "repeated", "word": a, "message": format!("palabra repetida «{a} {b}»")}));
                }
            }
            if text.contains("  ") {
                issues.push(json!({"page": pg.id, "id": sh.id.0, "kind": "spaces", "message": "espacios dobles"}));
            }
            if dict.is_empty() {
                continue;
            }
            for w in ws {
                if !w.chars().any(|c| c.is_uppercase()) && !known(w, dict, &own) {
                    issues.push(
                        json!({"page": pg.id, "id": sh.id.0, "kind": "unknown", "word": w, "message": format!("«{w}» no está en el diccionario")}),
                    );
                }
            }
        }
    }
    Ok(
        json!({"issues": issues, "dictionary": if dict.is_empty() { "none (only repeated words and spacing are checked)" } else { "system" }, "words": dict.len()}),
    )
}

pub fn register(r: &mut Registry) {
    r.add(
        m("format.painter", "Format Painter", "Copiar formato", "Home", "Clipboard")
            .doc("Without ids: picks up the selected shape's format. With ids (or a new selection after picking up): paints it."),
        |s, p: PainterParams| match (&s.painter, &p.ids) {
            (Some(cells), Some(_)) => {
                let cells = cells.clone();
                let ids = s.targets(&p.ids);
                for id in &ids {
                    s.apply(Op::SetCells { page: s.page, id: *id, cells: cells.iter().map(|(n, c)| (n.clone(), Some(c.clone()))).collect() })?;
                }
                s.painter = None;
                Ok(json!({"painted": ids.len()}))
            }
            _ => {
                let Some(id) = s.selection.first().copied() else { return fail("select the shape whose format to copy") };
                let Some(sh) = s.shape(id) else { return fail("no such shape") };
                let cells: Vec<(String, Cell)> = FORMAT_CELLS
                    .iter()
                    .filter_map(|n| {
                        sh.cells.get(*n).cloned().or_else(|| s.doc.cell(sh, n).map(std::borrow::Cow::into_owned)).map(|c| (n.to_string(), c))
                    })
                    .collect();
                let n = cells.len();
                s.painter = Some(cells);
                Ok(json!({"picked": n}))
            }
        },
    );
    r.add(m("format.shadow", "Shadow", "Sombra", "Home", "Shape Styles"), |s, p: ShadowParams| {
        let ids = s.targets(&p.ids);
        let on = p.on.unwrap_or(true);
        let fin = |v: Option<f64>, d: f64| v.filter(|x| x.is_finite()).unwrap_or(d).clamp(-2.0, 2.0);
        let color = super::format::color(p.color.as_deref().unwrap_or("#000000"))?;
        let cells: Vec<(String, Option<Cell>)> = vec![
            ("ShdwPattern".into(), Some(Cell::value(if on { 1.0 } else { 0.0 }))),
            ("ShdwOffsetX".into(), Some(Cell::value(fin(p.dx, 0.06)))),
            ("ShdwOffsetY".into(), Some(Cell::value(fin(p.dy, -0.06)))),
            ("ShdwForegnd".into(), Some(Cell::value(color.as_str()))),
            ("ShdwForegndTrans".into(), Some(Cell::value(p.transparency.filter(|t| t.is_finite()).unwrap_or(0.7).clamp(0.0, 1.0)))),
        ];
        for id in &ids {
            s.apply(Op::SetCells { page: s.page, id: *id, cells: cells.clone() })?;
        }
        Ok(json!({"shapes": ids.len(), "shadow": on}))
    });
    for (id, label, es, group) in [
        ("tool.pointer", "Pointer Tool", "Herramienta Puntero", "Tools"),
        ("tool.connector", "Connector", "Conector", "Tools"),
        ("tool.text", "Text", "Texto", "Tools"),
        ("tool.pen", "Pen", "Lápiz", "Draw"),
        ("tool.highlighter", "Highlighter", "Marcador", "Draw"),
        ("tool.eraser", "Eraser", "Borrador", "Draw"),
    ] {
        let tab = if group == "Draw" { "Draw" } else { "Home" };
        let name = id.trim_start_matches("tool.");
        r.add(m(id, label, es, tab, group).ro(), move |s, _: NoParams| set_tool(s, name));
    }
    r.add(m("insert.text", "Text Box", "Cuadro de texto", "Insert", "Text"), |s, p: TextBoxParams| {
        let text = p.text.unwrap_or_else(|| "Texto".into());
        let width = p
            .width
            .filter(|w| w.is_finite() && *w > 0.05)
            .map(|w| w.min(40.0))
            .unwrap_or_else(|| (text.chars().count() as f64 * 0.09).clamp(0.6, 6.0));
        let id = add_master(
            s,
            &AddParams {
                master: "basic.text".into(),
                x: p.x,
                y: p.y,
                width: Some(width),
                height: None,
                text: Some(text),
                container: None,
                select: None,
            },
        )?;
        Ok(json!({"id": id.0}))
    });
    r.add(m("insert.callout", "Callout", "Globo", "Insert", "Diagram Parts"), |s, p: CalloutParams| {
        let target = p.target.map(ShapeId).or_else(|| s.selection.first().copied()).filter(|t| s.shape(*t).is_some());
        let (x, y) = match (p.x, p.y, target) {
            (Some(x), Some(y), _) => (x, y),
            (_, _, Some(t)) => (s.num(t, names::PIN_X) + 1.6, s.num(t, names::PIN_Y) + 1.0),
            _ => (p.x.unwrap_or(3.0), p.y.unwrap_or(6.0)),
        };
        let id = add_master(
            s,
            &AddParams {
                master: "basic.callout".into(),
                x: Some(x),
                y: Some(y),
                width: None,
                height: None,
                text: p.text,
                container: None,
                select: Some(true),
            },
        )?;
        let line = match target {
            Some(t) => {
                let c = connect(
                    s,
                    &ConnectParams {
                        from: id.0,
                        to: t.0,
                        text: None,
                        master: None,
                        style: Some("straight".into()),
                        from_point: None,
                        to_point: None,
                    },
                )?;
                s.set_cell(c, "LinePattern", Cell::value(2.0))?;
                s.set_cell(c, "EndArrow", Cell::value(0.0))?;
                Some(c.0)
            }
            None => None,
        };
        s.selection = vec![id];
        Ok(json!({"id": id.0, "line": line}))
    });
    r.add(m("page.title", "Borders & Titles", "Bordes y títulos", "Design", "Backgrounds"), title_block);
    r.add(m("view.panZoom", "Pan & Zoom", "Desplazar y zoom", "View", "Show").ro(), |s, p: Toggle| {
        s.view.pan_zoom = p.value.unwrap_or(!s.view.pan_zoom);
        Ok(json!({"panZoom": s.view.pan_zoom}))
    });
    r.add(
        m("review.accessibility", "Check Accessibility", "Comprobar accesibilidad", "Review", "Proofing")
            .ro()
            .doc("Text contrast (WCAG 4.5:1), text size, pictures without alt text, generic page names."),
        |s, _: NoParams| Ok(accessibility(s)),
    );
    r.add(
        m("review.spelling", "Spelling", "Ortografía", "Review", "Proofing")
            .doc("Repeated words and spacing always; unknown words against the system's own dictionaries (VISIOCRAFT_DICT, /usr/share/dict, hunspell) when present."),
        spelling,
    );
    r.add(m("shape.altText", "Alt Text", "Texto alternativo", "Review", "Proofing"), |s, p: AltTextParams| {
        let id = p.id.map(ShapeId).or_else(|| s.selection.first().copied()).ok_or_else(|| CmdError::Params("select a shape".into()))?;
        let text: String = p.text.chars().take(2000).collect();
        s.set_cell(id, "User.AltText", Cell::value(text.as_str()))?;
        ok()
    });
    r.add(
        m("ai.run", "Ask the Assistant", "Preguntar al asistente", "Home", "Assistant")
            .ro()
            .doc("Queues a request for the assistant (it runs with the user's own key in the app or the CLI)."),
        |s, p: AiRunParams| {
            let mode = p.mode.unwrap_or_else(|| "edit".into());
            if !matches!(mode.as_str(), "ask" | "edit" | "agent") {
                return fail("mode: ask, edit or agent");
            }
            s.ai_request = Some((p.prompt.chars().take(20_000).collect(), mode));
            Ok(json!({"queued": true}))
        },
    );
    r.add(
        m("select.next", "Next Shape", "Forma siguiente", "", "")
            .ro()
            .key("Tab")
            .doc("Selects the next shape in reading order (Shift+Tab: previous) and describes it."),
        |s, p: NextParams| {
            let order = reading_order(s);
            if order.is_empty() {
                return fail("the page is empty");
            }
            let cur = s.selection.first().and_then(|c| order.iter().position(|x| x == c));
            let n = order.len();
            let i = match (cur, p.back) {
                (None, false) => 0,
                (None, true) => n - 1,
                (Some(i), false) => (i + 1) % n,
                (Some(i), true) => (i + n - 1) % n,
            };
            let id = order.get(i).copied().ok_or_else(|| CmdError::Failed("no shape".into()))?;
            s.selection = vec![id];
            Ok(json!({"id": id.0, "position": i + 1, "of": n, "description": describe(s, id)}))
        },
    );
    let _ = Ids::default;
}
