//! The assistant as a side chat: a header with the model in use, bubbles, what each tool did in
//! words, the proposal's Apply / Discard card, a composer (Enter sends) and a settings page.
//! The agent runs on a worker thread with a copy of the drawing; what it changes comes back as a
//! proposal branch (or, in Edit mode, is applied as one undo step). The conversation is kept
//! between questions. Keys stay on this machine and are only ever shown masked.

use egui::{Align, Color32, CornerRadius, Layout, Rect, Sense, Stroke, Ui, vec2};
use serde_json::json;
use visiocraft_ai::{Mode, keys, providers};

use crate::i18n::l;
use crate::prefs::AssistantPrefs;
use crate::theme::Tokens;
use crate::widgets::icon_button;
use crate::{VisioApp, icons};

/// Suggestions of the welcome page: icon, title, the prompt (one that ends in ": " waits for
/// the person's text) in English and Spanish.
const SUGGESTIONS: &[(&str, &str, &str, &str, &str)] = &[
    ("process", "Flowchart of a process", "Flujograma de un proceso", "Make a flowchart of this process: ", "Haz un flujograma de este proceso: "),
    (
        "comment",
        "From meeting notes to a diagram",
        "De notas de reunión a diagrama",
        "Turn these meeting notes into a flowchart: ",
        "Convierte estas notas de reunión en un flujograma: ",
    ),
    ("info", "Explain this diagram", "Explicar este diagrama", "Explain what this diagram shows.", "Explica qué representa este diagrama."),
    (
        "check",
        "Check and fix the diagram",
        "Revisar y corregir el diagrama",
        "Check the diagram and fix its problems.",
        "Comprueba el diagrama y corrige los problemas.",
    ),
    (
        "sticky",
        "Group and sum up the notes",
        "Agrupar y resumir las notas",
        "Group the sticky notes by topic and sum up each group.",
        "Agrupa las notas adhesivas por tema y resume cada grupo.",
    ),
];

struct ModeInfo {
    id: &'static str,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    mode: Mode,
    en: &'static str,
    es: &'static str,
    about_en: &'static str,
    about_es: &'static str,
}

const MODES: [ModeInfo; 4] = [
    ModeInfo {
        id: "ask",
        mode: Mode::Ask,
        en: "Ask",
        es: "Preguntar",
        about_en: "Reads the drawing and answers. Changes nothing.",
        about_es: "Lee el dibujo y responde. No cambia nada.",
    },
    ModeInfo {
        id: "comment",
        mode: Mode::Comment,
        en: "Comment",
        es: "Comentar",
        about_en: "Can also leave comments on the shapes.",
        about_es: "También puede dejar comentarios en las formas.",
    },
    ModeInfo {
        id: "propose",
        mode: Mode::Propose,
        en: "Propose",
        es: "Proponer",
        about_en: "Shows its changes and you decide whether to apply them.",
        about_es: "Muestra los cambios y usted decide si los aplica.",
    },
    ModeInfo {
        id: "edit",
        mode: Mode::Edit,
        en: "Edit",
        es: "Editar",
        about_en: "Changes the drawing itself. One undo takes it all back.",
        about_es: "Cambia el dibujo directamente. Un solo Deshacer lo revierte todo.",
    },
];

fn mode_info(id: &str) -> &'static ModeInfo {
    MODES.iter().find(|m| m.id == id).unwrap_or(&MODES[2])
}

/// One entry of the conversation.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    User(String),
    Bot(String),
    /// A tool the assistant used, in words.
    Tool {
        ok: bool,
        text: String,
    },
    Note(String),
}

/// What the worker sends back.
#[cfg(not(target_arch = "wasm32"))]
enum Msg {
    Event(visiocraft_ai::Event),
    Done {
        outcome: Result<visiocraft_ai::Outcome, String>,
        ops: Vec<visiocraft_engine::Op>,
        branch: Option<Box<visiocraft_engine::Branch>>,
        agent: Box<visiocraft_ai::Agent>,
    },
}

/// The pane's live state (its settings are in the preferences).
#[derive(Default)]
pub struct State {
    pub input: String,
    pub items: Vec<Item>,
    /// Tokens of the whole conversation: input, output.
    pub usage: (u64, u64),
    pub busy: bool,
    pub error: Option<String>,
    /// The quota ran out in the middle: the conversation can go on.
    pub resumable: bool,
    /// The settings page is open with this draft; Save keeps it.
    draft: Option<AssistantPrefs>,
    key_input: String,
    focus_input: bool,
    #[cfg(not(target_arch = "wasm32"))]
    agent: Option<visiocraft_ai::Agent>,
    #[cfg(not(target_arch = "wasm32"))]
    rx: Option<std::sync::mpsc::Receiver<Msg>>,
    #[cfg(not(target_arch = "wasm32"))]
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Commands in the journal when the question was asked.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    started_at: usize,
}

