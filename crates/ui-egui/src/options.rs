//! File › Options: a window with a page for each kind of choice. It works on a copy of the
//! preferences ([`Draft`]) that takes effect only with Accept. The three pages with lists of
//! commands are in [`crate::options_lists`].

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use serde_json::{Value, json};

use crate::i18n::l;
use crate::options_lists::{Place, Sub};
use crate::prefs::{MAX_RECENT, Prefs};
use crate::settings::{LANGUAGES, language_name};
use crate::theme::{Tokens, regular, semibold};
use crate::{Dialog, VisioApp, asks, icons};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Proofing,
    Save,
    Language,
    Accessibility,
    Advanced,
    Ribbon,
    QuickAccess,
    AddIns,
}

/// Every page: code, icon, name.
pub const PAGES: [(Page, &str, &str, &str, &str); 9] = [
    (Page::General, "general", "options", "General", "General"),
    (Page::Proofing, "proofing", "case", "Proofing", "Revisión"),
    (Page::Save, "save", "save", "Save", "Guardar"),
    (Page::Language, "language", "language", "Language", "Idioma"),
    (Page::Accessibility, "accessibility", "accessibility", "Accessibility", "Accesibilidad"),
    (Page::Advanced, "advanced", "configure", "Advanced", "Avanzadas"),
    (Page::Ribbon, "ribbon", "navPane", "Customize Ribbon", "Personalizar cinta de opciones"),
    (Page::QuickAccess, "quickAccess", "pin", "Quick Access Toolbar", "Barra de herramientas de acceso rápido"),
    (Page::AddIns, "addins", "addins", "Add-ins", "Complementos"),
];

impl Page {
    pub fn parse(code: &str) -> Option<Page> {
        PAGES.iter().find(|p| p.1.eq_ignore_ascii_case(code)).map(|p| p.0)
    }
}

/// The options while they are being changed.
pub struct Draft {
    pub page: Page,
    pub prefs: Prefs,
    pub(crate) sub: Option<Sub>,
    /// The recent list is emptied on accepting.
    pub(crate) clear_recent: bool,
    /// Copies to recover that nobody uses.
    #[cfg(not(target_arch = "wasm32"))]
    copies: Option<usize>,
    pub(crate) display_at: usize,
    pub(crate) writing_at: usize,
    pub(crate) source: String,
    pub(crate) command: Option<String>,
    pub(crate) place: Place,
    /// Tabs unfolded in the tree of the ribbon.
    pub(crate) open_tabs: Vec<String>,
    pub(crate) tabs_shown: &'static str,
    /// The quick access toolbar of this drawing instead of everyone's.
    pub(crate) here: bool,
    pub(crate) bar_at: usize,
    /// Add-ins: name and size.
    pub(crate) plugins: Vec<(String, u64)>,
    pub(crate) plugin_at: usize,
    pub(crate) manage: &'static str,
    /// What to tell under the lists.
    pub(crate) note: String,
}

/// Opens the window, or goes to another page of it.
pub fn open(app: &mut VisioApp, page: Page) {
    app.ui.backstage = false;
    app.ui.dialog = Some(Dialog::Options);
    if let Some(d) = app.ui.options.as_mut() {
        d.page = page;
        return;
    }
    let mut prefs = app.ui.prefs.clone();
    // These two are also on the View tab.
    prefs.settings.dynamic_grid = app.session.view.dynamic_grid;
    prefs.settings.auto_connect = app.session.view.auto_connect;
    let found = app.session.run("plugin.list", &json!({})).ok();
    let plugins = found.as_ref().and_then(|v| v.get("plugins")).and_then(Value::as_array).into_iter().flatten();
    let plugins = plugins.filter_map(|p| Some((p.get("name")?.as_str()?.to_string(), p.get("bytes").and_then(Value::as_u64).unwrap_or(0)))).collect();
    app.ui.options = Some(Box::new(Draft {
        page,
        prefs,
        sub: None,
        clear_recent: false,
        #[cfg(not(target_arch = "wasm32"))]
        copies: None,
        display_at: 0,
        writing_at: 0,
        source: "common".into(),
        command: None,
        place: Place::Tab(app.ui.tab.clone()),
        open_tabs: vec![app.ui.tab.clone()],
        tabs_shown: "all",
        here: false,
        bar_at: 0,
        plugins,
        plugin_at: 0,
        manage: "plugins",
        note: String::new(),
    }));
}

fn close(app: &mut VisioApp) {
    app.ui.options = None;
    app.ui.dialog = None;
    app.canvas.want_focus = true;
}

/// Around the content of the window.
const PAD: f32 = 7.0;
/// How far in the options of a section are.
const INDENT: f32 = 13.0;
/// The column of names on the General page.
const NAMES: f32 = 102.0;

/// Puts the changes into effect.
pub fn accept(app: &mut VisioApp) {
    let Some(d) = app.ui.options.take() else { return };
    let mut p = d.prefs;
    p.language = p.settings.display_language().into();
    // What may have changed elsewhere while the window was open.
    p.recent = if d.clear_recent { Vec::new() } else { app.ui.prefs.recent.clone() };
    p.favorites.clone_from(&app.ui.prefs.favorites);
    p.assistant = app.ui.prefs.assistant.clone();
    app.use_prefs(p);
    app.apply_settings();
    crate::canvas::forget_spelling(app);
    close(app);
}

pub fn show(app: &mut VisioApp, ctx: &egui::Context) {
    let Some(mut d) = app.ui.options.take() else {
        app.ui.dialog = None;
        return;
    };
    ctx.data_mut(|m| m.insert_temp(letters(), String::new()));
    let screen = ctx.content_rect().size();
    // The tests look at whole pages, without scrolling.
    let tallest = if cfg!(test) { f32::MAX } else { 678.0 };
    let size = vec2((screen.x - 40.0).min(826.0), (screen.y - 40.0).min(tallest));
    let t = Tokens::get(ctx);
    let mut end = None;
    let frame = egui::Frame::NONE
        .fill(t.ribbon)
        .stroke(Stroke::new(1.0, t.blue))
        .corner_radius(8.0)
        .inner_margin(PAD)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(egui::Id::unique("options")).backdrop_color(Color32::TRANSPARENT).frame(frame).show(ctx, |ui| {
        ui.set_min_size(size - Vec2::splat(2.0 * PAD));
        ui.set_max_size(size - Vec2::splat(2.0 * PAD));
        end = window(app, ui, &mut d, &t);
    });
    if matches!(d.sub, Some(Sub::Assistant)) {
        d.sub = None;
        app.ui.options = Some(d);
        accept(app);
        crate::assistant::open_settings(app);
        app.ui.pane = Some(crate::Pane::Assistant);
        return;
    }
    let sub = d.sub.is_some();
    ctx.data_mut(|m| m.insert_temp(letters(), String::new()));
    crate::options_lists::show_sub(app, ctx, &mut d);
    // A click outside does nothing: it would lose the changes.
    let key = |k| ctx.input(|i| i.modifiers.is_none() && i.key_pressed(k));
    if modal.is_top_modal && !modal.any_popup_open && !sub && end.is_none() {
        if key(egui::Key::Escape) {
            end = Some(false);
        } else if key(egui::Key::Enter) && ctx.memory(|m| m.focused().is_none()) {
            end = Some(true);
        }
    }
    match end {
        Some(false) => close(app),
        yes => {
            app.ui.options = Some(d);
            if yes.is_some() {
                accept(app);
            }
        }
    }
}

