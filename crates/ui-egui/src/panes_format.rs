//! The Format Shape pane: fill and line, effects, and size with the alternative text. Every
//! control runs a command on what is selected; the samples of its menus are drawn by the same
//! engine that draws the page.

use std::collections::HashMap;

use egui::{Align2, Color32, CornerRadius, Id, Key, Modifiers, Painter, Rect, Response, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use serde_json::{Value, json};
use visiocraft_engine::Session;
use visiocraft_engine::doc::kurbo::{Point, Vec2};
use visiocraft_engine::doc::{ShapeId, ShapeKind};
use visiocraft_render::{SceneOptions, View, build, rasterize};

use crate::i18n::{l, tl};
use crate::ribbon::{Extra, color_choice, color32};
use crate::theme::{Tokens, regular, title};
use crate::widgets::{dropdown, icon_button, menu_row, tip_card};
use crate::{VisioApp, icons};

/// What the pane keeps between frames.
#[derive(Default)]
pub struct FormatState {
    pub tab: usize,
    pub closed: std::collections::BTreeSet<&'static str>,
    samples: HashMap<String, TextureHandle>,
    sampler: Option<Box<Session>>,
    /// What is being written: the control, and its text.
    typing: Option<(Id, String)>,
    /// The steps to undo there were when the change in course began.
    since: usize,
    /// The controls with an access letter, in order.
    access: Vec<(char, Id)>,
    /// Where the bar was moved to.
    scroll: Option<f32>,
    /// The section to show next.
    go_to: Option<&'static str>,
}

impl FormatState {
    pub fn reset_textures(&mut self) {
        self.samples.clear();
    }
}

const SPIN: egui::Vec2 = vec2(82.0, 23.0);
const DROP: egui::Vec2 = vec2(46.0, 28.0);
const BIG_DROP: egui::Vec2 = vec2(62.0, 44.0);
const SAMPLE: (u32, u32) = (88, 68);

/// What is selected, read once per frame.
struct Now {
    id: Option<ShapeId>,
    one_d: bool,
}

impl Now {
    fn num(&self, app: &VisioApp, cell: &str) -> f64 {
        self.id.map_or(0.0, |i| app.session.num(i, cell))
    }
    fn has(&self, app: &VisioApp, cell: &str) -> bool {
        self.id.and_then(|i| app.session.shape(i)).is_some_and(|s| app.session.doc.cell(s, cell).is_some())
    }
    fn text(&self, app: &VisioApp, cell: &str) -> String {
        self.id.and_then(|i| app.session.shape(i)).map(|s| app.session.doc.value(s, cell).text()).unwrap_or_default()
    }
    fn color(&self, app: &VisioApp, cell: &str, or: &str) -> String {
        let c = self.text(app, cell);
        if c.len() == 7 && c.starts_with('#') { c } else { or.to_string() }
    }
    fn int(&self, app: &VisioApp, cell: &str) -> i64 {
        self.num(app, cell).round() as i64
    }
}

// ---------------------------------------------------------------------------------------------
// Pieces

/// "_Color": the text without the mark, and where the access letter is.
fn marked(label: &str) -> (String, Option<usize>) {
    (label.replacen('_', "", 1), label.find('_'))
}

fn job(label: &str, size: f32, ink: Color32) -> (egui::text::LayoutJob, Option<char>) {
    let (text, at) = marked(label);
    let plain = egui::TextFormat::simple(regular(size), ink);
    let mut j = egui::text::LayoutJob::default();
    let Some(key) = at.and_then(|i| text.get(i..)?.chars().next()) else {
        j.append(&text, 0.0, plain);
        return (j, None);
    };
    let i = at.unwrap_or(0);
    let end = i + key.len_utf8();
    j.append(text.get(..i).unwrap_or(""), 0.0, plain.clone());
    j.append(text.get(i..end).unwrap_or(""), 0.0, egui::TextFormat { underline: Stroke::new(1.0, ink), ..plain.clone() });
    j.append(text.get(end..).unwrap_or(""), 0.0, plain);
    (j, key.to_lowercase().next())
}

fn ink(ui: &Ui) -> Color32 {
    let t = Tokens::get(ui.ctx());
    if ui.is_enabled() { t.text } else { t.text_disabled }
}

/// The frame of a control: white box, grey edge, darker when the pointer is on it.
fn frame(ui: &Ui, r: Rect, resp: &Response) {
    let t = Tokens::get(ui.ctx());
    let lit = ui.is_enabled() && (resp.hovered() || resp.has_focus());
    ui.painter().rect(
        r.shrink(0.5),
        CornerRadius::same(4),
        if resp.hovered() && ui.is_enabled() { t.hover } else { t.ribbon },
        Stroke::new(
            1.0,
            if resp.has_focus() {
                t.accent
            } else if lit {
                t.text_dim
            } else {
                t.edge
            },
        ),
        egui::StrokeKind::Inside,
    );
}

/// A row: its label at the left (from `indent`) and its control at the right.
fn row<R>(
    ui: &mut Ui,
    app: &mut VisioApp,
    label: &str,
    indent: f32,
    height: f32,
    add: impl FnOnce(&mut Ui, &mut VisioApp, &str) -> (Option<Id>, R),
) -> R {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let (j, key) = job(label, 12.5, ink(ui));
    let name = j.text.clone();
    let g = ui.painter().layout_job(j);
    ui.painter().galley(pos2(r.min.x + indent, r.center().y - g.size().y / 2.0), g.clone(), ink(ui));
    let inner = Rect::from_min_max(pos2(r.min.x + indent + g.size().x + 8.0, r.min.y), r.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 6.0;
    let (id, out) = add(&mut child, app, &name);
    if let (Some(k), Some(id)) = (key, id) {
        app.panes.format.access.push((k, id));
    }
    out
}

/// A collapsible section.
fn section(ui: &mut Ui, app: &mut VisioApp, name: &'static str, add: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let t = Tokens::get(ui.ctx());
    let open = !app.panes.format.closed.contains(name);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let resp = ui.interact(r, Id::unique(("format-section", name)), Sense::click());
    if app.panes.format.go_to == Some(name) {
        app.panes.format.go_to = None;
        ui.scroll_to_rect(r, Some(egui::Align::Min));
    }
    if resp.hovered() {
        ui.painter().rect_filled(r, 4.0, t.hover);
    } else if resp.has_focus() {
        ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    }
    let shown = tl(name);
    let icon = if open { "chevronDown" } else { "chevronRight" };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 11.0, r.center().y), vec2(13.0, 13.0)), icon, t.icon, t.icon);
    ui.painter().text(pos2(r.min.x + 22.0, r.center().y), Align2::LEFT_CENTER, shown, title(ui.ctx(), 13.0), t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, shown));
    if resp.clicked() {
        if open {
            app.panes.format.closed.insert(name)
        } else {
            app.panes.format.closed.remove(name)
        };
    }
    if open {
        ui.add_enabled_ui(app.selected().is_some(), |ui| add(ui, app));
        ui.add_space(6.0);
    }
}

fn radio(ui: &mut Ui, app: &mut VisioApp, label: &str, on: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let c = ink(ui);
    let (j, key) = job(label, 12.5, c);
    let name = j.text.clone();
    let g = ui.painter().layout_job(j);
    ui.horizontal(|ui| {
        ui.add_space(21.0);
        let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 26.0, 23.0), Sense::click());
        let o = pos2(r.min.x + 7.0, r.center().y);
        let edge = if !ui.is_enabled() {
            t.text_disabled
        } else if on || resp.has_focus() {
            t.blue
        } else {
            t.edge
        };
        if resp.hovered() && !on {
            ui.painter().circle_filled(o, 6.0, t.hover);
        }
        if on {
            ui.painter().circle_stroke(o, 4.8, Stroke::new(3.4, edge));
        } else {
            ui.painter().circle_stroke(o, 6.0, Stroke::new(1.0, edge));
        }
        ui.painter().galley(pos2(r.min.x + 18.0, r.center().y - g.size().y / 2.0), g, c);
        let enabled = ui.is_enabled();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, on, &name));
        if let Some(k) = key {
            app.panes.format.access.push((k, resp.id));
        }
        resp.clicked() && !on
    })
    .inner
}

fn rule(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(r.min.x + 21.0..=r.max.x, r.center().y, Stroke::new(1.0, t.border));
}

/// A button that opens a menu; `paint` draws what it holds.
fn drop(ui: &mut Ui, size: egui::Vec2, name: &str, about: &str, paint: impl FnOnce(&Painter, Rect, &Tokens), menu: impl FnOnce(&mut Ui)) -> Id {
    let t = Tokens::get(ui.ctx());
    let on = ui.is_enabled();
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    frame(ui, r, &resp);
    paint(ui.painter(), Rect::from_min_max(r.min, pos2(r.max.x - 14.0, r.max.y)).shrink(3.0), &t);
    let c = if on { t.icon } else { t.text_disabled };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 10.0, r.center().y), vec2(9.0, 9.0)), "chevronDown", c, c);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, on, name));
    #[cfg(test)]
    if on {
        crate::widgets::BUTTONS.with(|b| b.borrow_mut().push((format!("format:{name}"), resp.rect)));
    }
    let (n, a) = (name.to_string(), about.to_string());
    let resp = resp.on_hover_ui(move |ui| tip_card(ui, &n, Some(a.as_str()).filter(|a| !a.is_empty()), None));
    if on {
        dropdown(ui, &resp, 130.0, menu);
    }
    resp.id
}

/// A box with a word that opens a list.
fn choose(ui: &mut Ui, width: f32, name: &str, names: &[(&str, &str)], now: Option<usize>) -> (Option<Id>, Option<usize>) {
    let mut chosen = None;
    let shown = now.and_then(|i| names.get(i)).map_or("", |n| l(n.0, n.1));
    let c = ink(ui);
    let id = drop(
        ui,
        vec2(width, 23.0),
        name,
        "",
        |p, r, _| {
            p.text(pos2(r.min.x + 3.0, r.center().y), Align2::LEFT_CENTER, shown, regular(12.5), c);
        },
        |ui| {
            for (i, n) in names.iter().enumerate() {
                if menu_row(ui, if now == Some(i) { "check" } else { "" }, l(n.0, n.1), "", true) {
                    chosen = Some(i);
                }
            }
        },
    );
    (Some(id), chosen)
}

/// How a number is shown and changed.
#[derive(Clone, Copy)]
struct Unit {
    suffix: &'static str,
    min: f64,
    max: f64,
    step: f64,
}

const PERCENT: Unit = Unit { suffix: " %", min: 0.0, max: 100.0, step: 1.0 };
const DEGREES: Unit = Unit { suffix: "°", min: 0.0, max: 359.9, step: 5.0 };

const fn points(max: f64) -> Unit {
    Unit { suffix: " pt", min: 0.0, max, step: 1.0 }
}

fn shown(v: f64, unit: &str) -> String {
    let mut s = format!("{v:.2}");
    s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
    if s == "-0" {
        s = "0".into();
    }
    if crate::i18n::language() == "es" {
        s = s.replace('.', ",");
    }
    s + unit
}