/// Opens the settings page.
pub fn open_settings(app: &mut VisioApp) {
    app.assistant.draft = Some(app.ui.prefs.assistant.clone());
    app.assistant.key_input.clear();
}

fn provider_of(p: &AssistantPrefs) -> &'static providers::Provider {
    providers::provider(&p.provider).unwrap_or(&providers::PROVIDERS[0])
}

/// Whether a question can be sent: a local or custom server, or one with a key.
fn ready(p: &AssistantPrefs) -> bool {
    let prov = provider_of(p);
    prov.local || prov.id == "custom" || keys::get(prov).is_some()
}

/// An error of the provider or the network as the person can act on it.
fn friendly_error(e: &str) -> String {
    let low = e.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    if has(&["http 401", "http 403"]) {
        l("The provider did not accept the key. Check it in Settings.", "El proveedor no aceptó la clave. Revísela en Ajustes.").into()
    } else if has(&["http 404"]) {
        l(
            "The provider does not know that model or address. Check them in Settings.",
            "El proveedor no conoce ese modelo o esa dirección. Revíselos en Ajustes.",
        )
        .into()
    } else if has(&["http 402", "insufficient", "billing"]) {
        l("The account has no credit left with the provider.", "La cuenta no tiene saldo con el proveedor.").into()
    } else if has(&["429", "rate limit"]) {
        l(
            "The provider's limit was reached. Wait a moment and press Continue.",
            "Se alcanzó el límite del proveedor. Espere un momento y pulse Continuar.",
        )
        .into()
    } else if has(&["http 5", "overloaded"]) {
        l("The provider is having problems. Try again in a while.", "El proveedor tiene problemas. Inténtelo de nuevo en un rato.").into()
    } else if has(&["connection", "refused", "dns", "timeout", "timed out", "host", "io:", "os error"]) {
        l(
            "The provider could not be reached. Check the internet connection, or that the local server is running.",
            "No se pudo conectar con el proveedor. Compruebe la conexión a internet o que el servidor local esté en marcha.",
        )
        .into()
    } else if has(&["token budget"]) {
        l(
            "The token limit for one question was reached. You can raise it in Settings.",
            "Se alcanzó el límite de tokens por pregunta. Puede subirlo en Ajustes.",
        )
        .into()
    } else {
        format!("{} {}", l("The assistant could not answer:", "El asistente no pudo responder:"), e.chars().take(240).collect::<String>())
    }
}

/// What a tool did, in words.
fn tool_text(name: &str) -> String {
    let (en, es) = match name {
        "diagram_summary" => ("Looked at the drawing", "Miró el dibujo"),
        "query_shapes" | "get_shape" => ("Looked up shapes", "Consultó formas"),
        "graph_view" => ("Read the connections", "Leyó las conexiones"),
        "validate" => ("Checked the diagram", "Comprobó el diagrama"),
        "list_commands" => ("Looked up what it can do", "Consultó qué puede hacer"),
        "view_region" => ("Looked at a picture of the page", "Vio una imagen de la página"),
        "add_comment" => ("Left a comment", "Dejó un comentario"),
        "propose_graph" => ("Drew a diagram", "Dibujó un diagrama"),
        "propose_changes" => ("Prepared changes", "Preparó cambios"),
        "import_as_code" => ("Drew the diagram from code", "Dibujó el diagrama desde código"),
        "layout" => ("Arranged the shapes", "Ordenó las formas"),
        "cluster_notes" => ("Grouped the notes", "Agrupó las notas"),
        "run_command" => ("Ran a command", "Ejecutó un comando"),
        other => return other.replace('_', " "),
    };
    l(en, es).into()
}