/// The window; whether it was accepted or cancelled.
fn window(app: &mut VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens) -> Option<bool> {
    let mut end = None;
    let all = ui.max_rect();
    small_text(ui);
    ui.visuals_mut().widgets.noninteractive.fg_stroke.color = t.text;
    ui.painter().text(all.left_top() + vec2(2.0, 9.0), Align2::LEFT_CENTER, l("Options", "Opciones"), regular(12.5), t.text);
    let corner = Rect::from_min_max(pos2(all.max.x - 58.0, all.min.y - 4.0), pos2(all.max.x, all.min.y + 24.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(corner).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        if crate::widgets::icon_button(ui, "close", l("Close without changes", "Cerrar sin cambios"), "", 26.0, false).clicked() {
            end = Some(false);
        }
        if crate::widgets::icon_button(ui, "help", l("Help", "Ayuda"), "", 26.0, false).clicked() {
            let text = l(
                "Choose a page on the left. Nothing changes until you press Accept; Cancel, the cross and Esc leave everything as it was. The ⓘ marks explain each option. Alt and the underlined letter choose an option.",
                "Elija una página a la izquierda. Nada cambia hasta pulsar Aceptar; Cancelar, la cruz y Esc dejan todo como estaba. Las marcas ⓘ explican cada opción. Alt y la letra subrayada eligen una opción.",
            );
            d.sub = Some(Sub::Message(text.into()));
        }
    });
    let body = Rect::from_min_max(pos2(all.min.x, all.min.y + 31.0), pos2(all.max.x, all.max.y - 30.0));
    let nav_w = if body.width() > 760.0 { 238.0 } else { 178.0 };
    let nav = Rect::from_min_size(body.min, vec2(nav_w, body.height()));
    ui.painter().rect(nav, CornerRadius::ZERO, t.panel, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    ui.scope_builder(egui::UiBuilder::new().max_rect(nav.shrink(1.0)), |ui| {
        egui::ScrollArea::vertical().id_salt("options-nav").show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (page, _, _, en, es) in PAGES {
                if matches!(page, Page::Ribbon | Page::AddIns) {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
                    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, t.border));
                }
                if nav_row(ui, t, l(en, es), d.page == page).clicked() {
                    d.page = page;
                    d.note.clear();
                }
            }
        });
    });
    let right = Rect::from_min_max(pos2(nav.max.x + 18.0 + INDENT, body.min.y), body.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
        ui.set_clip_rect(right.expand2(vec2(INDENT + 2.0, 2.0)).intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(("options-page", d.page as u8)).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 14.0);
            ui.spacing_mut().item_spacing = vec2(7.0, 6.0);
            page(app, ui, d, t);
            ui.add_space(10.0);
        });
    });
    let foot = Rect::from_min_max(pos2(all.min.x, all.max.y - 25.0), all.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(foot).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        let cancel = ui.add(egui::Button::new(l("Cancel", "Cancelar")).min_size(vec2(76.0, 24.0)));
        note(&cancel, l("Cancel", "Cancelar"));
        if cancel.clicked() {
            end = Some(false);
        }
        let name = l("Accept", "Aceptar");
        let ok = ui.add(egui::Button::new(egui::RichText::new(name).color(t.on_accent)).fill(t.accent).min_size(vec2(76.0, 24.0)));
        note(&ok, name);
        if ok.clicked() {
            end = Some(true);
        }
    });
    end
}

/// The letter size of the window and of the small ones it opens.
pub(crate) fn small_text(ui: &mut Ui) {
    for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
        ui.style_mut().text_styles.insert(style, regular(12.0));
    }
}

fn nav_row(ui: &mut Ui, t: &Tokens, name: &str, on: bool) -> Response {
    let g = ui.painter().layout(name.to_string(), regular(12.0), t.text, ui.available_width() - 18.0);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), (g.size().y + 11.0).max(27.0)), Sense::click());
    if on || resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 3.0, if on { t.pressed } else { t.hover });
    }
    if on {
        ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
    }
    ui.painter().galley(pos2(r.min.x + 9.0, r.center().y - g.size().y / 2.0), g, t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    note(&resp, name);
    resp
}

/// For the tests: where each control is.
pub(crate) fn note(_resp: &Response, _name: &str) {
    #[cfg(test)]
    crate::widgets::ROWS.with(|r| r.borrow_mut().push((_name.to_string(), _resp.rect)));
}

/// Access letters already given on the page.
fn letters() -> egui::Id {
    egui::Id::unique("options-letters")
}

/// The first letter of a name that nobody has on this page, and whether Alt and it were pressed.
fn letter(ui: &Ui, name: &str) -> (Option<char>, bool) {
    let taken: String = ui.data(|m| m.get_temp(letters())).unwrap_or_default();
    let free = name.chars().find(|c| c.is_ascii_alphabetic() && !taken.contains(c.to_ascii_lowercase()));
    let Some(c) = free else { return (None, false) };
    ui.data_mut(|m| m.insert_temp(letters(), format!("{taken}{}", c.to_ascii_lowercase())));
    let key = egui::Key::from_name(&c.to_ascii_uppercase().to_string());
    let front = ui.memory(|m| m.top_modal_layer()) == Some(ui.layer_id());
    let hit = front && ui.is_enabled() && key.is_some_and(|k| ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, k)));
    (free, hit)
}

fn lettered(text: &str, mark: Option<char>, ink: Color32, wrap: f32) -> egui::text::LayoutJob {
    let plain = egui::text::TextFormat::simple(regular(12.0), ink);
    let mut job = egui::text::LayoutJob { wrap: egui::text::TextWrapping::wrap_at_width(wrap), ..Default::default() };
    let at = mark.and_then(|c| text.find(c).map(|i| (i, i + c.len_utf8())));
    match at {
        Some((a, b)) => {
            job.append(text.get(..a).unwrap_or(""), 0.0, plain.clone());
            job.append(text.get(a..b).unwrap_or(""), 0.0, egui::text::TextFormat { underline: Stroke::new(1.0, ink), ..plain.clone() });
            job.append(text.get(b..).unwrap_or(""), 0.0, plain);
        }
        None => job.append(text, 0.0, plain),
    }
    job
}