/// A number as people write it: comma or point, with or without its unit.
fn parse(text: &str) -> Option<f64> {
    let s: String = text.trim().replace(',', ".").chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+')).collect();
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

enum Change {
    /// A change of its own.
    New(f64),
    /// Part of the one in course (a drag, or a number being written).
    More(f64),
}

/// A box to write a number, with its two arrows. Empty when there is nothing to show.
fn spin(ui: &mut Ui, app: &mut VisioApp, key: Id, name: &str, now: Option<f64>, u: Unit) -> Option<Change> {
    let t = Tokens::get(ui.ctx());
    let on = ui.is_enabled();
    let (r, _) = ui.allocate_exact_size(SPIN, Sense::hover());
    let id = key.with("text");
    let field = Rect::from_min_max(r.min + vec2(6.0, 1.0), pos2(r.max.x - 17.0, r.max.y - 1.0));
    let back = ui.interact(r, key.with("frame"), Sense::hover());
    frame(ui, r, &back);
    let mine = app.panes.format.typing.as_ref().filter(|x| x.0 == id).map(|x| x.1.clone());
    let mut text = mine.unwrap_or_else(|| now.map_or(String::new(), |v| shown(v, u.suffix)));
    let edit = egui::TextEdit::singleline(&mut text)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(regular(12.5))
        .char_limit(16)
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::ZERO);
    let resp = ui.put(field, edit);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, on, name));
    if resp.has_focus() {
        ui.painter().rect_stroke(r.shrink(0.5), 4.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    let mut out = None;
    if resp.gained_focus() {
        app.panes.format.since = app.session.undo_depth();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()));
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
    }
    if resp.changed() {
        app.panes.format.typing = Some((id, text.clone()));
        out = parse(&text).map(|v| Change::More(v.clamp(u.min, u.max)));
    }
    let mut step = 0.0;
    if resp.has_focus() {
        let (up, down) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown)));
        step = f64::from(i8::from(up) - i8::from(down));
    }
    if resp.lost_focus() && app.panes.format.typing.as_ref().is_some_and(|x| x.0 == id) {
        app.panes.format.typing = None;
    }
    let c = if on { t.icon } else { t.text_disabled };
    for (half, way, icon) in [(0.0, 1.0, "chevronUp"), (0.5, -1.0, "chevronDown")] {
        let b = Rect::from_min_size(pos2(r.max.x - 16.0, r.min.y + 1.0 + half * (r.height() - 2.0)), vec2(15.0, r.height() / 2.0 - 1.0));
        let a = ui.interact(b, key.with(icon), Sense::click());
        if a.hovered() && on {
            ui.painter().rect_filled(b, 3.0, t.pressed);
        }
        icons::paint(ui.painter(), Rect::from_center_size(b.center(), vec2(8.0, 8.0)), icon, c, c);
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, format!("{name} {}", if way > 0.0 { "+" } else { "−" })));
        if a.clicked() {
            step = way;
        }
    }
    if step != 0.0 && on {
        app.panes.format.typing = None;
        out = Some(Change::New((now.unwrap_or(0.0) + step * u.step).clamp(u.min, u.max)));
    }
    out
}

/// The line with a mark at the left of a number.
fn slider(ui: &mut Ui, app: &mut VisioApp, key: Id, name: &str, now: Option<f64>, u: Unit) -> Option<Change> {
    let t = Tokens::get(ui.ctx());
    let w = ui.available_width().min(92.0);
    if w < 24.0 {
        return None;
    }
    let (r, _) = ui.allocate_exact_size(vec2(w, 23.0), Sense::hover());
    let resp = ui.interact(r, key.with("slider"), Sense::click_and_drag());
    let (x0, x1) = (r.min.x + 2.0, r.max.x - 2.0);
    let k = ((now.unwrap_or(u.min) - u.min) / (u.max - u.min)).clamp(0.0, 1.0) as f32;
    let x = x0 + (x1 - x0) * k;
    let on = ui.is_enabled();
    let c = if on { t.text_dim } else { t.text_disabled };
    ui.painter().hline(x0..=x1, r.center().y, Stroke::new(1.0, c));
    let lit = on && (resp.hovered() || resp.dragged() || resp.has_focus());
    ui.painter().rect_filled(
        Rect::from_center_size(pos2(x, r.center().y), vec2(if lit { 5.0 } else { 2.0 }, 11.0)),
        1.0,
        if lit { t.accent } else { c },
    );
    resp.widget_info(|| egui::WidgetInfo::slider(on, now.unwrap_or(u.min), name));
    if !on {
        return None;
    }
    if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()) {
        app.panes.format.since = app.session.undo_depth();
    }
    if resp.has_focus() {
        let (more, less) = ui.input(|i| (i.key_pressed(Key::ArrowRight), i.key_pressed(Key::ArrowLeft)));
        if more != less {
            let v = now.unwrap_or(u.min) + if more { u.step } else { -u.step };
            return Some(Change::New(v.clamp(u.min, u.max)));
        }
    }
    let p = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked())?;
    let v = u.min + (u.max - u.min) * f64::from(((p.x - x0) / (x1 - x0)).clamp(0.0, 1.0));
    let v = (v / u.step).round() * u.step;
    (now != Some(v)).then_some(Change::More(v))
}

/// Runs a change; those of one drag, or of one number written, are undone together.
fn apply(app: &mut VisioApp, c: Change, cmd: &str, params: impl Fn(f64) -> Value) {
    let (v, more) = match c {
        Change::New(v) => (v, false),
        Change::More(v) => (v, true),
    };
    if app.run(cmd, params(v)).is_ok() && more {
        let label = app.session.registry.get(cmd).map_or("Format", |c| c.label);
        let since = app.panes.format.since;
        app.session.merge_undo_since(since, label);
    }
}

/// A row with a number and, if asked, its slider.
#[allow(clippy::too_many_arguments)]
fn number(ui: &mut Ui, app: &mut VisioApp, label: &str, now: Option<f64>, u: Unit, slide: bool, cmd: &str, params: impl Fn(f64) -> Value) {
    let key = ui.scope_id().with((label, cmd, app.selected().map(|s| s.0)));
    let change = row(ui, app, label, 21.0, 28.0, |ui, app, name| {
        let a = spin(ui, app, key, name, now, u);
        let b = if slide { slider(ui, app, key, name, now, u) } else { None };
        (Some(key.with("text")), a.or(b))
    });
    if let Some(c) = change {
        apply(app, c, cmd, params);
    }
}

/// The icon of a colour menu with the colour under it, as in the ribbon.
fn color_drop(ui: &mut Ui, app: &mut VisioApp, name: &str, about: &str, icon: &str, now: Option<&str>, auto: Option<&str>) -> (Id, Option<String>) {
    let mut chosen = None;
    let on = ui.is_enabled();
    let salt = (name.to_string(), icon.to_string(), ui.scope_id());
    let id = drop(
        ui,
        DROP,
        name,
        about,
        |p, r, t| {
            let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
            icons::paint(p, Rect::from_center_size(r.center() - vec2(0.0, 2.0), vec2(16.0, 16.0)), icon, c, a);
            if let Some(c) = now.filter(|_| on) {
                let bar = Rect::from_center_size(pos2(r.center().x, r.max.y - 2.0), vec2(16.0, 4.0));
                p.rect(bar, 0.0, color32(c), Stroke::new(0.5, t.border), egui::StrokeKind::Outside);
            }
        },
        |ui| {
            if let Some(c) = color_choice(ui, app, salt, Extra { none: auto, ..Extra::default() }) {
                chosen = Some(c);
            }
        },
    );
    (id, chosen)
}

/// A row with a colour; returns the one chosen.
fn color_row(ui: &mut Ui, app: &mut VisioApp, label: &str, icon: &str, now: Option<&str>) -> Option<String> {
    row(ui, app, label, 21.0, 33.0, |ui, app, name| {
        let (id, c) = color_drop(ui, app, name, "", icon, now, None);
        (Some(id), c)
    })
}

// ---------------------------------------------------------------------------------------------
// Samples

type Steps = Vec<(&'static str, Value)>;

/// A grey square with a look applied, drawn by the engine. Three are drawn per frame.
fn sample(app: &mut VisioApp, ctx: &egui::Context, steps: &Steps) -> Option<TextureHandle> {
    let key = steps.iter().map(|(c, p)| format!("{c}{p}")).collect::<String>();
    if let Some(t) = app.panes.format.samples.get(&key) {
        return Some(t.clone());
    }
    let pass = ctx.cumulative_pass_nr();
    let last = Id::unique("format-sample-pass");
    let drawn = ctx.data(|d| d.get_temp::<(u64, u8)>(last)).filter(|x| x.0 == pass).map_or(0, |x| x.1);
    if drawn >= 3 {
        ctx.request_repaint();
        return None;
    }
    ctx.data_mut(|d| d.insert_temp(last, (pass, drawn + 1)));
    let s = app.panes.format.sampler.get_or_insert_with(|| Box::new(Session::new()));
    let _ = s.run("select.all", &json!({}));
    if !s.selection.is_empty() {
        let _ = s.run("shape.delete", &json!({}));
    }
    s.run("shape.add", &json!({"master": "basic.rectangle", "x": 4.0, "y": 4.0, "width": 0.86, "height": 0.86})).ok()?;
    s.run("format.fill", &json!({"color": "#C9CBCE"})).ok()?;
    s.run("format.line", &json!({"color": "#4A4D52", "weight": 1.5, "rounding": 0.1})).ok()?;
    for (cmd, p) in steps {
        s.run(cmd, p).ok()?;
    }
    s.reset_history();
    let page = s.page()?;
    let c = Point::new(4.0, 4.0);
    let scale = 52.0;
    let v = View {
        origin: Point::new(c.x, c.y) + Vec2::new(-f64::from(SAMPLE.0) / 2.0 / scale, f64::from(SAMPLE.1) / 2.0 / scale),
        scale,
        width: SAMPLE.0,
        height: SAMPLE.1,
    };
    let pm = rasterize(&build(&s.doc, page, &SceneOptions::default()), &v, None)?;
    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
    let t = ctx.load_texture(format!("format-{key}"), img, egui::TextureOptions::LINEAR);
    app.panes.format.samples.insert(key, t.clone());
    Some(t)
}

pub(crate) fn paint_sample(p: &Painter, r: Rect, t: Option<&TextureHandle>) {
    let Some(t) = t else { return };
    let k = (r.width() / SAMPLE.0 as f32).min(r.height() / SAMPLE.1 as f32);
    let to = Rect::from_center_size(r.center(), vec2(SAMPLE.0 as f32, SAMPLE.1 as f32) * k);
    p.image(t.id(), to, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// The sample of an effect. Shadows need something light behind them, as they have on the page.
pub(crate) fn paint_effect(ui: &Ui, r: Rect, t: Option<&TextureHandle>) {
    if t.is_some() && Tokens::get(ui.ctx()).dark {
        ui.painter().rect_filled(r, egui::CornerRadius::same(4), Color32::from_gray(238));
    }
    paint_sample(ui.painter(), r, t);
}

/// One entry of a menu of samples: what it is called, how it is drawn and what it runs.
pub(crate) struct Look {
    name: String,
    draw: Steps,
    run: (&'static str, Value),
}

impl Look {
    /// The sample is the command itself.
    fn same(name: impl Into<String>, cmd: &'static str, p: Value) -> Look {
        Look { name: name.into(), draw: vec![(cmd, p.clone())], run: (cmd, p) }
    }
}

/// The samples of a menu, four to a row; the chosen one is run.
fn looks(ui: &mut Ui, app: &mut VisioApp, list: &[Look], now: Option<usize>) {
    let t = Tokens::get(ui.ctx());
    ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
    let mut chosen = None;
    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
        for (n, line) in list.chunks(4).enumerate() {
            ui.horizontal(|ui| {
                for (i, x) in line.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(58.0, 48.0), Sense::click());
                    let on = now == Some(n * 4 + i);
                    crate::widgets::bg(ui, r, &resp, on, &t);
                    let tex = sample(app, ui.ctx(), &x.draw);
                    paint_sample(ui.painter(), r.shrink(3.0), tex.as_ref());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &x.name));
                    #[cfg(test)]
                    crate::widgets::ROWS.with(|v| v.borrow_mut().push((x.name.clone(), r)));
                    if resp.on_hover_text(&x.name).clicked() {
                        chosen = Some(n * 4 + i);
                    }
                }
            });
        }
    });
    if let Some(x) = chosen.and_then(|i| list.get(i)) {
        let _ = app.run(x.run.0, x.run.1.clone());
        ui.close();
    }
}