/// An answer without Markdown marks; a tool call that a local model wrote as text is left out.
fn plain(text: &str) -> String {
    let text = text.split("{\"tool\"").next().unwrap_or(text);
    text.lines()
        .map(|line| {
            let body = line.trim_start();
            let pad = line.get(..line.len() - body.len()).unwrap_or("");
            let body = body.trim_start_matches("### ").trim_start_matches("## ").trim_start_matches("# ");
            let body = match body.strip_prefix("- ").or_else(|| body.strip_prefix("* ")) {
                Some(b) => format!("• {b}"),
                None => body.to_string(),
            };
            format!("{pad}{}", body.replace("**", "").replace('`', ""))
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn start(app: &mut VisioApp, prompt: String) {
    let p = app.ui.prefs.assistant.clone();
    let prov = provider_of(&p);
    app.assistant.items.push(Item::User(prompt.clone()));
    app.assistant.resumable = false;
    if !ready(&p) {
        app.assistant.error = Some(format!(
            "{} {}. {}",
            l("There is no key for", "Falta la clave de"),
            prov.name,
            l("Add it in Settings, or choose a local model.", "Añádala en Ajustes o elija un modelo local.")
        ));
        return;
    }
    let settings = visiocraft_ai::Settings {
        provider: prov.id.to_string(),
        model: p.model.trim().to_string(),
        base_url: Some(p.base_url.trim().to_string()).filter(|b| prov.id == "custom" && !b.is_empty()),
        key: keys::get(prov),
        mode: mode_info(&p.mode).mode,
        max_steps: p.max_steps,
        budget_tokens: p.budget_tokens,
        vision: p.vision,
        stream: p.stream,
        text_tools: prov.local,
        language: crate::i18n::language().to_string(),
        ..visiocraft_ai::Settings::default()
    };
    crate::canvas::commit_editing(app);
    let st = &mut app.assistant;
    let doc = app.session.doc.clone();
    let page = app.session.page;
    let selection = app.session.selection.clone();
    let earlier = st.agent.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop2 = stop.clone();
    st.busy = true;
    st.error = None;
    st.started_at = app.session.journal.len();
    st.rx = Some(rx);
    st.stop = Some(stop);
    std::thread::spawn(move || {
        let mut s = visiocraft_engine::Session::with_document(doc);
        s.page = page;
        s.selection = selection;
        s.journal.clear();
        let ctx = visiocraft_ai::agent::context(&mut s);
        let mut agent = match earlier {
            Some(mut a) => {
                a.follow_up(settings, &ctx, &prompt);
                a
            }
            None => visiocraft_ai::Agent::new(settings, &ctx, &prompt),
        };
        let mut t = visiocraft_ai::transport::Ureq::default();
        let tx2 = tx.clone();
        let outcome = visiocraft_ai::run(
            &mut s,
            &mut agent,
            &mut t,
            &mut |e| {
                let _ = tx2.send(Msg::Event(e));
            },
            &|| stop2.load(std::sync::atomic::Ordering::Relaxed),
        );
        let _ = tx.send(Msg::Done { outcome, ops: s.journal.clone(), branch: s.branch.take().map(Box::new), agent: Box::new(agent) });
    });
}

#[cfg(target_arch = "wasm32")]
fn start(app: &mut VisioApp, prompt: String) {
    app.assistant.items.push(Item::User(prompt));
    app.assistant.error = Some(
        l(
            "In the browser the assistant is not available; use the desktop app.",
            "En el navegador el asistente no está disponible; use la aplicación de escritorio.",
        )
        .into(),
    );
}

/// Stops now: whatever the worker still sends is ignored and the drawing is left as it was.
fn stop(app: &mut VisioApp) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(s) = app.assistant.stop.take() {
            s.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        app.assistant.rx = None;
    }
    if app.assistant.busy {
        app.assistant.busy = false;
        app.assistant.items.push(Item::Note(l("Stopped.", "Detenido.").into()));
    }
}

fn new_chat(app: &mut VisioApp) {
    stop(app);
    let st = &mut app.assistant;
    st.items.clear();
    st.error = None;
    st.resumable = false;
    st.usage = (0, 0);
    st.focus_input = true;
    #[cfg(not(target_arch = "wasm32"))]
    {
        st.agent = None;
    }
}

/// Receives the worker's events; applies its result.
#[cfg(not(target_arch = "wasm32"))]
pub fn poll(app: &mut VisioApp, ctx: &egui::Context) {
    // `ai.run` from the ribbon, the control channel or MCP.
    if app.assistant.rx.is_none()
        && let Some((prompt, mode)) = app.session.ai_request.take()
    {
        app.ui.prefs.assistant.mode = match mode.as_str() {
            "ask" => "ask",
            "agent" => "edit",
            _ => "propose",
        }
        .into();
        start(app, prompt);
    }
    let Some(rx) = app.assistant.rx.take() else { return };
    let mut done = false;
    loop {
        match rx.try_recv() {
            Ok(Msg::Event(e)) => event(&mut app.assistant, e),
            Ok(Msg::Done { outcome, ops, branch, agent }) => {
                done = true;
                finish(app, outcome, ops, branch.map(|b| *b), *agent);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // The worker died without an answer: never leave the chat waiting.
                if !done {
                    done = true;
                    app.assistant.busy = false;
                    app.assistant.error = Some(friendly_error("the worker ended without an answer"));
                }
                break;
            }
        }
    }
    if !done {
        app.assistant.rx = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
    }
}

#[cfg(target_arch = "wasm32")]
pub fn poll(_app: &mut VisioApp, _ctx: &egui::Context) {}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn event(st: &mut State, e: visiocraft_ai::Event) {
    match e {
        visiocraft_ai::Event::Text(t) => match st.items.last_mut() {
            Some(Item::Bot(text)) => text.push_str(&t),
            _ => st.items.push(Item::Bot(t)),
        },
        visiocraft_ai::Event::Tool { name, ok, .. } => {
            let step = Item::Tool { ok, text: tool_text(&name) };
            if st.items.last() != Some(&step) {
                st.items.push(step);
            }
        }
        visiocraft_ai::Event::Waiting(s) => {
            st.items.push(Item::Note(format!("{} {s:.0} s", l("The provider asks to wait", "El proveedor pide esperar"))))
        }
        visiocraft_ai::Event::Usage { input, output, .. } => {
            st.usage = (st.usage.0.saturating_add(input), st.usage.1.saturating_add(output));
        }
        visiocraft_ai::Event::Error(e) => st.items.push(Item::Note(friendly_error(&e))),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn finish(
    app: &mut VisioApp,
    outcome: Result<visiocraft_ai::Outcome, String>,
    ops: Vec<visiocraft_engine::Op>,
    branch: Option<visiocraft_engine::Branch>,
    agent: visiocraft_ai::Agent,
) {
    app.assistant.busy = false;
    app.assistant.agent = Some(agent);
    match outcome {
        Ok(visiocraft_ai::Outcome::Resumable(e)) => {
            app.assistant.error = Some(friendly_error(&e));
            app.assistant.resumable = true;
        }
        Ok(_) => {}
        Err(e) => app.assistant.error = Some(friendly_error(&e)),
    }
    if ops.is_empty() && branch.is_none() {
        return;
    }
    if app.session.journal.len() != app.assistant.started_at {
        app.assistant.error = Some(
            l(
                "The drawing changed while the assistant was working, so its changes were not used. Ask again.",
                "El dibujo cambió mientras el asistente trabajaba y sus cambios no se usaron. Vuelva a pedirlo.",
            )
            .into(),
        );
        return;
    }
    if !ops.is_empty() {
        // Edit (and Comment) mode: apply as one undo step.
        let base = app.session.doc.clone();
        let mut preview = base.clone();
        let _ = visiocraft_engine::visiocraft_collab_replay(&mut preview, &ops);
        app.session.branch = Some(visiocraft_engine::Branch { label: "Asistente".into(), base, ops, preview });
        if app.run("ai.apply", json!({})).is_ok() {
            app.assistant.items.push(Item::Note(l("Changes applied. Ctrl+Z takes them back.", "Cambios aplicados. Ctrl+Z los revierte.").into()));
        }
    }
    if let Some(mut b) = branch {
        b.base = app.session.doc.clone();
        app.session.branch = Some(b);
    }
}

/// The pane.
pub fn pane(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    header(app, ui, &t);
    if app.assistant.draft.is_some() {
        settings(app, ui, &t);
        return;
    }
    egui::Panel::bottom("assistant-composer")
        .show_separator_line(false)
        .resizable(false)
        .frame(egui::Frame::NONE)
        .show(ui, |ui| composer(app, ui, &t));
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if app.assistant.items.is_empty() {
                welcome(app, ui, &t);
            } else {
                conversation(app, ui, &t);
            }
            proposal(app, ui, &t);
            if let Some(e) = app.assistant.error.clone() {
                error_card(app, ui, &t, &e);
            }
            ui.add_space(4.0);
        });
    });
}