pub(crate) fn paint_box(ui: &Ui, r: Rect, on: bool, enabled: bool, t: &Tokens) {
    let p = ui.painter();
    if on {
        let fill = if enabled { t.blue } else { t.text_disabled };
        p.rect_filled(r, 3.0, fill);
        let at = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.min.y + r.height() * y);
        let tick = if t.dark { Color32::from_gray(0x10) } else { Color32::WHITE };
        p.add(egui::Shape::line(vec![at(0.24, 0.52), at(0.43, 0.7), at(0.77, 0.32)], Stroke::new(1.6, tick)));
    } else {
        p.rect_stroke(r, 3.0, Stroke::new(1.0, if enabled { t.text_dim } else { t.text_disabled }), egui::StrokeKind::Inside);
    }
}

/// A box to tick with its name, which wraps.
pub(crate) fn check(ui: &mut Ui, v: &mut bool, name: &str) -> Response {
    check_with(ui, v, name, "")
}

/// [`check`] with an ⓘ that explains it.
pub(crate) fn check_with(ui: &mut Ui, v: &mut bool, name: &str, about: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    let (mark, typed) = letter(ui, name);
    let on = ui.is_enabled();
    let ink = if on { t.text } else { t.text_disabled };
    let extra = if about.is_empty() { 0.0 } else { 26.0 };
    ui.horizontal(|ui| {
        let g = ui.painter().layout_job(lettered(name, mark, ink, (ui.available_width() - 26.0 - extra).max(80.0)));
        let sense = if on { Sense::click() } else { Sense::hover() };
        let (r, mut resp) = ui.allocate_exact_size(vec2(g.size().x + 26.0, g.size().y.max(17.0)), sense);
        if (resp.clicked() || typed) && on {
            *v = !*v;
            resp.mark_changed();
        }
        let square = Rect::from_center_size(pos2(r.min.x + 9.0, r.min.y + 8.5), vec2(14.0, 14.0));
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(square.expand(3.0), 4.0, t.hover);
        }
        paint_box(ui, square, *v, on, &t);
        ui.painter().galley(pos2(r.min.x + 25.0, r.center().y - g.size().y / 2.0), g, ink);
        let value = *v;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, on, value, name));
        note(&resp, name);
        info(ui, about);
        resp
    })
    .inner
}

/// The ⓘ mark; nothing without a text.
pub(crate) fn info(ui: &mut Ui, about: &str) {
    if about.is_empty() {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(17.0, 17.0), Sense::hover());
    ui.painter().circle_stroke(r.center(), 6.5, Stroke::new(1.0, t.blue));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, "i", semibold(10.0), t.blue);
    let text = about.to_string();
    // Also when the hover cards are turned off: it is the only place that says it.
    if resp.contains_pointer() {
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), resp.id, resp.rect).show(|ui| {
            ui.set_max_width(340.0);
            ui.label(text);
        });
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, about));
}

/// Something that can't be chosen here, with the reason.
fn off(ui: &mut Ui, value: bool, name: &str, why: &str) {
    ui.horizontal(|ui| {
        let mut v = value;
        let w = ui.available_width() - 30.0;
        ui.scope(|ui| {
            ui.set_max_width(w);
            ui.disable();
            check(ui, &mut v, name);
        });
        info(ui, why);
    });
}

pub(crate) fn section(ui: &mut Ui, name: &str) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(9.0);
    // The name and its line stand out to the left of what they gather.
    let g = ui.painter().layout(name.to_string(), crate::theme::title(ui.ctx(), 12.0), t.text, ui.available_width() - 20.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 7.0), Sense::hover());
    let left = r.min.x - INDENT;
    ui.painter().galley(pos2(left, r.min.y), g, t.text);
    ui.painter().hline(left..=r.max.x, r.max.y - 1.0, Stroke::new(1.0, t.border));
    ui.add_space(3.0);
}

/// A name and, beside it, its control.
fn field(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(name).size(12.0));
        add(ui);
    });
}

fn choice(ui: &mut Ui, name: &str, v: &mut String, list: &[(&str, &str, &str)]) {
    field(ui, name, |ui| options(ui, name, 210.0, v, list));
}

/// The list of a choice, without its name.
fn options(ui: &mut Ui, name: &str, width: f32, v: &mut String, list: &[(&str, &str, &str)]) {
    let now = list.iter().find(|x| x.0 == v.as_str()).map_or("", |x| l(x.1, x.2));
    let r = egui::ComboBox::from_id_salt(name).width(width).selected_text(now).show_ui(ui, |ui| {
        for (code, en, es) in list {
            ui.selectable_value(v, (*code).to_string(), l(en, es));
        }
    });
    note(&r.response, name);
}

fn number<N: egui::emath::Numeric>(ui: &mut Ui, name: &str, v: &mut N, range: std::ops::RangeInclusive<N>, after: &str) {
    field(ui, name, |ui| {
        ui.add(egui::DragValue::new(v).range(range));
        if !after.is_empty() {
            ui.label(egui::RichText::new(after).size(12.0));
        }
    });
}

/// A slider between two words.
fn slider(ui: &mut Ui, name: &str, v: &mut u32, low: &str, high: &str, about: &str) {
    field(ui, name, |ui| {
        ui.label(egui::RichText::new(low).small());
        ui.add(egui::Slider::new(v, 0..=10).show_value(false));
        ui.label(egui::RichText::new(high).small());
        info(ui, about);
    });
}

pub(crate) fn button(ui: &mut Ui, name: &str) -> bool {
    button_if(ui, true, name)
}

pub(crate) fn button_if(ui: &mut Ui, on: bool, name: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let on = on && ui.is_enabled();
    let (mark, typed) = if on { letter(ui, name) } else { (None, false) };
    let job = lettered(name, mark, if on { t.text } else { t.text_disabled }, f32::INFINITY);
    let r = ui.add_enabled(on, egui::Button::new(job).min_size(vec2(0.0, 23.0)));
    note(&r, name);
    r.clicked() || (on && typed)
}

/// A folder to write or to choose.
fn folder(ui: &mut Ui, name: &str, v: &mut String, hint: &str) {
    ui.label(egui::RichText::new(name).size(12.0));
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 110.0).max(120.0);
        ui.add(egui::TextEdit::singleline(v).hint_text(hint).char_limit(4096).desired_width(w));
        ui.push_id(name, |ui| {
            if button(ui, l("Browse…", "Examinar…"))
                && let Some(p) = crate::options_lists::pick_folder()
            {
                *v = p;
            }
        });
    });
}