/// A row whose menu holds samples.
fn presets(ui: &mut Ui, app: &mut VisioApp, label: &str, size: egui::Vec2, face: &Steps, list: &[Look], now: Option<usize>) {
    row(ui, app, label, 21.0, size.y + 5.0, |ui, app, name| {
        let tex = sample(app, ui.ctx(), face);
        (Some(drop(ui, size, name, "", |p, r, _| paint_sample(p, r, tex.as_ref()), |ui| looks(ui, app, list, now))), ())
    });
}

/// [`presets`] for an effect: the gallery of the Home tab's menu.
fn gallery(ui: &mut Ui, app: &mut VisioApp, label: &str, size: egui::Vec2, face: &Steps, effect: usize) {
    row(ui, app, label, 21.0, size.y + 5.0, |ui, app, name| {
        let tex = sample(app, ui.ctx(), face);
        let columns = EFFECTS.get(effect).map_or(4, |e| e.columns);
        let menu = |ui: &mut Ui| {
            let list = shelves(app, effect);
            let now = current(app, effect, &list);
            shelf_menu(ui, app, &list, columns, now);
        };
        (Some(drop(ui, size, name, "", |p, r, _| paint_sample(p, r, tex.as_ref()), menu)), ())
    });
}

// ---------------------------------------------------------------------------------------------
// Fill and line

const GRADIENTS: [(&str, &str); 3] = [("Linear", "Lineal"), ("Radial", "Radial"), ("Rectangular", "Rectangular")];

/// The rows of a gradient: its two colours, its form and its direction.
fn gradient(ui: &mut Ui, app: &mut VisioApp, now: &Now, kind: &'static str) {
    let cell = |c: &str| format!("{kind}Gradient.GradientStopColor{c}");
    let from = now.color(app, &cell("1"), "#DCE8F7");
    // The last stop: a drawing from elsewhere may have more than two.
    let last = (2..=10).rev().map(|i| cell(&i.to_string())).find(|c| now.has(app, c)).unwrap_or_else(|| cell("2"));
    let to = now.color(app, &last, "#FFFFFF");
    let form = match now.int(app, &format!("{kind}GradientDir")) {
        0 => 0,
        1..=7 => 1,
        _ => 2,
    };
    let angle = now.num(app, &format!("{kind}GradientAngle")).to_degrees().rem_euclid(360.0);
    let cmd = if kind == "Fill" { "format.fill" } else { "format.line" };
    let with = |from: &str, to: &str, form: usize, angle: f64| {
        let form = ["linear", "radial", "rectangular"].get(form).copied().unwrap_or("linear");
        json!({"gradient": {"from": from, "to": to, "shape": form, "angle": angle}})
    };
    let icon = if kind == "Fill" { "paneFill" } else { "paneLine" };
    if let Some(c) = color_row(ui, app, l("_First color", "_Color inicial"), icon, Some(&from)) {
        let _ = app.run(cmd, with(&c, &to, form, angle));
    }
    if let Some(c) = color_row(ui, app, l("_Last color", "Color _final"), icon, Some(&to)) {
        let _ = app.run(cmd, with(&from, &c, form, angle));
    }
    let picked = row(ui, app, l("T_ype", "Ti_po"), 21.0, 28.0, |ui, _, name| choose(ui, 104.0, name, &GRADIENTS, Some(form)));
    if let Some(i) = picked {
        let _ = app.run(cmd, with(&from, &to, i, angle));
    }
    if form == 0 {
        number(ui, app, l("Angl_e", "Án_gulo"), Some(angle), DEGREES, false, cmd, |v| with(&from, &to, 0, v));
    }
}

fn fill(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    let pattern = now.int(app, "FillPattern");
    let mode = match pattern {
        i64::MIN..=0 => 0,
        _ if now.num(app, "FillGradientEnabled") > 0.0 => 2,
        2..=24 => 3,
        _ => 1,
    };
    let mode = if now.id.is_none() { 1 } else { mode };
    let color = now.color(app, "FillForegnd", "#DCE8F7");
    for (i, name) in [
        l("_No fill", "_Sin relleno"),
        l("_Solid fill", "R_elleno sólido"),
        l("_Gradient fill", "Relleno _degradado"),
        l("P_attern fill", "R_elleno de trama"),
    ]
    .into_iter()
    .enumerate()
    {
        if radio(ui, app, name, mode == i) {
            let p = match i {
                0 => json!({"color": "none"}),
                1 => json!({"pattern": 1}),
                2 => {
                    let to = if color == "#FFFFFF" { now.color(app, "LineColor", "#2F5D8A") } else { "#FFFFFF".into() };
                    json!({"gradient": {"from": color, "to": to, "angle": 270}})
                }
                _ => json!({"pattern": 2, "background": "#FFFFFF"}),
            };
            let _ = app.run("format.fill", p);
        }
    }
    rule(ui);
    if mode == 0 {
        return;
    }
    if mode == 2 {
        gradient(ui, app, now, "Fill");
    } else {
        // A colour chosen for a pattern keeps the pattern.
        let keep = if mode == 3 { pattern } else { 1 };
        if let Some(c) = color_row(ui, app, "_Color", "paneFill", Some(&color)) {
            let _ = app.run("format.fill", json!({"color": c, "pattern": keep}));
            app.ui.fill_color = c;
        }
    }
    if mode == 3 {
        let paper = now.color(app, "FillBkgnd", "#FFFFFF");
        if let Some(c) = color_row(ui, app, l("_Background", "Color de _fondo"), "paneFill", Some(&paper)) {
            let _ = app.run("format.fill", json!({"background": c}));
        }
        let list: Vec<Look> = (2..=24)
            .map(|k| {
                let p = json!({"pattern": k});
                let draw = vec![("format.fill", json!({"pattern": k, "color": "#4A4D52", "background": "#FFFFFF"}))];
                Look { name: format!("{} {}", l("Pattern", "Trama"), k - 1), draw, run: ("format.fill", p) }
            })
            .collect();
        let face = list.get((pattern - 2).max(0) as usize).map(|x| x.draw.clone()).unwrap_or_default();
        presets(ui, app, l("_Pattern", "Tra_ma"), DROP, &face, &list, usize::try_from(pattern - 2).ok());
    }
    let t = now.id.is_some().then_some(now.num(app, "FillForegndTrans") * 100.0);
    number(ui, app, l("_Transparency", "T_ransparencia"), t, PERCENT, true, "format.fill", |v| json!({"transparency": v / 100.0}));
}

const DASHES: [(&str, &str); 6] = [
    ("Solid", "Continua"),
    ("Dashes", "Guiones"),
    ("Dots", "Puntos"),
    ("Dash and dot", "Guion y punto"),
    ("Dash and two dots", "Guion y dos puntos"),
    ("Long dashes", "Guiones largos"),
];
const COMPOUND: [(&str, &str); 5] =
    [("Single", "Sencilla"), ("Double", "Doble"), ("Thick and thin", "Gruesa y fina"), ("Thin and thick", "Fina y gruesa"), ("Triple", "Triple")];
const CAPS: [(&str, &str); 3] = [("Round", "Redondo"), ("Square", "Cuadrado"), ("Extended", "Extendido")];
const ARROWS: [(u32, &str, &str); 9] = [
    (0, "None", "Ninguna"),
    (1, "Filled", "Rellena"),
    (2, "Open", "Abierta"),
    (3, "Hollow", "Hueca"),
    (5, "Dot", "Círculo"),
    (6, "Hollow diamond", "Rombo hueco"),
    (7, "Diamond", "Rombo"),
    (10, "One", "Uno"),
    (11, "Many", "Muchos"),
];
const ARROW_SIZES: [(&str, &str); 7] = [
    ("Very small", "Muy pequeño"),
    ("Small", "Pequeño"),
    ("Medium", "Medio"),
    ("Large", "Grande"),
    ("Extra large", "Muy grande"),
    ("Jumbo", "Enorme"),
    ("Colossal", "Colosal"),
];
/// Radii offered, in millimetres.
const ROUNDS: [f64; 6] = [0.0, 1.0, 2.0, 3.0, 5.0, 8.0];

/// A menu row with a drawing of what it does and its name.
pub(crate) fn drawn_row(ui: &mut Ui, name: &str, on: bool, paint: impl FnOnce(&Painter, Rect, Color32)) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(210.0, 26.0), Sense::click());
    crate::widgets::bg(ui, r, &resp, on, &t);
    paint(ui.painter(), Rect::from_min_size(r.min + vec2(8.0, 4.0), vec2(62.0, 18.0)), t.text);
    ui.painter().text(pos2(r.min.x + 82.0, r.center().y), Align2::LEFT_CENTER, name, regular(12.5), t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    #[cfg(test)]
    crate::widgets::ROWS.with(|v| v.borrow_mut().push((name.to_string(), r)));
    if resp.clicked() {
        ui.close();
        return true;
    }
    false
}

pub(crate) fn dash_sample(p: &Painter, r: Rect, c: Color32, kind: u32) {
    let line = [r.left_center(), r.right_center()];
    let d: Vec<f32> = visiocraft_pathops::dashes(kind, 1.0 / 36.0).iter().map(|v| (*v * 54.0) as f32).collect();
    if d.is_empty() {
        p.line_segment(line, Stroke::new(1.5, c));
        return;
    }
    let (on, off): (Vec<f32>, Vec<f32>) = d.chunks(2).map(|x| (x.first().copied().unwrap_or(1.0), x.get(1).copied().unwrap_or(1.0))).unzip();
    p.extend(egui::Shape::dashed_line_with_offset(&line, Stroke::new(1.5, c), &on, &off, 0.0));
}

fn compound_sample(p: &Painter, r: Rect, c: Color32, kind: usize) {
    let lines: &[(f32, f32)] = match kind {
        1 => &[(-3.0, 2.0), (3.0, 2.0)],
        2 => &[(-2.0, 5.0), (4.0, 1.5)],
        3 => &[(-4.0, 1.5), (2.0, 5.0)],
        4 => &[(-4.5, 1.5), (0.0, 3.0), (4.5, 1.5)],
        _ => &[(0.0, 4.0)],
    };
    for (y, w) in lines {
        p.hline(r.x_range(), r.center().y + y, Stroke::new(*w, c));
    }
}