fn header(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
        icons::paint(ui.painter(), r.shrink(2.0), "assistant", t.icon, t.accent);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(egui::RichText::new(l("Assistant", "Asistente")).size(14.0).strong());
            let p = &app.ui.prefs.assistant;
            let prov = provider_of(p);
            let model = if p.model.trim().is_empty() { prov.default_model } else { p.model.trim() };
            ui.set_max_width((ui.available_width() - 92.0).max(40.0));
            ui.add(egui::Label::new(egui::RichText::new(format!("{} · {model}", prov.name)).size(11.0).color(t.text_dim)).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            if icon_button(ui, "close", l("Close", "Cerrar"), "", 26.0, false).clicked() {
                app.ui.pane = None;
                app.assistant.draft = None;
            }
            let open = app.assistant.draft.is_some();
            let about = l("Provider, model, key and limits.", "Proveedor, modelo, clave y límites.");
            if icon_button(ui, "options", l("Settings", "Ajustes"), about, 26.0, open).clicked() {
                if open {
                    app.assistant.draft = None;
                } else {
                    open_settings(app);
                }
            }
            let about = l("Forgets this conversation and starts another.", "Olvida esta conversación y empieza otra.");
            if icon_button(ui, "newChat", l("New chat", "Conversación nueva"), about, 26.0, false).clicked() {
                new_chat(app);
            }
        });
    });
    ui.separator();
}