fn heading(ui: &mut Ui, t: &Tokens, page: Page) {
    let icon = PAGES.iter().find(|p| p.0 == page).map_or("options", |p| p.2);
    let text = match page {
        Page::General => l("General options for working with VisioCraft.", "Opciones generales para trabajar con VisioCraft."),
        Page::Proofing => {
            l("Change how VisioCraft corrects and formats your text.", "Cambie la forma en que VisioCraft corrige y da formato al texto.")
        }
        Page::Save => l("Customize how drawings are saved.", "Personalice el guardado de documentos."),
        Page::Language => l("Set your language preferences.", "Establecer las preferencias de idioma."),
        Page::Accessibility => l("Make VisioCraft more accessible.", "Mejore la accesibilidad de VisioCraft."),
        Page::Advanced => l("Advanced options for working with VisioCraft.", "Opciones avanzadas para trabajar con VisioCraft."),
        Page::Ribbon => l("Customize the ribbon.", "Personalice esta cinta de opciones."),
        Page::QuickAccess => l("Customize the Quick Access Toolbar.", "Personalice la barra de herramientas de acceso rápido."),
        Page::AddIns => l("View and manage add-ins.", "Vea y administre los complementos de VisioCraft."),
    };
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(24.0, 24.0)), icon, t.icon, t.accent);
        ui.add(egui::Label::new(egui::RichText::new(text).size(13.5)).wrap());
    });
}

fn page(app: &mut VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens) {
    heading(ui, t, d.page);
    match d.page {
        Page::General => general(app, ui, d),
        Page::Proofing => proofing(ui, d),
        Page::Save => save(app, ui, d),
        Page::Language => language(ui, d, t),
        Page::Accessibility => accessibility(ui, d),
        Page::Advanced => advanced(app, ui, d),
        Page::Ribbon => crate::options_lists::ribbon(app, ui, d, t),
        Page::QuickAccess => crate::options_lists::quick_access(app, ui, d, t),
        Page::AddIns => crate::options_lists::add_ins(ui, d, t),
    }
}

/// How much the hover cards say.
fn tip_style(ui: &mut Ui, p: &mut Prefs) {
    let mut v = if p.settings.no_tips {
        "none"
    } else if p.tips {
        "full"
    } else {
        "names"
    }
    .to_string();
    choice(
        ui,
        l("Screen tip style:", "Estilo de información en pantalla:"),
        &mut v,
        &[
            ("full", "Show feature descriptions in screen tips", "Mostrar descripciones de características"),
            ("names", "Don't show feature descriptions", "No mostrar descripciones de características"),
            ("none", "Don't show screen tips", "No mostrar información en pantalla"),
        ],
    );
    (p.tips, p.settings.no_tips) = (v == "full" || (v == "none" && p.tips), v == "none");
}

fn start_page(ui: &mut Ui, p: &mut Prefs) {
    check(
        ui,
        &mut p.start_on_home,
        l("Show the Start screen when this application starts", "Mostrar la pantalla Inicio cuando se inicie esta aplicación"),
    );
}

fn general(app: &mut VisioApp, ui: &mut Ui, d: &mut Draft) {
    let p = &mut d.prefs;
    section(ui, l("User interface options", "Opciones de la interfaz del usuario"));
    check_with(
        ui,
        &mut p.mini_toolbar,
        l("Show the mini toolbar on selection", "Mostrar minibarra de herramientas al seleccionar"),
        l(
            "The small bar with font, colour and alignment beside what you select.",
            "La barra pequeña con fuente, color y alineación junto a lo seleccionado.",
        ),
    );
    check_with(
        ui,
        &mut p.settings.live_preview,
        l("Enable live preview", "Habilitar vista previa activa"),
        l(
            "Pointing at a style or a colour shows it on the selected shapes before you choose it.",
            "Al señalar un estilo o un color se ve en las formas seleccionadas antes de elegirlo.",
        ),
    );
    check_with(
        ui,
        &mut p.settings.shape_preview,
        l("Enable live preview in the Shapes window", "Habilitar vista previa dinámica en la ventana Formas"),
        l("Pointing at a shape of the panel shows it larger.", "Al señalar una forma del panel se muestra más grande."),
    );
    tip_style(ui, p);

    section(ui, l("Personalize your copy", "Personalizar la copia"));
    egui::Grid::new("personal").num_columns(2).min_col_width(NAMES).spacing(vec2(12.0, 5.0)).show(ui, |ui| {
        ui.label(l("User name:", "Nombre de usuario:"));
        ui.add(egui::TextEdit::singleline(&mut p.user_name).char_limit(80).desired_width(230.0));
        ui.end_row();
        ui.label(l("Initials:", "Iniciales:"));
        let hint = crate::settings::initials(&p.user_name);
        ui.add(egui::TextEdit::singleline(&mut p.settings.initials).hint_text(hint).char_limit(5).desired_width(70.0));
        ui.end_row();
    });
    check_with(
        ui,
        &mut p.settings.always_own_name,
        l("Always use these values in live sessions", "Usar siempre estos valores en las sesiones en vivo"),
        l(
            "VisioCraft has no accounts: this keeps your name when you join a session with another.",
            "VisioCraft no tiene cuentas: esto mantiene su nombre al entrar en una sesión con otro.",
        ),
    );
    let mut back = if p.ornament { "mandala" } else { "none" }.to_string();
    egui::Grid::new("looks").num_columns(2).min_col_width(NAMES).spacing(vec2(12.0, 5.0)).show(ui, |ui| {
        let name = l("Background:", "Fondo:");
        ui.label(name);
        options(ui, name, 155.0, &mut back, &[("mandala", "Mandala", "Mandala"), ("none", "No background", "Sin fondo")]);
        ui.end_row();
        let name = l("Theme:", "Tema:");
        ui.label(name);
        let list = [("light", "Light", "Claro"), ("dark", "Dark", "Oscuro"), ("system", "Use system setting", "Usar configuración del sistema")];
        options(ui, name, 215.0, &mut p.theme, &list);
        ui.end_row();
    });
    p.ornament = back == "mandala";

    section(ui, l("Start up options", "Opciones de inicio"));
    start_page(ui, p);

    section(ui, l("Assistant and defaults", "Asistente y valores predeterminados"));
    ui.horizontal_wrapped(|ui| {
        if button(ui, l("Accept and open the assistant's settings…", "Aceptar y abrir los ajustes del asistente…")) {
            d.sub = Some(Sub::Assistant);
        }
        if button(ui, l("Restore the default options", "Restaurar las opciones predeterminadas")) {
            let old = d.prefs.clone();
            d.prefs = Prefs { user_name: old.user_name, language: old.language, assistant: old.assistant, macros: old.macros, ..Prefs::default() };
            d.prefs.put_language_first();
            d.note =
                l("The defaults are set: press Accept to keep them.", "Valores predeterminados puestos: pulse Aceptar para conservarlos.").into();
        }
    });
    if !d.note.is_empty() {
        ui.label(egui::RichText::new(&d.note).weak());
    }
    let _ = app;
}