pub(crate) fn arrow_sample(p: &Painter, r: Rect, c: Color32, kind: u32, begin: bool) {
    let (a, b) = if begin { (r.right_center(), r.left_center()) } else { (r.left_center(), r.right_center()) };
    p.line_segment([a, b], Stroke::new(1.5, c));
    let dir = Vec2::new(f64::from(b.x - a.x), 0.0);
    // The same arrowheads as on the page, 90 points to the inch.
    let Some(h) = visiocraft_pathops::arrow(kind, Point::new(0.0, 0.0), dir, 0.01) else { return };
    let pts: Vec<egui::Pos2> = visiocraft_pathops::polyline(&h.path).iter().map(|q| pos2(b.x + q.x as f32 * 90.0, b.y - q.y as f32 * 90.0)).collect();
    if h.filled {
        p.add(egui::Shape::convex_polygon(pts, c, Stroke::NONE));
    } else if matches!(kind, 3 | 6) {
        p.add(egui::Shape::convex_polygon(pts, Tokens::get(p.ctx()).ribbon, Stroke::new(1.2, c)));
    } else {
        p.add(egui::Shape::line(pts, Stroke::new(1.2, c)));
    }
}

fn round_sample(p: &Painter, r: Rect, c: Color32, radius: f32) {
    let r = Rect::from_min_size(r.min, vec2(r.width().min(26.0), r.height()));
    let k = radius.min(r.height());
    let mut pts = vec![r.left_top()];
    let o = pos2(r.max.x - k, r.min.y + k);
    pts.extend((0..=8).map(|i| {
        let a = std::f32::consts::FRAC_PI_2 * (1.0 - i as f32 / 8.0);
        pos2(o.x + k * a.cos(), o.y - k * a.sin())
    }));
    pts.push(r.right_bottom());
    p.add(egui::Shape::line(pts, Stroke::new(1.5, c)));
}

fn icon_face(icon: &'static str, on: bool) -> impl FnOnce(&Painter, Rect, &Tokens) {
    move |p, r, t| {
        let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
        icons::paint(p, Rect::from_center_size(r.center(), vec2(19.0, 19.0)), icon, c, a);
    }
}

/// A row whose menu has drawings: returns the entry chosen.
fn drawn_menu(
    ui: &mut Ui,
    app: &mut VisioApp,
    label: &str,
    icon: &'static str,
    names: &[String],
    now: Option<usize>,
    paint: impl Fn(&Painter, Rect, Color32, usize),
) -> Option<usize> {
    let mut chosen = None;
    row(ui, app, label, 21.0, 33.0, |ui, _, name| {
        let on = ui.is_enabled();
        let id = drop(ui, DROP, name, "", icon_face(icon, on), |ui| {
            for (i, n) in names.iter().enumerate() {
                if drawn_row(ui, n, now == Some(i), |p, r, c| paint(p, r, c, i)) {
                    chosen = Some(i);
                }
            }
        });
        (Some(id), ())
    });
    chosen
}

fn names(list: &[(&str, &str)]) -> Vec<String> {
    list.iter().map(|n| l(n.0, n.1).to_string()).collect()
}