fn welcome(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(l("What do we draw?", "¿Qué dibujamos?")).size(18.0).strong());
    ui.label(
        egui::RichText::new(l("Describe a diagram or ask about this one.", "Describa un diagrama o pregunte por el que tiene abierto."))
            .color(t.text_dim),
    );
    if !ready(&app.ui.prefs.assistant) {
        egui::Frame::NONE.fill(t.hover).corner_radius(8).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(l("Set up a provider to begin", "Configure un proveedor para empezar")).strong());
            ui.label(l(
                "Use your own key, or a model on this computer: then nothing leaves it.",
                "Use su propia clave o un modelo en este equipo: así nada sale de él.",
            ));
            if ui.button(l("Open settings", "Abrir ajustes")).clicked() {
                open_settings(app);
            }
        });
    }
    ui.spacing_mut().item_spacing.y = 6.0;
    for (icon, en, es, prompt_en, prompt_es) in SUGGESTIONS {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
        ui.painter().rect_filled(r, 8.0, if resp.hovered() { t.hover } else { t.ribbon });
        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        icons::paint(ui.painter(), Rect::from_center_size(egui::pos2(r.min.x + 21.0, r.center().y), vec2(18.0, 18.0)), icon, t.icon, t.accent);
        let name = l(en, es);
        let painter = ui.painter_at(r.shrink(2.0));
        painter.text(egui::pos2(r.min.x + 40.0, r.center().y), egui::Align2::LEFT_CENTER, name, crate::theme::regular(12.5), t.text);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if resp.clicked() {
            app.assistant.input = l(prompt_en, prompt_es).to_string();
            app.assistant.focus_input = true;
        }
    }
}

fn conversation(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let wide = ui.available_width();
    let last = app.assistant.items.len().saturating_sub(1);
    for (i, item) in app.assistant.items.iter().enumerate() {
        match item {
            Item::User(text) => {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.set_max_width(wide * 0.86);
                    egui::Frame::NONE
                        .fill(t.accent)
                        .corner_radius(CornerRadius { nw: 12, ne: 12, sw: 12, se: 3 })
                        .inner_margin(egui::Margin::symmetric(11, 7))
                        .show(ui, |ui| {
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                ui.add(egui::Label::new(egui::RichText::new(text).size(13.0).color(t.on_accent)).wrap());
                            });
                        });
                });
            }
            Item::Bot(text) => {
                let shown = plain(text);
                if shown.is_empty() {
                    continue;
                }
                egui::Frame::NONE
                    .fill(t.ribbon)
                    .stroke(Stroke::new(1.0, t.border))
                    .corner_radius(CornerRadius { nw: 3, ne: 12, sw: 12, se: 12 })
                    .inner_margin(egui::Margin::symmetric(11, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(wide * 0.94);
                        ui.add(egui::Label::new(egui::RichText::new(&shown).size(13.0).color(t.text)).wrap().selectable(true));
                    });
                if !(app.assistant.busy && i == last) {
                    let about = l("Copies this answer.", "Copia esta respuesta.");
                    if icon_button(ui, "copy", l("Copy", "Copiar"), about, 22.0, false).clicked() {
                        ui.ctx().copy_text(shown);
                    }
                }
            }
            Item::Tool { ok, text } => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    let ink = if *ok { t.green } else { t.red };
                    icons::paint(ui.painter(), r, if *ok { "check" } else { "close" }, ink, ink);
                    let text = if *ok { text.clone() } else { format!("{text} ({})", l("it did not work", "no funcionó")) };
                    ui.label(egui::RichText::new(text).size(11.5).color(t.text_dim));
                });
            }
            Item::Note(text) => {
                ui.add(egui::Label::new(egui::RichText::new(text).size(11.5).color(t.text_dim)).wrap());
            }
        }
    }
    if app.assistant.busy {
        // Three dots that breathe while it thinks.
        let (r, _) = ui.allocate_exact_size(vec2(44.0, 18.0), Sense::hover());
        let time = ui.input(|i| i.time) as f32;
        for k in 0..3 {
            let a = ((time * 4.0 - k as f32 * 0.9).sin() + 1.0) / 2.0;
            let c = t.accent.gamma_multiply(0.3 + 0.7 * a);
            ui.painter().circle_filled(egui::pos2(r.min.x + 9.0 + k as f32 * 11.0, r.center().y), 3.5, c);
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    }
}