fn proofing(ui: &mut Ui, d: &mut Draft) {
    let s = &mut d.prefs.settings;
    section(ui, l("AutoCorrect options", "Opciones de Autocorrección"));
    ui.label(l("Change how VisioCraft corrects text as you type:", "Cambie la forma en que VisioCraft corrige el texto mientras escribe:"));
    if button(ui, l("AutoCorrect Options…", "Opciones de Autocorrección…")) {
        d.sub = Some(Sub::AutoCorrect { from: String::new(), to: String::new() });
    }
    section(ui, l("When correcting spelling", "Al corregir la ortografía en los programas"));
    check(ui, &mut s.skip_upper, l("Ignore words in UPPERCASE", "Omitir palabras en MAYÚSCULAS"));
    check(ui, &mut s.skip_numbers, l("Ignore words that contain numbers", "Omitir palabras que contengan números"));
    check(ui, &mut s.skip_addresses, l("Ignore Internet and file addresses", "Omitir archivos y direcciones de Internet"));
    check(ui, &mut s.repeated, l("Flag repeated words", "Marcar palabras repetidas"));
    check(ui, &mut s.french_capitals, l("Enforce accented uppercase in French", "Exigir mayúsculas acentuadas en francés"));
    check(ui, &mut s.main_only, l("Suggest from main dictionary only", "Sugerir solo del diccionario principal"));
    if button(ui, l("Custom Dictionaries…", "Diccionarios personalizados…")) {
        d.sub = Some(Sub::Dictionaries { word: String::new() });
    }
    let both = ("both", "Traditional and new spellings", "Ortografía tradicional y nueva");
    choice(
        ui,
        l("French modes:", "Modos del francés:"),
        &mut s.french,
        &[both, ("traditional", "Traditional spelling", "Ortografía tradicional"), ("new", "New spelling", "Ortografía nueva")],
    );
    choice(
        ui,
        l("Spanish modes:", "Modos del español:"),
        &mut s.spanish,
        &[
            ("tuteo", "Tuteo verb forms only", "Solo formas verbales de tuteo"),
            ("both", "Tuteo and voseo verb forms", "Formas verbales de tuteo y voseo"),
            ("voseo", "Voseo verb forms only", "Solo formas verbales de voseo"),
        ],
    );
    choice(
        ui,
        l("Brazilian Portuguese modes:", "Modos del portugués brasileño:"),
        &mut s.portuguese,
        &[("new", "Post-reform", "Posterior a la reforma"), ("old", "Pre-reform", "Anterior a la reforma"), ("both", "Both", "Ambas")],
    );
    section(ui, l("When correcting spelling in VisioCraft", "Al corregir la ortografía en VisioCraft"));
    check_with(
        ui,
        &mut s.check_typing,
        l("Check spelling as you type", "Revisar ortografía mientras se escribe"),
        l(
            "Without a dictionary, only repeated words and the forms of the modes above are marked: VisioCraft brings no word lists. Add yours (.dic with its .aff) in Custom Dictionaries.",
            "Sin un diccionario solo se marcan las palabras repetidas y las formas de los modos de arriba: VisioCraft no trae listas de palabras. Agregue la suya (.dic con su .aff) en Diccionarios personalizados.",
        ),
    );
    check(ui, &mut s.hide_errors, l("Hide spelling errors", "Ocultar errores de ortografía"));
}

fn save(app: &mut VisioApp, ui: &mut Ui, d: &mut Draft) {
    let s = &mut d.prefs.settings;
    section(ui, l("Save documents", "Guardar documentos"));
    choice(
        ui,
        l("Save files in this format:", "Guardar archivos en este formato:"),
        &mut s.format,
        &[("vcraft", "VisioCraft drawing (.vcraft)", "Dibujo de VisioCraft (.vcraft)"), ("vsdx", "Visio drawing (.vsdx)", "Dibujo de Visio (.vsdx)")],
    );
    let desktop = !cfg!(target_arch = "wasm32");
    let web = l("The web version can't keep files on the computer.", "La versión web no puede guardar archivos en el equipo.");
    if desktop {
        ui.horizontal_wrapped(|ui| {
            let mut on = s.recover_minutes > 0;
            let changed = ui
                .scope(|ui| check(ui, &mut on, l("Save AutoRecover information every", "Guardar información de Autorrecuperación cada")).changed())
                .inner;
            if changed {
                s.recover_minutes = if on { 10 } else { 0 };
            }
            ui.add_enabled(on, egui::DragValue::new(&mut s.recover_minutes).range(u32::from(on)..=120));
            ui.label(l("minutes", "minutos"));
        });
        ui.horizontal_wrapped(|ui| {
            let m = &mut d.prefs.autosave_minutes;
            let mut on = *m > 0;
            let name = l("Save the drawing over its own .vcraft every", "Guardar el dibujo sobre su propio .vcraft cada");
            if ui.scope(|ui| check(ui, &mut on, name).changed()).inner {
                *m = if on { 5 } else { 0 };
            }
            ui.add_enabled(on, egui::DragValue::new(m).range(u32::from(on)..=120));
            ui.label(l("minutes", "minutos"));
        });
    } else {
        off(ui, false, l("Save AutoRecover information", "Guardar información de Autorrecuperación"), web);
    }
    check(ui, &mut s.ask_properties, l("Prompt for document properties on first save", "Pedir propiedades del documento al guardar por primera vez"));
    check(
        ui,
        &mut s.direct_files,
        l(
            "Don't show the File page when opening or saving with keyboard shortcuts",
            "No mostrar la página Archivo al abrir o guardar archivos con métodos abreviados de teclado",
        ),
    );
    check_with(
        ui,
        &mut s.more_places,
        l("Show additional places for saving", "Mostrar sitios adicionales para guardar"),
        l("The folders of your recent drawings, on File › Save As.", "Las carpetas de sus dibujos recientes, en Archivo › Guardar como."),
    );
    check(ui, &mut s.save_here, l("Save to this computer's folder by default:", "Guardar en esta carpeta del PC de forma predeterminada:"));
    let documents = l("Your documents folder", "Su carpeta de documentos");
    ui.add_enabled_ui(s.save_here, |ui| {
        folder(ui, l("Default local file location:", "Ubicación de archivo local predeterminada:"), &mut s.save_folder, documents)
    });
    folder(
        ui,
        l("Default personal templates location:", "Ubicación predeterminada de plantillas personales:"),
        &mut s.template_folder,
        l("None", "Ninguna"),
    );

    section(ui, l("Offline editing options", "Opciones de edición sin conexión"));
    ui.label(l(
        "VisioCraft always works on this computer: there are no files checked out from a server. These are the drafts that let you recover a drawing.",
        "VisioCraft trabaja siempre en este equipo: no hay archivos desprotegidos de un servidor. Estos son los borradores que permiten recuperar un dibujo.",
    ));
    folder(
        ui,
        l("Drafts location:", "Ubicación de borradores:"),
        &mut s.drafts_folder,
        l("VisioCraft's own folder", "La carpeta propia de VisioCraft"),
    );

    section(ui, l("Cache settings", "Configuración de caché"));
    number(ui, l("Days to keep drafts:", "Días que se conservan los borradores:"), &mut s.cache_days, 1..=365, "");
    check(ui, &mut s.cache_on_close, l("Delete drafts when VisioCraft is closed", "Eliminar los borradores cuando se cierre VisioCraft"));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let place = crate::recovery::folder(app);
        let n = *d.copies.get_or_insert_with(|| crate::recovery::left(&place, 36_500).len());
        ui.label(format!("{} {n}", l("Drafts of earlier sessions:", "Borradores de sesiones anteriores:")));
        if button_if(ui, n > 0, l("Delete stored drafts", "Eliminar los borradores almacenados")) {
            d.sub = Some(Sub::DeleteDrafts(n));
            d.copies = None;
        }
    }
    let _ = app;
}