fn lines(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    let pattern = now.int(app, "LinePattern");
    let mode = match pattern {
        _ if now.id.is_none() => 1,
        i64::MIN..=0 => 0,
        _ if now.num(app, "LineGradientEnabled") > 0.0 => 2,
        _ => 1,
    };
    let color = now.color(app, "LineColor", "#2F5D8A");
    for (i, name) in [l("_No line", "_Sin línea"), l("_Solid line", "_Línea sólida"), l("_Gradient line", "Línea _degradada")].into_iter().enumerate()
    {
        if radio(ui, app, name, mode == i) {
            let p = match i {
                0 => json!({"color": "none"}),
                1 => json!({"color": color}),
                _ => json!({"gradient": {"from": color, "to": "#9FC3EA", "angle": 0}}),
            };
            let _ = app.run("format.line", p);
        }
    }
    rule(ui);
    if mode == 0 {
        return;
    }
    if mode == 2 {
        gradient(ui, app, now, "Line");
    } else {
        if let Some(c) = color_row(ui, app, "_Color", "paneLine", Some(&color)) {
            let _ = app.run("format.line", json!({"color": c}));
            app.ui.line_color = c;
        }
    }
    let some = |v: f64| now.id.is_some().then_some(v);
    number(
        ui,
        app,
        l("_Transparency", "T_ransparencia"),
        some(now.num(app, "LineColorTrans") * 100.0),
        PERCENT,
        true,
        "format.line",
        |v| json!({"transparency": v / 100.0}),
    );
    let width = Unit { step: 0.25, ..points(72.0) };
    number(ui, app, l("_Width", "_Ancho"), some(now.num(app, "LineWeight") * 72.0), width, false, "format.line", |v| json!({"weight": v}));
    let kind = usize::try_from(now.int(app, "CompoundType")).ok();
    if let Some(i) = drawn_menu(ui, app, l("Com_pound type", "Tipo com_puesto"), "compound", &names(&COMPOUND), kind, compound_sample) {
        let _ = app.run("format.line", json!({"compound": i}));
    }
    let dash = usize::try_from(pattern - 1).ok();
    if let Some(i) =
        drawn_menu(ui, app, l("_Dash type", "Tipo de _guion"), "dashes", &names(&DASHES), dash, |p, r, c, i| dash_sample(p, r, c, i as u32 + 1))
    {
        let _ = app.run("format.line", json!({"pattern": i + 1}));
    }
    let cap = if now.has(app, "LineCap") { usize::try_from(now.int(app, "LineCap")).ok() } else { Some(1) };
    if let Some(i) = row(ui, app, l("C_ap type", "Tipo de r_emate"), 21.0, 28.0, |ui, _, name| choose(ui, 88.0, name, &CAPS, cap)) {
        let _ = app.run("format.line", json!({"cap": i}));
    }
    ui.add_enabled_ui(!now.one_d, |ui| {
        let mm: Vec<String> = ROUNDS.iter().map(|v| shown(*v, " mm")).collect();
        let round = now.num(app, "Rounding") * 25.4;
        let at = ROUNDS.iter().position(|v| (v - round).abs() < 0.01);
        let label = l("_Rounding presets", "_Valores preestablecidos de redondeo");
        if let Some(v) =
            drawn_menu(ui, app, label, "roundCorner", &mm, at, |p, r, c, i| round_sample(p, r, c, ROUNDS.get(i).map_or(0.0, |v| *v as f32 * 2.2)))
                .and_then(|i| ROUNDS.get(i))
        {
            let _ = app.run("format.line", json!({"rounding": v / 25.4}));
        }
        let u = Unit { suffix: " mm", min: 0.0, max: 254.0, step: 0.5 };
        number(ui, app, l("Rounding si_ze", "Ta_maño de redondeo"), some(round), u, false, "format.line", |v| json!({"rounding": v / 25.4}));
    });
    ui.add_enabled_ui(now.one_d, |ui| {
        for (begin, kind, size, cells) in [
            (
                true,
                l("Begin Arrow t_ype", "Tipo ini_cial de flecha"),
                l("Begin Arrow _size", "Ta_maño inicial de flecha"),
                ("BeginArrow", "BeginArrowSize"),
            ),
            (false, l("End Arrow typ_e", "T_ipo final de flecha"), l("E_nd Arrow size", "Tamañ_o final de flecha"), ("EndArrow", "EndArrowSize")),
        ] {
            let list: Vec<String> = ARROWS.iter().map(|a| l(a.1, a.2).to_string()).collect();
            let at = ARROWS.iter().position(|a| i64::from(a.0) == now.int(app, cells.0));
            let icon = if begin { "arrowBegin" } else { "arrowEnd" };
            if let Some(a) = drawn_menu(ui, app, kind, icon, &list, at, |p, r, c, i| arrow_sample(p, r, c, ARROWS.get(i).map_or(0, |a| a.0), begin))
                .and_then(|i| ARROWS.get(i))
            {
                let _ = app.run("connector.arrows", if begin { json!({"begin": a.0}) } else { json!({"end": a.0}) });
            }
            let at = if now.has(app, cells.1) { usize::try_from(now.int(app, cells.1)).ok() } else { Some(2) };
            if let Some(i) = row(ui, app, size, 21.0, 28.0, |ui, _, name| choose(ui, 104.0, name, &ARROW_SIZES, at)) {
                let _ = app.run("format.line", if begin { json!({"begin_size": i}) } else { json!({"end_size": i}) });
            }
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Effects

/// Degrees clockwise from the right, and points, as cells of a shadow.
fn cast(angle: f64, points: f64) -> (f64, f64) {
    let (s, c) = angle.to_radians().sin_cos();
    let round = |v: f64| (v * 1e6).round() / 1e6;
    (round(points / 72.0 * c), round(-points / 72.0 * s))
}

fn shadow(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    const CMD: &str = "format.shadow";
    let on = now.num(app, "ShdwPattern") > 0.0;
    let face = vec![(CMD, json!({"dx": 0.08, "dy": -0.08, "blur": 5, "transparency": 0.5}))];
    gallery(ui, app, l("P_resets", "P_reestablecidos"), DROP, &face, 0);
    let color = now.color(app, "ShdwForegnd", "#000000");
    if let Some(c) = color_row(ui, app, "_Color", "paneFill", on.then_some(color.as_str())) {
        let _ = app.run(CMD, json!({"color": c}));
    }
    let (dx, dy) = (now.num(app, "ShdwOffsetX"), now.num(app, "ShdwOffsetY"));
    let dist = dx.hypot(dy) * 72.0;
    let angle = if dist > 0.01 { (-dy).atan2(dx).to_degrees().rem_euclid(360.0) } else { 0.0 };
    let some = |v: f64| on.then_some(v);
    let size = Some(now.num(app, "ShapeShdwScaleFactor")).filter(|v| *v > 0.0).unwrap_or(1.0);
    number(
        ui,
        app,
        l("_Transparency", "T_ransparencia"),
        some(now.num(app, "ShdwForegndTrans") * 100.0),
        PERCENT,
        true,
        CMD,
        |v| json!({"transparency": v / 100.0}),
    );
    let u = Unit { min: 5.0, max: 200.0, ..PERCENT };
    number(ui, app, l("_Size", "Tamañ_o"), some(size * 100.0), u, true, CMD, |v| json!({"size": v / 100.0}));
    number(ui, app, l("_Blur", "De_senfoque"), some(now.num(app, "ShapeShdwBlur") * 72.0), points(100.0), true, CMD, |v| json!({"blur": v}));
    number(ui, app, l("_Angle", "Á_ngulo"), some(angle), DEGREES, true, CMD, |v| {
        let (dx, dy) = cast(v, if dist > 0.01 { dist } else { 4.0 });
        json!({"dx": dx, "dy": dy})
    });
    number(ui, app, l("_Distance", "_Distancia"), some(dist), points(140.0), true, CMD, |v| {
        let (dx, dy) = cast(if dist > 0.01 { angle } else { 45.0 }, v);
        json!({"dx": dx, "dy": dy})
    });
}

fn reflection(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    const CMD: &str = "format.reflection";
    let on = now.num(app, "ReflectionSize") > 0.0;
    let face = vec![
        ("shape.resize", json!({"height": 0.45})),
        ("shape.move", json!({"dx": 0, "dy": 0.2})),
        (CMD, json!({"size": 0.6, "transparency": 0.45, "blur": 0.5})),
    ];
    gallery(ui, app, l("P_resets", "P_reestablecidos"), DROP, &face, 1);
    let some = |v: f64| on.then_some(v);
    number(
        ui,
        app,
        l("_Transparency", "T_ransparencia"),
        some(now.num(app, "ReflectionTrans") * 100.0),
        PERCENT,
        true,
        CMD,
        |v| json!({"transparency": v / 100.0}),
    );
    number(ui, app, l("_Size", "Tamañ_o"), some(now.num(app, "ReflectionSize") * 100.0), PERCENT, true, CMD, |v| json!({"size": v / 100.0}));
    number(ui, app, l("_Blur", "De_senfoque"), some(now.num(app, "ReflectionBlur") * 72.0), points(100.0), true, CMD, |v| json!({"blur": v}));
    number(ui, app, l("_Distance", "_Distancia"), some(now.num(app, "ReflectionDist") * 72.0), points(200.0), true, CMD, |v| json!({"distance": v}));
}

fn glow(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    const CMD: &str = "format.glow";
    let new = now.num(app, "GlowSize");
    // Older drawings have it in a cell of their own.
    let (size, cell) = if new > 0.0 { (new * 72.0, "GlowColor") } else { (now.num(app, "User.GlowSize") * 72.0, "User.GlowColor") };
    let on = size > 0.0;
    let face = vec![(CMD, json!({"size": 6, "color": "#7F868F", "transparency": 0.3}))];
    gallery(ui, app, l("P_resets", "P_reestablecidos"), DROP, &face, 2);
    let color = now.color(app, cell, "#4A90D9");
    if let Some(c) = color_row(ui, app, "_Color", "paneFill", on.then_some(color.as_str())) {
        let _ = app.run(CMD, json!({"color": c}));
    }
    let some = |v: f64| on.then_some(v);
    number(ui, app, l("_Size", "Tamañ_o"), some(size), points(100.0), true, CMD, |v| json!({"size": v}));
    number(
        ui,
        app,
        l("_Transparency", "T_ransparencia"),
        some(now.num(app, "GlowColorTrans") * 100.0),
        PERCENT,
        true,
        CMD,
        |v| json!({"transparency": v / 100.0}),
    );
}

fn soft_edges(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    const CMD: &str = "format.softEdges";
    let size = now.num(app, "SoftEdgesSize") * 72.0;
    let on = size > 0.0;
    gallery(ui, app, l("P_resets", "_Preestablecidos"), DROP, &vec![(CMD, json!({"size": 8}))], 3);
    number(ui, app, l("_Size", "Ta_maño"), on.then_some(size), points(100.0), true, CMD, |v| json!({"size": v}));
}

const BEVELS: [(&str, &str); 13] = [
    ("No bevel", "Sin bisel"),
    ("Circle", "Círculo"),
    ("Relaxed inset", "Entrante suave"),
    ("Cross", "Cruz"),
    ("Cool slant", "Inclinado"),
    ("Angle", "Ángulo"),
    ("Soft round", "Redondo suave"),
    ("Convex", "Convexo"),
    ("Slope", "Pendiente"),
    ("Divot", "Hendidura"),
    ("Riblet", "Estría"),
    ("Hard edge", "Borde duro"),
    ("Art deco", "Art déco"),
];
const MATERIALS: [(&str, &str); 12] = [
    ("No material", "Sin material"),
    ("Matte", "Mate"),
    ("Warm matte", "Mate cálido"),
    ("Plastic", "Plástico"),
    ("Metal", "Metal"),
    ("Dark edge", "Borde oscuro"),
    ("Soft edge", "Borde suave"),
    ("Flat", "Plano"),
    ("Wireframe", "Alambre"),
    ("Powder", "Polvo"),
    ("Translucent powder", "Polvo translúcido"),
    ("Clear", "Transparente"),
];
const LIGHTS: [(&str, &str); 16] = [
    ("No lighting", "Sin iluminación"),
    ("Three point", "Tres puntos"),
    ("Balanced", "Equilibrada"),
    ("Soft", "Suave"),
    ("Harsh", "Intensa"),
    ("Flood", "Inundación"),
    ("Contrasting", "Contraste"),
    ("Morning", "Mañana"),
    ("Sunrise", "Amanecer"),
    ("Sunset", "Atardecer"),
    ("Chilly", "Fresca"),
    ("Freezing", "Helada"),
    ("Flat", "Plana"),
    ("Two point", "Dos puntos"),
    ("Glow", "Resplandor"),
    ("Bright room", "Sala luminosa"),
];

// ---------------------------------------------------------------------------------------------
// The galleries of the effects, shared by this pane and the Home tab's Effects menu

/// An effect as the menu shows it.
pub(crate) struct Effect {
    pub name: (&'static str, &'static str),
    /// Its access letter in each language.
    pub key: (char, char),
    /// Samples to a row.
    pub columns: usize,
    pub options: (&'static str, &'static str),
    /// Its section in the pane.
    pub section: &'static str,
}

const fn effect(
    name: (&'static str, &'static str),
    key: (char, char),
    columns: usize,
    options: (&'static str, &'static str),
    section: &'static str,
) -> Effect {
    Effect { name, key, columns, options, section }
}

pub(crate) const EFFECTS: [Effect; 6] = [
    effect(("Shadow", "Sombra"), ('s', 's'), 3, ("Shadow Options…", "Opciones de sombra…"), "Shadow"),
    effect(("Reflection", "Reflexión"), ('r', 'x'), 3, ("Reflection Options…", "Opciones de reflejos…"), "Reflection"),
    effect(("Glow", "Iluminado"), ('g', 'i'), 6, ("Glow Options…", "Opciones de iluminado…"), "Glow effect"),
    effect(("Soft Edges", "Bordes suaves"), ('e', 'd'), 3, ("Soft Edges Options…", "Opciones de bordes suaves…"), "Soft edges"),
    effect(("Bevel", "Bisel"), ('b', 'b'), 4, ("3-D Options…", "Opciones 3D…"), "3-D format"),
    effect(("3-D Rotation", "Giro 3D"), ('d', 'g'), 4, ("3-D Rotation Options…", "Opciones de giro 3D…"), "3-D rotation"),
];

/// A headed block of samples.
pub(crate) struct Shelf {
    title: &'static str,
    looks: Vec<Look>,
}

fn shadow_shelves() -> Vec<Shelf> {
    const CMD: &str = "format.shadow";
    let none = Look { name: l("No shadow", "Sin sombra").into(), draw: vec![], run: (CMD, json!({"on": false})) };
    // Where the shadow falls, as degrees clockwise from the right; none: all around.
    let sides = [
        (Some(45.0), l("Bottom right", "Abajo a la derecha")),
        (Some(90.0), l("Bottom", "Abajo")),
        (Some(135.0), l("Bottom left", "Abajo a la izquierda")),
        (Some(0.0), l("Right", "Derecha")),
        (None, l("Around", "Alrededor")),
        (Some(180.0), l("Left", "Izquierda")),
        (Some(315.0), l("Top right", "Arriba a la derecha")),
        (Some(270.0), l("Top", "Arriba")),
        (Some(225.0), l("Top left", "Arriba a la izquierda")),
    ];
    let side = |kind: &'static str, angle: Option<f64>, name: &str| {
        let (dx, dy) = angle.map_or((0.0, 0.0), |a| cast(a, if kind == "inner" { 3.0 } else { 4.0 }));
        let blur = if angle.is_none() { 7.0 } else { 4.5 };
        let size = if angle.is_none() && kind == "outer" { 1.04 } else { 1.0 };
        let p = |k: f64| {
            json!({"kind": kind, "dx": dx * k, "dy": dy * k, "blur": blur * k, "size": size,
                "transparency": if kind == "inner" { 0.45 } else { 0.55 }, "color": "#000000"})
        };
        let place = if kind == "inner" { l("Inner", "Interior") } else { l("Outer", "Exterior") };
        Look { name: format!("{place}: {}", name.to_lowercase()), draw: vec![(CMD, p(1.7))], run: (CMD, p(1.0)) }
    };
    // An inner shadow is on the side the light comes from.
    let inner = sides.iter().map(|(a, _)| *a).zip([
        l("top left", "arriba a la izquierda"),
        l("top", "arriba"),
        l("top right", "arriba a la derecha"),
        l("left", "izquierda"),
        l("around", "alrededor"),
        l("right", "derecha"),
        l("bottom left", "abajo a la izquierda"),
        l("bottom", "abajo"),
        l("bottom right", "abajo a la derecha"),
    ]);
    let floor = |name: &str, slant: f64, height: f64, dy: f64, size: f64| {
        let p = json!({"kind": "floor", "slant": slant, "height": height, "dx": 0.0, "dy": dy, "size": size,
            "blur": 4.0, "transparency": 0.6, "color": "#000000"});
        let small = ("shape.resize", json!({"width": 0.62, "height": 0.62}));
        Look { name: format!("{}: {name}", l("Perspective", "Perspectiva")), draw: vec![small, (CMD, p.clone())], run: (CMD, p) }
    };
    vec![
        Shelf { title: l("No Shadow", "Sin sombra"), looks: vec![none] },
        Shelf { title: l("Outer", "Exterior"), looks: sides.iter().map(|(a, n)| side("outer", *a, n)).collect() },
        Shelf { title: l("Inner", "Interior"), looks: inner.map(|(a, n)| side("inner", a, n)).collect() },
        Shelf {
            title: l("Perspective", "Perspectiva"),
            looks: vec![
                floor(l("behind, to the left", "detrás, a la izquierda"), -45.0, 0.45, 0.0, 1.0),
                floor(l("behind, to the right", "detrás, a la derecha"), 45.0, 0.45, 0.0, 1.0),
                floor(l("below, floating", "debajo, flotante"), 0.0, 0.12, -0.17, 0.95),
                floor(l("in front, to the left", "delante, a la izquierda"), 45.0, -0.3, 0.0, 1.0),
                floor(l("in front, to the right", "delante, a la derecha"), -45.0, -0.3, 0.0, 1.0),
            ],
        },
    ]
}

fn reflection_shelves() -> Vec<Shelf> {
    const CMD: &str = "format.reflection";
    let mut looks = Vec::new();
    for (far, gap) in [(l("touching", "pegado"), 0.0), (l("near", "cerca"), 4.0), (l("apart", "separado"), 8.0)] {
        for (long, size) in [(l("Short", "Corto"), 0.35), (l("Half", "Medio"), 0.6), (l("Full", "Completo"), 0.95)] {
            let p = json!({"size": size, "distance": gap, "transparency": 0.45, "blur": 0.5});
            // The sample is lifted, to leave room for the reflection.
            looks.push(Look {
                name: format!("{long}, {far}"),
                draw: vec![("shape.resize", json!({"width": 0.5, "height": 0.5})), ("shape.move", json!({"dx": 0, "dy": 0.26})), (CMD, p.clone())],
                run: (CMD, p),
            });
        }
    }
    let none = Look { name: l("No reflection", "Sin reflejo").into(), draw: vec![], run: (CMD, json!({"size": 0})) };
    vec![
        Shelf { title: l("No Reflection", "Sin reflejo"), looks: vec![none] },
        Shelf { title: l("Reflection Variations", "Variaciones de reflejo"), looks },
    ]
}

fn glow_shelves(app: &VisioApp) -> Vec<Shelf> {
    const CMD: &str = "format.glow";
    let mut looks = Vec::new();
    // The accents only: the first colour of the palette is the lines'.
    let colors: Vec<String> = app.session.doc.theme.palette().into_iter().skip(1).take(6).collect();
    for size in [5.0, 8.0, 11.0, 18.0] {
        for (i, c) in colors.iter().enumerate() {
            let p = json!({"size": size, "color": c, "transparency": 0.4});
            let small = ("shape.resize", json!({"width": 0.62, "height": 0.62}));
            let name = format!("{} {}, {}", l("Accent", "Énfasis"), i + 1, shown(size, " pt"));
            looks.push(Look { name, draw: vec![small, (CMD, p.clone())], run: (CMD, p) });
        }
    }
    let none = Look { name: l("No glow", "Sin iluminado").into(), draw: vec![], run: (CMD, json!({"size": 0})) };
    vec![Shelf { title: l("No Glow", "Sin iluminado"), looks: vec![none] }, Shelf { title: l("Glow Variations", "Variaciones de iluminado"), looks }]
}

fn soft_shelves() -> Vec<Shelf> {
    const CMD: &str = "format.softEdges";
    let one = |v: f64| Look::same(shown(v, " pt"), CMD, json!({"size": v}));
    let none = Look { name: l("No soft edges", "Sin bordes suaves").into(), draw: vec![], run: (CMD, json!({"size": 0})) };
    vec![
        Shelf { title: l("No Soft Edges", "Sin bordes suaves"), looks: vec![none] },
        Shelf { title: l("Soft Edge Variations", "Variaciones de borde suave"), looks: [1.0, 2.5, 5.0, 10.0, 25.0, 50.0].map(one).into() },
    ]
}

/// The bevels of a side, `top` or `bottom`.
fn bevel_shelves(side: &str) -> Vec<Shelf> {
    const CMD: &str = "format.bevel";
    let (w, h) = (format!("{side}_width"), format!("{side}_height"));
    let mut looks: Vec<Look> = BEVELS
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let size = if i == 0 { 0 } else { 9 };
            let draw = vec![(CMD, json!({"top": i, "top_width": size, "top_height": size}))];
            let p = if i == 0 { json!({side: 0, w.as_str(): 0, h.as_str(): 0}) } else { json!({ side: i }) };
            Look { name: l(n.0, n.1).into(), draw, run: (CMD, p) }
        })
        .collect();
    let rest = looks.split_off(1);
    vec![Shelf { title: l("No Bevel", "Sin bisel"), looks }, Shelf { title: l("Bevel", "Bisel"), looks: rest }]
}

fn rotation_shelves() -> Vec<Shelf> {
    const CMD: &str = "format.rotate3d";
    // With sides, or the turn would not be understood.
    let thick =
        || [("shape.resize", json!({"width": 0.7, "height": 0.7})), ("format.bevel", json!({"depth": 10, "depth_color": "#74787E"}))].to_vec();
    let look = |name: &str, x: i32, y: i32, z: i32, eye: i32| {
        let p = json!({"x": x, "y": y, "z": z, "perspective": eye});
        let mut draw = thick();
        draw.push((CMD, p.clone()));
        Look { name: name.to_string(), draw, run: (CMD, p) }
    };
    let corner = |name: &str, to: &str| {
        let p = json!({ "oblique": to });
        let mut draw = thick();
        draw.push((CMD, p.clone()));
        Look { name: format!("{}: {name}", l("Oblique", "Oblicuo")), draw, run: (CMD, p) }
    };
    let none = Look { name: l("No rotation", "Sin giro").into(), draw: vec![], run: (CMD, json!({"reset": true})) };
    vec![
        Shelf { title: l("No Rotation", "Sin giro"), looks: vec![none] },
        Shelf {
            title: l("Parallel", "Paralelo"),
            looks: vec![
                look(l("Isometric, left", "Isométrico, izquierda"), 45, 35, 0, 0),
                look(l("Isometric, right", "Isométrico, derecha"), 315, 35, 0, 0),
                look(l("Isometric, floor", "Isométrico, suelo"), 0, 305, 45, 0),
                look(l("Isometric, ceiling", "Isométrico, techo"), 0, 55, 45, 0),
                look(l("To the left", "Hacia la izquierda"), 40, 0, 0, 0),
                look(l("To the right", "Hacia la derecha"), 320, 0, 0, 0),
                look(l("Lying back", "Hacia atrás"), 0, 310, 0, 0),
                look(l("Leaning forward", "Hacia delante"), 0, 50, 0, 0),
                look(l("Slightly left", "Un poco a la izquierda"), 22, 14, 0, 0),
                look(l("Slightly right", "Un poco a la derecha"), 338, 14, 0, 0),
            ],
        },
        Shelf {
            title: l("Perspective", "Perspectiva"),
            looks: vec![
                look(l("Perspective, left", "Perspectiva, izquierda"), 40, 0, 0, 60),
                look(l("Perspective, right", "Perspectiva, derecha"), 320, 0, 0, 60),
                look(l("Perspective, floor", "Perspectiva, suelo"), 0, 305, 0, 60),
                look(l("Perspective, ceiling", "Perspectiva, techo"), 0, 55, 0, 60),
                look(l("Perspective, wall", "Perspectiva, muro"), 325, 20, 0, 80),
                look(l("Perspective, opposite wall", "Perspectiva, muro opuesto"), 35, 20, 0, 80),
                look(l("From below, left", "Desde abajo, izquierda"), 30, 340, 0, 100),
                look(l("From below, right", "Desde abajo, derecha"), 330, 340, 0, 100),
                look(l("Gentle floor", "Suelo suave"), 0, 325, 0, 45),
                look(l("Deep floor", "Suelo profundo"), 0, 290, 0, 90),
                look(l("Tilted", "Inclinada"), 325, 15, 10, 70),
            ],
        },
        Shelf {
            title: l("Oblique", "Oblicuo"),
            looks: vec![
                corner(l("depth to the top left", "fondo arriba a la izquierda"), "topLeft"),
                corner(l("depth to the top right", "fondo arriba a la derecha"), "topRight"),
                corner(l("depth to the bottom left", "fondo abajo a la izquierda"), "bottomLeft"),
                corner(l("depth to the bottom right", "fondo abajo a la derecha"), "bottomRight"),
            ],
        },
    ]
}

/// The gallery of an effect, by its place in [`EFFECTS`].
pub(crate) fn shelves(app: &VisioApp, effect: usize) -> Vec<Shelf> {
    match effect {
        0 => shadow_shelves(),
        1 => reflection_shelves(),
        2 => glow_shelves(app),
        3 => soft_shelves(),
        4 => bevel_shelves("top"),
        _ => rotation_shelves(),
    }
}

/// Which look of a gallery the selected shape has, counting along the shelves.
pub(crate) fn current(app: &VisioApp, effect: usize, list: &[Shelf]) -> Option<usize> {
    let now = Now { id: Some(app.selected()?), one_d: false };
    let near = |a: f64, b: Option<f64>| b.is_some_and(|b| (a - b).abs() < 1e-3);
    let num = |c: &str| now.num(app, c);
    let deg = |c: &str| (num(c).to_degrees().rem_euclid(360.0) * 100.0).round() / 100.0 % 360.0;
    let corner = match now.int(app, "RotationType") {
        3 => "topLeft",
        4 => "topRight",
        5 => "bottomLeft",
        6 => "bottomRight",
        _ => "",
    };
    let off = match effect {
        0 => num("ShdwPattern") <= 0.0,
        1 => num("ReflectionSize") <= 0.0,
        2 => num("GlowSize") <= 0.0 && num("User.GlowSize") <= 0.0,
        3 => num("SoftEdgesSize") <= 0.0,
        4 => now.int(app, "BevelTopType") == 0,
        _ => corner.is_empty() && ["RotationXAngle", "RotationYAngle", "RotationZAngle"].iter().all(|c| deg(c) == 0.0),
    };
    if off {
        return Some(0);
    }
    list.iter()
        .flat_map(|s| &s.looks)
        .skip(1)
        .position(|x| {
            let p = &x.run.1;
            let g = |k: &str| p.get(k).and_then(Value::as_f64);
            let word = |k: &str| p.get(k).and_then(Value::as_str);
            match effect {
                0 => {
                    let kind = match now.int(app, "ShapeShdwType") {
                        2 => "floor",
                        3 => "inner",
                        _ => "outer",
                    };
                    let size = Some(num("ShapeShdwScaleFactor")).filter(|v| *v > 0.0).unwrap_or(1.0);
                    word("kind") == Some(kind)
                        && near(num("ShdwOffsetX"), g("dx"))
                        && near(num("ShdwOffsetY"), g("dy"))
                        && near(size, g("size"))
                        && (kind != "floor"
                            || (near(num("ShapeShdwObliqueAngle").to_degrees(), g("slant")) && near(num("User.vcShdwHeight"), g("height"))))
                }
                1 => near(num("ReflectionSize"), g("size")) && near(num("ReflectionDist") * 72.0, g("distance")),
                2 => near(num("GlowSize") * 72.0, g("size")) && word("color") == Some(now.text(app, "GlowColor").as_str()),
                3 => near(num("SoftEdgesSize") * 72.0, g("size")),
                4 => near(num("BevelTopType"), g("top")),
                _ if !corner.is_empty() => word("oblique") == Some(corner),
                _ => {
                    near(deg("RotationXAngle"), g("x"))
                        && near(deg("RotationYAngle"), g("y"))
                        && near(deg("RotationZAngle"), g("z"))
                        && near(num("Perspective").to_degrees(), g("perspective"))
                }
            }
        })
        .map(|i| i + 1)
}

const TILE: egui::Vec2 = vec2(64.0, 52.0);

pub(crate) fn shelf_width(columns: usize) -> f32 {
    (TILE.x + 2.0) * columns as f32 + 16.0
}

/// Blocks of samples under their headings; the chosen one is run.
pub(crate) fn shelf_menu(ui: &mut Ui, app: &mut VisioApp, list: &[Shelf], columns: usize, now: Option<usize>) {
    let t = Tokens::get(ui.ctx());
    let mut chosen = None;
    ui.set_width(shelf_width(columns));
    ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
    let room = (ui.ctx().content_rect().height() - 180.0).clamp(140.0, 640.0);
    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
        let mut n = 0;
        for shelf in list {
            crate::menus::heading(ui, shelf.title);
            for line in shelf.looks.chunks(columns.max(1)) {
                ui.horizontal(|ui| {
                    for x in line {
                        let on = now == Some(n);
                        let (r, resp) = ui.allocate_exact_size(TILE, Sense::click());
                        crate::widgets::bg(ui, r, &resp, on, &t);
                        // One out of sight is drawn when it is scrolled to.
                        if ui.is_rect_visible(r) {
                            let tex = sample(app, ui.ctx(), &x.draw);
                            paint_effect(ui, r.shrink(3.0), tex.as_ref());
                        }
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &x.name));
                        #[cfg(test)]
                        crate::widgets::ROWS.with(|v| v.borrow_mut().push((x.name.clone(), r)));
                        if resp.on_hover_text(&x.name).clicked() {
                            chosen = Some(n);
                        }
                        n += 1;
                    }
                });
            }
        }
    });
    if let Some(x) = chosen.and_then(|i| list.iter().flat_map(|s| &s.looks).nth(i)) {
        let _ = app.run(x.run.0, x.run.1.clone());
        ui.close();
    }
}