fn accent_button(ui: &mut Ui, t: &Tokens, text: &str) -> bool {
    ui.add(egui::Button::new(egui::RichText::new(text).color(t.on_accent)).fill(t.accent)).clicked()
}

/// What the proposal changes, with Apply and Discard; the canvas shows it outlined.
fn proposal(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    if app.session.branch.is_none() || app.assistant.busy {
        return;
    }
    let d = app.session.run("ai.preview", &json!({})).unwrap_or_default();
    let n = |k: &str| d.get(k).and_then(serde_json::Value::as_array).map(Vec::len).unwrap_or(0);
    let mut act = None;
    egui::Frame::NONE.fill(t.ribbon).stroke(Stroke::new(1.5, t.accent)).corner_radius(8).inner_margin(10).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(l("Proposed changes", "Cambios propuestos")).strong());
        ui.horizontal_wrapped(|ui| {
            for (k, en, es, c) in
                [("added", "new", "nuevas", t.green), ("changed", "changed", "cambiadas", t.accent_text), ("removed", "removed", "quitadas", t.red)]
            {
                if n(k) > 0 {
                    ui.colored_label(c, format!("{} {}", n(k), l(en, es)));
                }
            }
        });
        ui.label(egui::RichText::new(l("They are outlined on the page.", "Están marcados en la página.")).size(11.5).color(t.text_dim));
        ui.horizontal(|ui| {
            if accent_button(ui, t, l("Apply", "Aplicar")) {
                act = Some("ai.apply");
            }
            if ui.button(l("Discard", "Descartar")).clicked() {
                act = Some("ai.discard");
            }
        });
    });
    if let Some(cmd) = act {
        let note = match app.run(cmd, json!({})) {
            Ok(_) if cmd == "ai.apply" => l("Changes applied. Ctrl+Z takes them back.", "Cambios aplicados. Ctrl+Z los revierte.").to_string(),
            Ok(_) => l("Changes discarded.", "Cambios descartados.").to_string(),
            Err(e) => crate::messages::shown(&e),
        };
        app.assistant.items.push(Item::Note(note));
    }
}

fn error_card(app: &mut VisioApp, ui: &mut Ui, t: &Tokens, e: &str) {
    egui::Frame::NONE.stroke(Stroke::new(1.0, t.red)).corner_radius(8).inner_margin(10).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(e).wrap());
        ui.horizontal(|ui| {
            if app.assistant.resumable && ui.button(l("Continue", "Continuar")).clicked() {
                start(app, l("Go on.", "Continúa.").to_string());
            }
            if ui.button(l("Settings", "Ajustes")).clicked() {
                open_settings(app);
            }
            if ui.button(l("Hide", "Ocultar")).clicked() {
                app.assistant.error = None;
            }
        });
    });
}

fn composer(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let id = egui::Id::unique("assistant-input");
    let mut send = false;
    if ui.memory(|m| m.has_focus(id)) && !ui.input(|i| i.modifiers.shift) {
        // Enter sends; Shift+Enter starts a line.
        send = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    ui.add_space(4.0);
    let focused = ui.memory(|m| m.has_focus(id));
    let edge = if focused { t.accent } else { t.border };
    egui::Frame::NONE.fill(t.ribbon).stroke(Stroke::new(1.0, edge)).corner_radius(12).inner_margin(8).show(ui, |ui| {
        egui::ScrollArea::vertical().max_height(130.0).id_salt("assistant-input-scroll").show(ui, |ui| {
            let hint = l("Ask for a diagram or a change…", "Pida un diagrama o un cambio…");
            let edit = egui::TextEdit::multiline(&mut app.assistant.input).id(id).hint_text(hint).desired_rows(2).desired_width(f32::INFINITY);
            let resp = ui.add(edit.frame(egui::Frame::NONE));
            if std::mem::take(&mut app.assistant.focus_input) {
                resp.request_focus();
            }
        });
        ui.horizontal(|ui| {
            mode_menu(app, ui, t);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let busy = app.assistant.busy;
                let on = busy || !app.assistant.input.trim().is_empty();
                let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                let fill = if !on {
                    t.border
                } else if resp.hovered() {
                    t.accent_text
                } else {
                    t.accent
                };
                ui.painter().circle_filled(r.center(), 15.0, fill);
                if busy {
                    ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(10.0, 10.0)), 2.0, t.on_accent);
                } else {
                    let c = r.center();
                    let pen = Stroke::new(2.0, t.on_accent);
                    ui.painter().line_segment([c + vec2(0.0, 6.0), c - vec2(0.0, 6.0)], pen);
                    ui.painter().line_segment([c - vec2(5.0, 1.0), c - vec2(0.0, 6.0)], pen);
                    ui.painter().line_segment([c + vec2(5.0, -1.0), c - vec2(0.0, 6.0)], pen);
                }
                let name = if busy { l("Stop", "Detener") } else { l("Send (Enter)", "Enviar (Intro)") };
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, name));
                if resp.on_hover_text(name).clicked() {
                    if busy {
                        stop(app);
                    } else {
                        send = true;
                    }
                }
            });
        });
    });
    if send && !app.assistant.busy && !app.assistant.input.trim().is_empty() {
        let prompt = std::mem::take(&mut app.assistant.input).trim().to_string();
        app.assistant.focus_input = true;
        start(app, prompt);
    }
    let note = l("The assistant can make mistakes. Check what it draws.", "El asistente puede equivocarse. Revise lo que dibuja.");
    ui.vertical_centered(|ui| ui.label(egui::RichText::new(note).size(10.5).color(t.text_dim)));
}