fn language(ui: &mut Ui, d: &mut Draft, t: &Tokens) {
    let s = &mut d.prefs.settings;
    section(ui, l("Display language", "Idioma para mostrar"));
    ui.label(l(
        "Menus, buttons and messages are shown in the first language of the list.",
        "Los menús, botones y mensajes se muestran en el primer idioma de la lista.",
    ));
    let mut rows: Vec<String> = Vec::new();
    for (i, c) in s.display.iter().enumerate() {
        let name = match c.as_str() {
            "en" => l("English", "Inglés"),
            "es" => l("Spanish", "Español"),
            _ => l("Match the system", "Coincidir con el sistema"),
        };
        rows.push(format!("{}. {name}{}", i + 1, if i == 0 { l(" <preferred>", " <preferido>") } else { "" }));
    }
    ui.horizontal_top(|ui| {
        let w = (ui.available_width() - 200.0).clamp(150.0, 420.0);
        list_box(ui, t, "display", vec2(w, 100.0), &rows, &mut d.display_at);
        ui.vertical(|ui| {
            let at = d.display_at.min(s.display.len().saturating_sub(1));
            ui.horizontal(|ui| {
                button_if(ui, false, l("Add a Language", "Agregar un idioma"));
                info(ui, l("VisioCraft is translated to these two languages.", "VisioCraft está traducido a estos dos idiomas."));
            });
            ui.horizontal(|ui| {
                if button_if(ui, at > 0, l("Move Up", "Subir")) {
                    s.display.swap(at, at - 1);
                    d.display_at = at - 1;
                }
                if button_if(ui, at + 1 < s.display.len(), l("Move Down", "Bajar")) {
                    s.display.swap(at, at + 1);
                    d.display_at = at + 1;
                }
            });
            if button_if(ui, at > 0, l("Set as Preferred", "Establecer como Preferido")) {
                let x = s.display.remove(at);
                s.display.insert(0, x);
                d.display_at = 0;
            }
        });
    });
    section(ui, l("Authoring languages and proofing", "Corrección e idiomas de creación"));
    ui.label(l(
        "The languages you write in: the spelling check applies their rules.",
        "Los idiomas en los que escribe: la revisión ortográfica aplica sus reglas.",
    ));
    let rows: Vec<String> = s
        .writing
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{}{}", language_name(c), if i == 0 { l(" <preferred>", " <preferido>") } else { "" }))
        .collect();
    ui.horizontal_top(|ui| {
        let w = (ui.available_width() - 200.0).clamp(150.0, 420.0);
        list_box(ui, t, "writing", vec2(w, 150.0), &rows, &mut d.writing_at);
        ui.vertical(|ui| {
            ui.push_id("writing-buttons", |ui| {
                let mut add = String::new();
                let name = l("Add a Language…", "Agregar un idioma…");
                let r = egui::ComboBox::from_id_salt("add-writing").width(170.0).selected_text(name).show_ui(ui, |ui| {
                    for x in LANGUAGES.iter().filter(|x| !s.writing.iter().any(|w| w == x.0)) {
                        ui.selectable_value(&mut add, x.0.to_string(), l(x.1, x.2));
                    }
                });
                note(&r.response, name);
                if !add.is_empty() {
                    s.writing.push(add);
                    d.writing_at = s.writing.len() - 1;
                }
                let at = d.writing_at.min(s.writing.len().saturating_sub(1));
                if button_if(ui, s.writing.len() > 1, l("Remove", "Quitar")) {
                    s.writing.remove(at);
                    d.writing_at = 0;
                }
                if button_if(ui, at > 0 && at < s.writing.len(), l("Set as Preferred", "Establecer como Preferido")) {
                    let x = s.writing.remove(at);
                    s.writing.insert(0, x);
                    d.writing_at = 0;
                }
            });
        });
    });
    off(
        ui,
        false,
        l("Store my authoring languages in the cloud", "Almacenar mis idiomas de creación en la nube"),
        l(
            "VisioCraft has no cloud account: your preferences stay on this computer.",
            "VisioCraft no tiene cuenta en la nube: sus preferencias se quedan en este equipo.",
        ),
    );
}

fn tip_keys(ui: &mut Ui, d: &mut Draft) {
    let on = !d.prefs.settings.no_tips;
    ui.add_enabled_ui(on, |ui| {
        check(
            ui,
            &mut d.prefs.settings.tip_shortcuts,
            l("Show shortcut keys in screen tips", "Mostrar teclas de método abreviado en la información en pantalla"),
        )
    });
}