/// The picture of an effect beside its name in the menu.
pub(crate) fn effect_sample(app: &mut VisioApp, ctx: &egui::Context, effect: usize) -> Option<TextureHandle> {
    let mut steps = vec![("format.fill", json!({"color": "#FFFFFF"})), ("format.line", json!({"color": "#7F868F", "weight": 1.5}))];
    let last = match effect {
        0 => ("format.shadow", json!({"dx": 0.06, "dy": -0.06, "blur": 3, "transparency": 0.35})),
        1 => {
            steps.push(("shape.resize", json!({"height": 0.62})));
            steps.push(("shape.move", json!({"dx": 0, "dy": 0.16})));
            ("format.reflection", json!({"size": 0.5, "distance": 1, "transparency": 0.3, "blur": 0.5}))
        }
        2 => ("format.glow", json!({"size": 6, "color": "#4A90D9", "transparency": 0.3})),
        3 => {
            steps.push(("format.fill", json!({"color": "#C9CBCE"})));
            ("format.softEdges", json!({"size": 6}))
        }
        4 => ("format.bevel", json!({"top": 1, "top_width": 9, "top_height": 9})),
        _ => {
            steps.push(("shape.resize", json!({"width": 0.8, "height": 0.8})));
            steps.push(("format.bevel", json!({"depth": 12, "depth_color": "#7F868F"})));
            ("format.rotate3d", json!({"x": 325, "y": 15, "z": 0, "perspective": 60}))
        }
    };
    steps.push(last);
    sample(app, ctx, &steps)
}