/// The chip that says what the assistant may do, with a menu that explains each choice.
fn mode_menu(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let now = mode_info(&app.ui.prefs.assistant.mode);
    let text = egui::RichText::new(l(now.en, now.es)).size(12.0);
    let resp = ui.add(egui::Button::new(text).corner_radius(10).fill(t.hover)).on_hover_text(l(now.about_en, now.about_es));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_width(270.0);
        for m in &MODES {
            let r = egui::Frame::NONE.fill(if m.id == now.id { t.checked } else { Color32::TRANSPARENT }).corner_radius(4).inner_margin(6).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(l(m.en, m.es)).strong());
                    ui.add(egui::Label::new(egui::RichText::new(l(m.about_en, m.about_es)).size(11.5)).wrap());
                },
            );
            if ui.interact(r.response.rect, ui.scope_id().with(m.id), Sense::click()).clicked() {
                app.ui.prefs.assistant.mode = m.id.into();
                ui.close();
            }
        }
    });
}

fn settings(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let Some(mut d) = app.assistant.draft.take() else { return };
    let mut keep = true;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(egui::RichText::new(l("Assistant settings", "Ajustes del asistente")).size(15.0).strong());
        ui.label(l("Provider", "Proveedor"));
        let prov = provider_of(&d);
        egui::ComboBox::from_id_salt("assistant-provider").width(ui.available_width() - 8.0).selected_text(prov.name).show_ui(ui, |ui| {
            for p in providers::PROVIDERS {
                if ui.selectable_label(d.provider == p.id, p.name).clicked() && d.provider != p.id {
                    d.provider = p.id.to_string();
                    d.model.clear();
                    app.assistant.key_input.clear();
                }
            }
        });
        let prov = provider_of(&d);
        ui.label(l("Model", "Modelo"));
        ui.add(egui::TextEdit::singleline(&mut d.model).hint_text(prov.default_model).desired_width(f32::INFINITY));
        if prov.id == "custom" {
            ui.label(l("Address", "Dirección"));
            ui.add(egui::TextEdit::singleline(&mut d.base_url).hint_text(prov.base_url).desired_width(f32::INFINITY));
        }
        if prov.local {
            ui.colored_label(t.green, l("Runs on this computer: nothing leaves it.", "Funciona en este equipo: nada sale de él."));
        } else {
            ui.label(l("Key", "Clave"));
            let saved = keys::get(prov);
            let hint = saved.as_deref().map(keys::masked).unwrap_or_else(|| l("Paste the key here", "Pegue aquí la clave").into());
            ui.add(egui::TextEdit::singleline(&mut app.assistant.key_input).password(true).hint_text(hint).desired_width(f32::INFINITY));
            let note = l(
                "It is kept only on this computer. What you ask and the drawing's texts are sent to the provider.",
                "Se guarda solo en este equipo. Lo que pregunte y los textos del dibujo se envían al proveedor.",
            );
            ui.add(egui::Label::new(egui::RichText::new(note).size(11.0).color(t.text_dim)).wrap());
            if saved.is_some() && ui.small_button(l("Forget the key", "Olvidar la clave")).clicked() {
                store_key(app, prov.id, "");
            }
        }
        ui.separator();
        ui.label(egui::RichText::new(l("What it may do", "Qué puede hacer")).strong());
        for m in &MODES {
            ui.radio_value(&mut d.mode, m.id.into(), l(m.en, m.es));
            ui.indent(m.id, |ui| ui.add(egui::Label::new(egui::RichText::new(l(m.about_en, m.about_es)).size(11.0).color(t.text_dim)).wrap()));
        }
        ui.separator();
        ui.checkbox(&mut d.stream, l("Show the answer as it is written", "Mostrar la respuesta mientras se escribe"));
        ui.checkbox(&mut d.vision, l("Let it see pictures of the page (costs more)", "Permitir que vea imágenes de la página (cuesta más)"));
        ui.horizontal(|ui| {
            ui.label(l("Steps per question", "Pasos por pregunta"));
            ui.add(egui::DragValue::new(&mut d.max_steps).range(1..=200));
        });
        ui.horizontal(|ui| {
            ui.label(l("Tokens per question", "Tokens por pregunta"));
            ui.add(egui::DragValue::new(&mut d.budget_tokens).range(1_000..=50_000_000).speed(1000));
        });
        let (i, o) = app.assistant.usage;
        let used = format!("{}: {i} + {o}", l("Tokens in this chat (sent + received)", "Tokens de esta conversación (enviados + recibidos)"));
        ui.add(egui::Label::new(egui::RichText::new(used).size(11.0).color(t.text_dim)).wrap());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if accent_button(ui, t, l("Save", "Guardar")) {
                keep = false;
                let key = std::mem::take(&mut app.assistant.key_input);
                if !key.trim().is_empty() {
                    store_key(app, prov.id, &key);
                }
                app.ui.prefs.assistant = d.clone();
                app.ui.prefs = app.ui.prefs.clone().sanitized();
                app.assistant.error = None;
                app.assistant.focus_input = true;
            }
            if ui.button(l("Cancel", "Cancelar")).clicked() {
                keep = false;
                app.assistant.key_input.clear();
            }
        });
    });
    if keep {
        app.assistant.draft = Some(d);
    }
}