fn accessibility(ui: &mut Ui, d: &mut Draft) {
    section(ui, l("Feedback options", "Opciones de comentarios"));
    tip_style(ui, &mut d.prefs);
    tip_keys(ui, d);
    section(ui, l("Application display options", "Opciones de presentación de la aplicación"));
    start_page(ui, &mut d.prefs);
    section(ui, l("Diagrams from data", "Diagramas a partir de datos"));
    check_with(
        ui,
        &mut d.prefs.settings.map_columns,
        l(
            "Enable the mapping lists when creating a diagram from data",
            "Habilitar la lista desplegable de opciones de asignación al crear un diagrama a partir de datos",
        ),
        l(
            "Choose from a list which column of the table is the text, the next step, the kind and the lane.",
            "Elija de una lista qué columna de la tabla es el texto, el paso siguiente, el tipo y el carril.",
        ),
    );
}

fn advanced(app: &VisioApp, ui: &mut Ui, d: &mut Draft) {
    let s = &mut d.prefs.settings;
    section(ui, l("Editing options", "Opciones de edición"));
    check_with(
        ui,
        &mut s.dynamic_grid,
        l("Enable dynamic grid", "Habilitar cuadrícula dinámica"),
        l(
            "Lines that help to line up a shape with the others while you drag it.",
            "Líneas que ayudan a alinear una forma con las demás mientras la arrastra.",
        ),
    );
    check(ui, &mut s.split_connectors, l("Enable connector splitting", "Habilitar división de conectores"));
    check(ui, &mut s.delete_connectors, l("Delete connectors when deleting shapes", "Eliminar conectores al eliminar formas"));
    check(ui, &mut s.auto_connect, l("Enable AutoConnect", "Habilitar conexión automática"));
    check(ui, &mut s.transitions, l("Enable transitions", "Habilitar transiciones"));
    check(ui, &mut s.wheel_zoom, l("Zoom on roll with the mouse wheel", "Hacer zoom al usar la rueda del mouse"));
    check(ui, &mut s.center_zoom, l("Center selection on zoom", "Centrar la selección al hacer zoom"));
    check(ui, &mut s.select_partial, l("Select shapes partially within area", "Seleccionar formas parcialmente dentro del área"));
    check(ui, &mut s.more_handles, l("Show more shape handles on hover", "Mostrar más controladores de forma al mantener el mouse"));
    check(ui, &mut s.complete_formulas, l("Autocomplete formulas in the Shape Sheet", "Autocompletar fórmulas de la hoja de formas"));
    check_with(
        ui,
        &mut s.enter_commits,
        l("Pressing ENTER commits shape text", "Al presionar ENTRAR se fija el texto de forma"),
        l("Shift+Enter then begins a new line.", "Mayús+Entrar empieza entonces una línea nueva."),
    );
    number(ui, l("Maximum number of undos:", "Número máximo de acciones de deshacer:"), &mut s.undo_limit, 1..=1000, "");
    number(
        ui,
        l("Automatically zoom text when editing under", "Zoom automático al editar texto menor de"),
        &mut s.edit_zoom,
        0..=72,
        l("points", "puntos"),
    );
    ui.label(egui::RichText::new(l("Freeform drawing", "Dibujo de forma libre")).size(12.0).strong());
    let (tight, loose) = (l("Tight", "Estrecho"), l("Loose", "Separado"));
    slider(
        ui,
        l("Precision:", "Precisión:"),
        &mut s.precision,
        tight,
        loose,
        l("How closely the outline follows your hand.", "Cuánto sigue el contorno a su mano."),
    );
    slider(
        ui,
        l("Smoothing:", "Suavizado:"),
        &mut s.smoothing,
        tight,
        loose,
        l("How rounded the outline is left.", "Cuánto se redondea el contorno."),
    );
    ui.label(egui::RichText::new(l("Pen tool", "Herramienta Lápiz")).size(12.0).strong());
    let about = l(
        "How soon a stroke becomes a shape of its own. Slow: the strokes that follow at once are joined to it.",
        "Cuánto tarda un trazo en ser una forma propia. Lenta: los trazos que siguen enseguida se unen a él.",
    );
    slider(ui, l("Auto-create speed:", "Velocidad de creación automática:"), &mut s.pen_speed, l("Slow", "Lenta"), l("Fast", "Rápida"), about);

    section(ui, l("Display", "Presentación"));
    ui.horizontal_wrapped(|ui| {
        ui.label(l("Show this number of recent documents:", "Mostrar este número de documentos recientes:"));
        ui.add(egui::DragValue::new(&mut d.prefs.recent_count).range(1..=MAX_RECENT));
        info(ui, l("On File › Open and Home.", "En Archivo › Abrir e Inicio."));
        if button_if(ui, !d.clear_recent && !app.ui.prefs.recent.is_empty(), l("Clear the list", "Vaciar la lista")) {
            d.clear_recent = true;
        }
        if d.clear_recent {
            ui.label(egui::RichText::new(l("It is cleared on accepting.", "Se vacía al aceptar.")).weak());
        }
    });
    number(ui, l("Show this number of recent folders:", "Mostrar este número de carpetas recientes:"), &mut s.recent_folders, 0..=20, "");
    check(ui, &mut s.action_tags, l("Show action tags", "Mostrar etiquetas de acción"));
    check(ui, &mut s.shapes_tips, l("Show Shapes window screen tips", "Mostrar información en pantalla de la ventana Formas"));
    check(ui, &mut s.other_tips, l("Show other screen tips", "Mostrar otra información en pantalla"));
    tip_keys(ui, d);
    let s = &mut d.prefs.settings;
    let desktop = !cfg!(target_arch = "wasm32");
    let name = l("Disable hardware graphics acceleration", "Deshabilitar aceleración gráfica de hardware");
    if desktop {
        check_with(
            ui,
            &mut s.no_acceleration,
            name,
            l(
                "From the next start. If this computer can't draw without its graphics card, the option turns itself off.",
                "Desde el próximo inicio. Si este equipo no puede dibujar sin la tarjeta gráfica, la opción se desactiva sola.",
            ),
        );
    } else {
        off(ui, false, name, l("The browser decides it.", "Lo decide el navegador."));
    }
    ui.label(egui::RichText::new(l("Stencil spacing", "Espaciado de galería de símbolos")).size(12.0).strong());
    number(ui, l("Characters per line:", "Caracteres por línea:"), &mut s.label_chars, 6..=40, "");
    number(ui, l("Lines per master:", "Líneas por patrón:"), &mut s.label_lines, 1..=4, "");
    ui.label(egui::RichText::new(l("Default units", "Unidades predeterminadas")).size(12.0).strong());
    choice(
        ui,
        l("Text:", "Texto:"),
        &mut s.text_unit,
        &[("pt", "Points", "Puntos"), ("mm", "Millimetres", "Milímetros"), ("in", "Inches", "Pulgadas"), ("px", "Pixels", "Píxeles")],
    );
    choice(ui, l("Angle:", "Ángulo:"), &mut s.angle_unit, &[("deg", "Degrees", "Grados"), ("rad", "Radians", "Radianes")]);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(false, |ui| choice(ui, l("Duration:", "Duración:"), &mut "d".to_string(), &[("d", "Days", "Días")]));
        info(ui, l("The cells of a VisioCraft shape have no durations.", "Las celdas de una forma de VisioCraft no tienen duraciones."));
    });
    check_with(
        ui,
        &mut s.ask_units,
        l("Always ask the units when creating a new blank drawing", "Preguntar siempre el sistema de unidades al crear un nuevo dibujo en blanco"),
        l("Metric (A4) or United States (Letter).", "Métrico (A4) o de Estados Unidos (Carta)."),
    );

    section(ui, l("Save and open", "Guardar o abrir"));
    check(
        ui,
        &mut s.warn_save,
        l("Show warnings before saving in another program's format", "Mostrar advertencias antes de guardar en el formato de otro programa"),
    );
    check(
        ui,
        &mut s.warn_open,
        l("Show warnings before opening another program's file", "Mostrar advertencias antes de abrir un archivo de otro programa"),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(l("Language for file conversion on open:", "Idioma para la conversión de archivos al abrir:"));
        info(
            ui,
            l(
                "For text files (.csv, .svg, .mmd…) that don't say their encoding.",
                "Para archivos de texto (.csv, .svg, .mmd…) que no indican su codificación.",
            ),
        );
    });
    ui.indent("conversion", |ui| {
        for (code, en, es) in [
            ("auto", "Let VisioCraft decide", "Dejar que VisioCraft decida"),
            ("ask", "Ask me", "Preguntar"),
            ("use", "Use the following language:", "Utilizar el siguiente idioma:"),
        ] {
            let r = ui.radio_value(&mut s.text_mode, code.to_string(), l(en, es));
            note(&r, l(en, es));
        }
        ui.add_enabled_ui(s.text_mode == "use", |ui| asks::language_box(ui, "conversion-language", &mut s.text_language));
    });
    check_with(
        ui,
        &mut s.svg_drawing,
        l("Include VisioCraft elements when saving in SVG", "Incluir elementos de VisioCraft al guardar en SVG"),
        l(
            "The SVG also carries the page, to go on editing it here. Comments and linked data are not included.",
            "El SVG lleva además la página, para seguir editándola aquí. No se incluyen comentarios ni datos vinculados.",
        ),
    );

    section(ui, l("Shape search", "Buscar forma"));
    check(ui, &mut s.show_search, l("Show the Shape Search pane", "Mostrar panel Buscar forma"));
    ui.horizontal_wrapped(|ui| {
        ui.label(l("Search for:", "Buscar:"));
        for (v, en, es) in
            [(false, "All of the words (AND)", "Todas las palabras (AND)"), (true, "Any of the words (OR)", "Cualquiera de las palabras (OR)")]
        {
            let r = ui.radio_value(&mut s.search_any, v, l(en, es));
            note(&r, l(en, es));
        }
    });

    section(ui, l("General", "General"));
    let mut developer = s.ribbon.shows("Developer");
    if check_with(
        ui,
        &mut developer,
        l("Run in developer mode", "Ejecutar en modo para programadores"),
        l("Shows the Developer tab: Shape Sheet, masters and plugins.", "Muestra la pestaña Programador: hoja de formas, maestros y complementos."),
    )
    .changed()
    {
        s.ribbon.show("Developer", developer);
    }
    check_with(
        ui,
        &mut s.automation,
        l("Enable automation events", "Habilitar eventos de automatización"),
        l("Without it, macros and plugins don't run.", "Sin esto, las macros y los complementos no se ejecutan."),
    );
    check(ui, &mut s.one_sheet, l("Open all Shape Sheets in the same window", "Abrir todas las hojas de formas en la misma ventana"));
    off(
        ui,
        false,
        l("Put all settings in the Windows registry", "Incluir toda la configuración en el Registro de Windows"),
        l(
            "VisioCraft keeps its settings in a file of its own, the same on every system.",
            "VisioCraft guarda su configuración en un archivo propio, igual en todos los sistemas.",
        ),
    );
    if button(ui, l("File Locations…", "Ubicación de archivos…")) {
        d.sub = Some(Sub::Places);
    }
}