/// Opens a section of the pane and brings it into view.
pub(crate) fn open_section(app: &mut VisioApp, name: &str) {
    if let Some(s) = SECTIONS.iter().flat_map(|t| t.iter()).find(|s| **s == name) {
        app.panes.format.closed.remove(s);
        app.panes.format.go_to = Some(s);
    }
}

/// The small block where materials and lights are shown.
fn block(p: Value) -> Steps {
    let base = json!({"top": 1, "top_width": 7, "top_height": 7, "depth": 14});
    vec![
        ("shape.resize", json!({"height": 0.7})),
        ("format.rotate3d", json!({"x": 28, "y": 48, "z": 18})),
        ("format.bevel", base),
        ("format.bevel", p),
    ]
}

/// A label over a menu at the left and, at its right, the numbers that go with it.
#[allow(clippy::too_many_arguments)]
fn pair(
    ui: &mut Ui,
    app: &mut VisioApp,
    label: &str,
    height: f32,
    menu: impl FnOnce(&mut Ui, &mut VisioApp, &str) -> Id,
    numbers: impl FnOnce(&mut Ui, &mut VisioApp),
) {
    let (j, key) = job(label, 12.5, ink(ui));
    let name = j.text.clone();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0 + height), Sense::hover());
    ui.painter().galley(r.min + vec2(21.0, 1.0), ui.painter().layout_job(j), ink(ui));
    let left = Rect::from_min_max(r.min + vec2(31.0, 19.0), pos2(r.min.x + 31.0 + BIG_DROP.x, r.max.y));
    let mut a = ui.new_child(egui::UiBuilder::new().max_rect(left).layout(egui::Layout::top_down(egui::Align::Min)));
    let id = menu(&mut a, app, &name);
    if let Some(k) = key {
        app.panes.format.access.push((k, id));
    }
    let right = Rect::from_min_max(pos2(left.max.x + 14.0, r.min.y + 16.0), r.max);
    let mut b = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)).id_salt(name));
    b.spacing_mut().item_spacing.y = 0.0;
    numbers(&mut b, app);
}

fn reset(ui: &mut Ui, app: &mut VisioApp, cmd: &str) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(21.0);
        let r = ui.add_enabled(
            ui.is_enabled(),
            egui::Button::new(l("Reset", "Restablecer")).fill(t.ribbon).stroke(Stroke::new(1.0, t.edge)).min_size(vec2(76.0, 24.0)),
        );
        if r.clicked() {
            let _ = app.run(cmd, json!({"reset": true}));
        }
    });
}

fn format_3d(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    const CMD: &str = "format.bevel";
    let some = |v: f64| now.id.is_some().then_some(v);
    for (label, side, wide, high) in [
        (l("_Top bevel", "Bisel _superior"), "top", l("_Width", "A_ncho"), l("_Height", "Alt_o")),
        (l("_Bottom bevel", "Bisel _inferior"), "bottom", l("Wi_dth", "Anc_ho"), l("Hei_ght", "_Alto")),
    ] {
        let part = if side == "top" { "Top" } else { "Bottom" };
        let kind = usize::try_from(now.int(app, &format!("Bevel{part}Type"))).ok();
        let face = vec![(CMD, json!({"top": kind.unwrap_or(0), "top_width": 9, "top_height": 9}))];
        let about = if side == "bottom" {
            l("The back's: seen when the shape is turned round.", "El de la cara posterior: se ve al girar la forma.")
        } else {
            ""
        };
        pair(
            ui,
            app,
            label,
            BIG_DROP.y + 6.0,
            |ui, app, name| {
                let tex = sample(app, ui.ctx(), &face);
                drop(ui, BIG_DROP, name, about, |p, r, _| paint_sample(p, r, tex.as_ref()), |ui| shelf_menu(ui, app, &bevel_shelves(side), 4, kind))
            },
            |ui, app| {
                for (name, what) in [(wide, "Width"), (high, "Height")] {
                    let v = some(now.num(app, &format!("Bevel{part}{what}")) * 72.0);
                    number(ui, app, name, v, points(144.0), false, CMD, |v| json!({ format!("{side}_{}", what.to_lowercase()): v }));
                }
            },
        );
    }
    for (label, cell, key, size, about) in [
        (
            l("_Depth", "Pro_fundidad"),
            "BevelDepth",
            "depth",
            l("S_ize", "Ta_maño"),
            l("The sides, seen when the shape is turned in 3-D.", "Los costados: se ven al girar la forma en 3D."),
        ),
        (
            l("_Contour", "_Contorno"),
            "BevelContour",
            "contour",
            l("Si_ze", "Tama_ño"),
            l("A line around the shape, outside its edge.", "Una línea alrededor de la forma, por fuera de su borde."),
        ),
    ] {
        let has = now.has(app, &format!("{cell}Color"));
        let color = now.color(app, &format!("{cell}Color"), "#000000");
        let auto = (key == "depth").then(|| l("The shape's", "El de la forma"));
        let mut chosen = None;
        pair(
            ui,
            app,
            label,
            DROP.y + 3.0,
            |ui, app, name| {
                let (id, c) = color_drop(ui, app, name, about, "paneFill", (has || key == "contour").then_some(color.as_str()), auto);
                chosen = c;
                id
            },
            |ui, app| {
                let v = some(now.num(app, &format!("{cell}Size")) * 72.0);
                number(ui, app, size, v, points(if key == "depth" { 1000.0 } else { 100.0 }), false, CMD, |v| json!({ key: v }));
            },
        );
        if let Some(c) = chosen {
            let _ = app.run(CMD, json!({ format!("{key}_color"): c }));
        }
    }
    for (label, cell, key, all) in [
        (l("_Material", "_Material"), "BevelMaterialType", "material", &MATERIALS[..]),
        (l("_Lighting", "I_luminación"), "BevelLightingType", "lighting", &LIGHTS[..]),
    ] {
        let kind = usize::try_from(now.int(app, cell)).ok();
        let list: Vec<Look> = all
            .iter()
            .enumerate()
            .map(|(i, n)| Look { name: l(n.0, n.1).into(), draw: block(json!({ key: i })), run: (CMD, json!({ key: i })) })
            .collect();
        let face = kind.and_then(|i| list.get(i)).map(|x| x.draw.clone()).unwrap_or_default();
        pair(
            ui,
            app,
            label,
            BIG_DROP.y + 6.0,
            |ui, app, name| {
                let tex = sample(app, ui.ctx(), &face);
                drop(ui, BIG_DROP, name, "", |p, r, _| paint_sample(p, r, tex.as_ref()), |ui| looks(ui, app, &list, kind))
            },
            |ui, app| {
                if key == "lighting" {
                    let v = some(now.num(app, "BevelLightingAngle").to_degrees().rem_euclid(360.0));
                    number(ui, app, l("_Angle", "Án_gulo"), v, DEGREES, false, CMD, |v| json!({"lighting_angle": v}));
                }
            },
        );
    }
    reset(ui, app, CMD);
}

fn rotation_3d(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    const CMD: &str = "format.rotate3d";
    let deg = |app: &VisioApp, c: &str| (now.num(app, c).to_degrees().rem_euclid(360.0) * 100.0).round() / 100.0 % 360.0;
    let turn = [deg(app, "RotationXAngle"), deg(app, "RotationYAngle"), deg(app, "RotationZAngle")];
    let eye = (now.num(app, "Perspective").to_degrees() * 100.0).round() / 100.0;
    let face = vec![(CMD, json!({"x": turn[0], "y": turn[1], "z": turn[2], "perspective": eye}))];
    gallery(ui, app, l("_Presets", "_Preestablecidos"), BIG_DROP, &face, 5);
    let rows: [(&str, &str, f64, f64, [&'static str; 2], [&str; 2]); 4] = [
        (
            l("_X Rotation", "Giro _X"),
            "x",
            turn[0],
            5.0,
            ["turnRight", "turnLeft"],
            [l("Turn right", "Girar a la derecha"), l("Turn left", "Girar a la izquierda")],
        ),
        (
            l("_Y Rotation", "Giro _Y"),
            "y",
            turn[1],
            5.0,
            ["turnDown", "turnUp"],
            [l("Tilt forward", "Inclinar hacia delante"), l("Tilt back", "Inclinar hacia atrás")],
        ),
        (
            l("_Z Rotation", "Giro _Z"),
            "z",
            turn[2],
            5.0,
            ["spinLeft", "spinRight"],
            [l("Counter-clockwise", "Antihorario"), l("Clockwise", "Horario")],
        ),
        (
            l("P_erspective", "P_erspectiva"),
            "perspective",
            eye,
            5.0,
            ["narrower", "wider"],
            [l("Narrow the view", "Reducir la perspectiva"), l("Widen the view", "Aumentar la perspectiva")],
        ),
    ];
    for (label, key, v, step, arrows, tips) in rows {
        let is_eye = key == "perspective";
        let u = if is_eye { Unit { max: 120.0, ..DEGREES } } else { DEGREES };
        let id = ui.scope_id().with((label, now.id.map(|s| s.0)));
        let change = row(ui, app, label, 21.0, 31.0, |ui, app, name| {
            let mut out = None;
            // From right to left: the second arrow, the first and the number.
            for (i, way) in [(1usize, if is_eye { 1.0 } else { -1.0 }), (0, if is_eye { -1.0 } else { 1.0 })] {
                let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                frame(ui, r, &resp);
                let t = Tokens::get(ui.ctx());
                let on = ui.is_enabled();
                let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
                icons::paint(ui.painter(), r.shrink(4.0), arrows.get(i).copied().unwrap_or("turnRight"), c, a);
                let tip = tips.get(i).copied().unwrap_or("");
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, tip));
                #[cfg(test)]
                crate::widgets::BUTTONS.with(|b| b.borrow_mut().push((format!("format:{tip}"), r)));
                if resp.on_hover_text(tip).clicked() {
                    let n = v + way * step;
                    out = Some(Change::New(if is_eye { n.clamp(0.0, 120.0) } else { n.rem_euclid(360.0) }));
                }
            }
            let typed = spin(ui, app, id, name, now.id.is_some().then_some(v), u);
            (Some(id.with("text")), out.or(typed))
        });
        if let Some(c) = change {
            apply(app, c, CMD, |v| json!({ key: v }));
        }
    }
    let mut flat = now.num(app, "KeepTextFlat") > 0.0;
    ui.horizontal(|ui| {
        ui.add_space(21.0);
        let (j, key) = job(l("_Keep text flat", "_Mantener texto sin relieve"), 12.5, ink(ui));
        let r = ui.checkbox(&mut flat, j);
        if let Some(k) = key {
            app.panes.format.access.push((k, r.id));
        }
        if r.changed() {
            let _ = app.run(CMD, json!({"keep_text_flat": flat}));
        }
    });
    let v = now.id.is_some().then_some(now.num(app, "DistanceFromGround") * 72.0);
    let u = Unit { min: -1000.0, ..points(1000.0) };
    number(ui, app, l("_Distance from ground", "_Distancia desde la superficie"), v, u, false, CMD, |v| json!({"distance": v}));
    reset(ui, app, CMD);
}