fn store_key(app: &mut VisioApp, provider: &str, key: &str) {
    if let Err(e) = keys::set(provider, key) {
        app.assistant.error = Some(format!("{} {e}", l("The key could not be saved:", "No se pudo guardar la clave:")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_say_what_to_do() {
        assert!(friendly_error("HTTP 401: {\"error\":\"x\"}").contains("Ajustes"));
        assert!(friendly_error("rate limited (429) after retries").contains("Continuar"));
        assert!(friendly_error("io: Connection refused").contains("servidor local"));
        assert!(friendly_error("something odd").contains("something odd"));
    }

    #[test]
    fn answers_lose_their_markdown_and_raw_tool_calls() {
        assert_eq!(plain("## Listo\n- **Uno**\n  - `dos`"), "Listo\n• Uno\n  • dos");
        assert_eq!(plain("Voy a mirar.\n{\"tool\": \"validate\", \"arguments\": {}}"), "Voy a mirar.");
    }

    #[test]
    fn events_become_one_bubble_and_steps_in_words() {
        let mut st = State::default();
        for e in [
            visiocraft_ai::Event::Text("Ho".into()),
            visiocraft_ai::Event::Text("la".into()),
            visiocraft_ai::Event::Tool { name: "validate".into(), ok: true, summary: String::new() },
            visiocraft_ai::Event::Tool { name: "validate".into(), ok: true, summary: String::new() },
            visiocraft_ai::Event::Usage { input: 5, output: 2, cost: 0.0 },
            visiocraft_ai::Event::Usage { input: 5, output: 2, cost: 0.0 },
        ] {
            event(&mut st, e);
        }
        assert_eq!(st.items, vec![Item::Bot("Hola".into()), Item::Tool { ok: true, text: "Comprobó el diagrama".into() }]);
        assert_eq!(st.usage, (10, 4), "the whole conversation's");
    }

    /// `ai.run` asks once: the question used to appear twice.
    #[test]
    fn a_requested_question_appears_once() {
        let mut app = VisioApp::default();
        // A custom server that does not exist: nothing leaves the machine and no key is needed.
        app.ui.prefs.assistant.provider = "custom".into();
        app.ui.prefs.assistant.base_url = "http://127.0.0.1:9/v1".into();
        app.session.ai_request = Some(("Hola".into(), "ask".into()));
        let ctx = egui::Context::default();
        for _ in 0..600 {
            poll(&mut app, &ctx);
            if !app.assistant.busy {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let asked = app.assistant.items.iter().filter(|i| matches!(i, Item::User(_))).count();
        assert_eq!(asked, 1);
        assert!(!app.assistant.busy && app.assistant.error.is_some(), "an unreachable server ends in an error, not in waiting");
        new_chat(&mut app);
        assert!(app.assistant.items.is_empty() && app.assistant.error.is_none());
    }
}