/// A list to choose a row of, with its own scroll; the row clicked twice.
pub(crate) fn list_box(ui: &mut Ui, t: &Tokens, id: &str, size: egui::Vec2, rows: &[String], at: &mut usize) -> Option<usize> {
    let rows: Vec<(String, String)> = rows.iter().map(|r| (String::new(), r.clone())).collect();
    icon_list(ui, t, id, size, &rows, at)
}

/// [`list_box`] with an icon in each row.
pub(crate) fn icon_list(ui: &mut Ui, t: &Tokens, id: &str, size: egui::Vec2, rows: &[(String, String)], at: &mut usize) -> Option<usize> {
    let mut twice = None;
    framed_list(ui, t, id, size, |ui| {
        let has_icons = rows.iter().any(|r| !r.0.is_empty());
        egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show_rows(ui, 24.0, rows.len(), |ui, range| {
            for i in range {
                let Some((icon, name)) = rows.get(i) else { continue };
                let resp = list_row(ui, t, icon, name, if has_icons { 28.0 } else { 8.0 }, i == *at);
                if resp.clicked() {
                    *at = i;
                }
                if resp.double_clicked() {
                    twice = Some(i);
                }
            }
        });
    });
    twice
}

pub(crate) fn framed_list(ui: &mut Ui, t: &Tokens, id: &str, size: egui::Vec2, add: impl FnOnce(&mut Ui)) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(r, 2.0, t.ribbon, Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
    let down = egui::Layout::top_down(egui::Align::Min);
    ui.scope_builder(egui::UiBuilder::new().id_salt(id).max_rect(r.shrink(3.0)).layout(down), |ui| {
        ui.set_clip_rect(r.shrink(1.0).intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// A row of a list: its icon and its name, cut if it is too long.
pub(crate) fn list_row(ui: &mut Ui, t: &Tokens, icon: &str, name: &str, indent: f32, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    if on || resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 2.0, if on { t.checked } else { t.hover });
    }
    if !icon.is_empty() {
        let c = Pos2::new(r.min.x + indent - 14.0, r.center().y);
        icons::paint(ui.painter(), Rect::from_center_size(c, vec2(16.0, 16.0)), icon, t.icon, t.accent);
    }
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), regular(12.0), t.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - indent - 6.0).max(10.0));
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(r.min.x + indent, r.center().y - g.size().y / 2.0), g, t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    note(&resp, name);
    resp
}