// ---------------------------------------------------------------------------------------------
// Size and alternative text

fn alt_text(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    for (label, cell, key, rows) in
        [(l("T_itle", "Tít_ulo"), "User.AltTitle", "title", 1), (l("_Description", "_Descripción"), "User.AltText", "text", 6)]
    {
        let c = ink(ui);
        let (j, letter) = job(label, 12.5, c);
        let name = j.text.clone();
        ui.horizontal(|ui| {
            ui.add_space(21.0);
            ui.label(j);
            if key == "title" {
                let about = l(
                    "Someone using a screen reader hears the title first and decides whether to hear the description. Say what the shape means, not how it looks.",
                    "Quien usa un lector de pantalla oye primero el título y decide si quiere oír la descripción. Diga qué significa la forma, no cómo se ve.",
                );
                icon_button(ui, "info", l("About the title", "Sobre el título"), about, 20.0, false);
            }
        });
        let id = ui.scope_id().with((cell, now.id.map(|s| s.0)));
        let kept = app.panes.format.typing.as_ref().filter(|t| t.0 == id).map(|t| t.1.clone());
        let mut text = kept.unwrap_or_else(|| if now.has(app, cell) { now.text(app, cell) } else { String::new() });
        let resp = ui
            .horizontal(|ui| {
                ui.add_space(21.0);
                let edit = if rows == 1 { egui::TextEdit::singleline(&mut text) } else { egui::TextEdit::multiline(&mut text).desired_rows(rows) };
                ui.add_enabled(now.id.is_some(), edit.id(id).desired_width(ui.available_width() - 8.0).char_limit(2000).font(regular(12.5)))
            })
            .inner;
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &name));
        if let Some(k) = letter {
            app.panes.format.access.push((k, id));
        }
        if resp.gained_focus() {
            app.panes.format.since = app.session.undo_depth();
        }
        if resp.changed() {
            app.panes.format.typing = Some((id, text.clone()));
            if app.run("shape.altText", json!({"id": now.id.map(|i| i.0), key: text})).is_ok() {
                let since = app.panes.format.since;
                app.session.merge_undo_since(since, "Alt Text");
            }
        }
        if resp.lost_focus() && app.panes.format.typing.as_ref().is_some_and(|t| t.0 == id) {
            app.panes.format.typing = None;
        }
        ui.add_space(3.0);
    }
}

/// Exact measures (they were in the pane before it had tabs).
fn size_and_text(ui: &mut Ui, app: &mut VisioApp, now: &Now) {
    let some = |v: f64| now.id.is_some().then_some(v);
    let mm = Unit { suffix: " mm", min: 0.1, max: 25_400.0, step: 1.0 };
    ui.add_enabled_ui(!now.one_d, |ui| {
        number(ui, app, l("_Width", "_Ancho"), some(now.num(app, "Width") * 25.4), mm, false, "shape.resize", |v| json!({"width": v / 25.4}));
        number(ui, app, l("_Height", "A_lto"), some(now.num(app, "Height") * 25.4), mm, false, "shape.resize", |v| json!({"height": v / 25.4}));
        let turn = Unit { min: -360.0, max: 360.0, ..DEGREES };
        number(ui, app, l("_Rotation", "_Giro"), some(now.num(app, "Angle").to_degrees()), turn, false, "shape.rotate", |v| json!({"degrees": v}));
    });
    let pt = Unit { min: 1.0, ..points(400.0) };
    number(ui, app, l("_Text size", "Ta_maño del texto"), some(now.num(app, "Char.Size") * 72.0), pt, false, "format.font", |v| json!({"size": v}));
    let id = now.id.map(|i| i.0);
    let u = Unit { suffix: " mm", min: 0.0, max: 254.0, step: 1.0 };
    number(
        ui,
        app,
        l("_Indent", "_Sangría"),
        some(now.num(app, "Para.IndLeft") * 25.4),
        u,
        false,
        "shape.setCell",
        |v| json!({"id": id, "name": "Para.IndLeft", "value": v / 25.4}),
    );
}

// ---------------------------------------------------------------------------------------------
// The pane

const SECTIONS: [&[&str]; 3] =
    [&["Fill", "Lines"], &["Shadow", "Reflection", "Glow effect", "Soft edges", "3-D format", "3-D rotation"], &["Alt Text", "Size and text"]];

/// Every effect away, as one step to undo.
fn plain(app: &mut VisioApp) {
    let since = app.session.undo_depth();
    for (cmd, p) in [
        ("format.shadow", json!({"on": false})),
        ("format.glow", json!({"size": 0})),
        ("format.reflection", json!({"size": 0})),
        ("format.softEdges", json!({"size": 0})),
        ("format.bevel", json!({"reset": true})),
        ("format.rotate3d", json!({"reset": true})),
    ] {
        let _ = app.run(cmd, p);
    }
    if app.session.undo_depth() > since {
        app.session.merge_undo_since(since, "Remove effects");
    }
}

fn header(ui: &mut Ui, app: &mut VisioApp) {
    let t = Tokens::get(ui.ctx());
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if icon_button(ui, "close", tl("Close"), "", 24.0, false).clicked() {
            app.ui.pane = None;
        }
        ui.add_space(8.0);
        let more = icon_button(ui, "chevronDown", l("Pane options", "Opciones del panel"), "", 24.0, false);
        let tab = app.panes.format.tab.min(2);
        dropdown(ui, &more, 200.0, |ui| {
            if menu_row(ui, "", l("Expand all", "Expandir todo"), "", true) {
                app.panes.format.closed.clear();
            }
            if menu_row(ui, "", l("Collapse all", "Contraer todo"), "", true) {
                app.panes.format.closed.extend(SECTIONS.get(tab).copied().unwrap_or_default());
            }
            ui.separator();
            let some = app.selected().is_some();
            if menu_row(ui, "shapeEffects", l("Remove all effects", "Quitar todos los efectos"), "", some) {
                plain(app);
            }
        });
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(tl("Format Shape")).font(title(ui.ctx(), 15.0)).color(t.text)).truncate());
        });
    });
}

fn tabs(ui: &mut Ui, app: &mut VisioApp) {
    let t = Tokens::get(ui.ctx());
    let names = [
        ("paneFill", l("Fill & Line", "Relleno y línea")),
        ("paneEffects", l("Effects", "Efectos")),
        ("paneSize", l("Size & Alt Text", "Tamaño y texto alternativo")),
    ];
    let mut mark = 0.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, (icon, name)) in names.into_iter().enumerate() {
            let on = app.panes.format.tab == i;
            let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
            crate::widgets::bg(ui, r, &resp, on, &t);
            icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(22.0, 22.0)), icon, t.icon, if on { t.blue } else { t.icon });
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
            if on {
                mark = r.center().x;
            }
            if resp.on_hover_text(name).clicked() {
                app.panes.format.tab = i;
            }
        }
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    // The line rises to a point under the open tab.
    let y = r.max.y - 3.0;
    let line = vec![pos2(r.min.x, y), pos2(mark - 6.0, y), pos2(mark, y - 6.0), pos2(mark + 6.0, y), pos2(r.max.x, y)];
    ui.painter().add(egui::Shape::line(line, Stroke::new(1.0, t.border)));
}

/// Alt and a letter go to the next control with it, once the keyboard is in the pane.
fn access(ui: &Ui, app: &VisioApp) {
    let list = &app.panes.format.access;
    let Some(here) = ui.memory(|m| m.focused()).and_then(|f| list.iter().position(|x| x.1 == f)) else { return };
    let pressed = ui.input_mut(|i| {
        let key = i.events.iter().find_map(|e| match e {
            egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.alt && !modifiers.ctrl => Some(*key),
            _ => None,
        })?;
        let letter = key.name().chars().next().filter(|_| key.name().len() == 1)?.to_ascii_lowercase();
        let found = list.iter().cycle().skip(here + 1).take(list.len()).find(|x| x.0 == letter)?;
        i.consume_key(Modifiers::ALT, key);
        Some(found.1)
    });
    if let Some(id) = pressed {
        ui.memory_mut(|m| m.request_focus(id));
    }
}

pub fn pane(app: &mut VisioApp, ui: &mut Ui) {
    header(ui, app);
    tabs(ui, app);
    let id = app.selected();
    let kind = id.and_then(|i| app.session.shape(i)).map(|s| s.kind);
    let now = Now { id, one_d: kind == Some(ShapeKind::Connector) };
    app.panes.format.access.clear();
    let tab = app.panes.format.tab;
    let all = ui.available_rect_before_wrap();
    let mut area = egui::ScrollArea::vertical().id_salt(("format", tab)).auto_shrink([false, false]);
    if let Some(y) = app.panes.format.scroll.take() {
        area = area.vertical_scroll_offset(y);
    }
    let out = area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // Room for the scroll bar.
        ui.set_max_width(ui.available_width() - 14.0);
        if now.id.is_none() {
            let t = Tokens::get(ui.ctx());
            ui.label(
                egui::RichText::new(l("Select a shape to change its format.", "Seleccione una forma para cambiar su formato.")).color(t.text_dim),
            );
            ui.add_space(4.0);
        }
        match tab {
            0 => {
                section(ui, app, "Fill", |ui, app| fill(ui, app, &now));
                section(ui, app, "Lines", |ui, app| lines(ui, app, &now));
            }
            1 => {
                section(ui, app, "Shadow", |ui, app| shadow(ui, app, &now));
                section(ui, app, "Reflection", |ui, app| reflection(ui, app, &now));
                section(ui, app, "Glow effect", |ui, app| glow(ui, app, &now));
                section(ui, app, "Soft edges", |ui, app| soft_edges(ui, app, &now));
                section(ui, app, "3-D format", |ui, app| format_3d(ui, app, &now));
                section(ui, app, "3-D rotation", |ui, app| rotation_3d(ui, app, &now));
            }
            _ => {
                section(ui, app, "Alt Text", |ui, app| alt_text(ui, app, &now));
                section(ui, app, "Size and text", |ui, app| size_and_text(ui, app, &now));
            }
        }
    });
    let (seen, long) = (out.inner_rect.height(), out.content_size.y);
    if long > seen + 1.0 {
        let r = Rect::from_min_max(pos2(all.max.x - 11.0, all.min.y), pos2(all.max.x + 3.0, all.max.y));
        let d = crate::canvas::bar(ui, r, true, (0.0, f64::from(long), f64::from(out.state.clamped_offset().y), f64::from(seen)));
        if d != 0.0 {
            app.panes.format.scroll = Some((out.state.clamped_offset().y + d as f32).clamp(0.0, long - seen));
            ui.ctx().request_repaint();
        }
    }
    access(ui, app);
}
