//! The assistant pane: provider, model and key (kept locally, shown masked), mode, quick
//! actions, a transcript with every tool step, usage and cost, Stop / Continue, and the preview's
//! Apply / Discard. The agent runs on a worker thread with a copy of the drawing; what it changes
//! comes back as a proposal branch (or, in Edit mode, is applied as one undo step).

use egui::Ui;
use serde_json::json;
use visiocraft_ai::{Mode, keys, providers};

use crate::VisioApp;
use crate::i18n::tl;
use crate::theme::Tokens;

/// Quick actions (prompt templates).
pub const QUICK: &[(&str, &str)] = &[
    ("Diagrama desde texto", "Crea un diagrama a partir de esta descripción: "),
    ("Desde notas de reunión", "Convierte estas notas de reunión en un flujograma: "),
    ("Flujograma de un proceso", "Haz un flujograma de este proceso: "),
    ("BPMN desde descripción", "Modela este proceso en BPMN: "),
    ("ER desde SQL", "Crea el diagrama ER de este SQL: "),
    ("Organigrama desde CSV", "Crea el organigrama de este CSV: "),
    ("Agrupar y resumir notas", "Agrupa las notas adhesivas por tema y resume cada grupo."),
    ("Pizarra a diagrama", "Convierte la pizarra en un diagrama ordenado."),
    ("Ordenar con diseño automático", "Ordena el diagrama con el diseño automático más adecuado."),
    ("Comprobar el diagrama", "Comprueba el diagrama y corrige los problemas."),
    ("Explicar el diagrama", "Explica qué representa este diagrama."),
    ("Traducir textos", "Traduce todos los textos al inglés."),
];

/// What the worker sends back.
#[cfg(not(target_arch = "wasm32"))]
enum Msg {
    Event(visiocraft_ai::Event),
    Done { outcome: Result<visiocraft_ai::Outcome, String>, ops: Vec<visiocraft_engine::Op>, branch: Option<Box<visiocraft_engine::Branch>> },
}

/// The pane's live state.
#[derive(Default)]
pub struct State {
    pub provider: String,
    pub model: String,
    pub key_input: String,
    pub mode: usize,
    pub vision: bool,
    pub input: String,
    pub transcript: Vec<(String, String)>,
    pub usage: (u64, u64, f64),
    pub busy: bool,
    pub last_error: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    rx: Option<std::sync::mpsc::Receiver<Msg>>,
    #[cfg(not(target_arch = "wasm32"))]
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    started_at: usize,
    last_prompt: String,
}

const MODES: [(&str, Mode); 4] = [("Preguntar", Mode::Ask), ("Comentar", Mode::Comment), ("Proponer", Mode::Propose), ("Editar", Mode::Edit)];

#[cfg(not(target_arch = "wasm32"))]
fn start(app: &mut VisioApp, prompt: String) {
    let st = &mut app.assistant;
    let p = providers::provider(&st.provider).unwrap_or(&providers::PROVIDERS[0]);
    let key = keys::get(p);
    if key.is_none() && !p.local {
        st.last_error = Some(format!("Falta la clave de {} (o usa un modelo local)", p.name));
        return;
    }
    let settings = visiocraft_ai::Settings {
        provider: p.id.to_string(),
        model: st.model.clone(),
        key,
        mode: MODES.get(st.mode).map(|m| m.1).unwrap_or(Mode::Propose),
        vision: st.vision,
        text_tools: p.local,
        language: crate::i18n::language().to_string(),
        ..visiocraft_ai::Settings::default()
    };
    let doc = app.session.doc.clone();
    let page = app.session.page;
    let selection = app.session.selection.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop2 = stop.clone();
    st.transcript.push(("Tú".into(), prompt.clone()));
    st.last_prompt = prompt.clone();
    st.busy = true;
    st.last_error = None;
    st.started_at = app.session.journal.len();
    st.rx = Some(rx);
    st.stop = Some(stop);
    std::thread::spawn(move || {
        let mut s = visiocraft_engine::Session::with_document(doc);
        s.page = page;
        s.selection = selection;
        s.journal.clear();
        let ctx = visiocraft_ai::agent::context(&mut s);
        let mut agent = visiocraft_ai::Agent::new(settings, &ctx, &prompt);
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
        let _ = tx.send(Msg::Done { outcome, ops: s.journal.clone(), branch: s.branch.take().map(Box::new) });
    });
}

/// Receives the worker's events; applies its result.
#[cfg(not(target_arch = "wasm32"))]
pub fn poll(app: &mut VisioApp, ctx: &egui::Context) {
    // `ai.run` from the ribbon, the control channel or MCP.
    if let Some((prompt, mode)) = app.session.ai_request.take()
        && app.assistant.rx.is_none()
    {
        app.assistant.mode = match mode.as_str() {
            "ask" => 0,
            "agent" => 3,
            _ => 2,
        };
        app.assistant.transcript.push(("Tú".into(), prompt.clone()));
        start(app, prompt);
    }
    let Some(rx) = app.assistant.rx.take() else { return };
    let mut done = false;
    while let Ok(m) = rx.try_recv() {
        match m {
            Msg::Event(visiocraft_ai::Event::Text(t)) => match app.assistant.transcript.last_mut() {
                Some((who, text)) if who == "Asistente" => text.push_str(&t),
                _ => app.assistant.transcript.push(("Asistente".into(), t)),
            },
            Msg::Event(visiocraft_ai::Event::Tool { name, ok, summary }) => {
                app.assistant.transcript.push((if ok { "·".into() } else { "!".into() }, format!("{name}: {summary}")))
            }
            Msg::Event(visiocraft_ai::Event::Waiting(s)) => {
                app.assistant.transcript.push(("·".into(), format!("Límite de cuota: esperando {s:.0} s")))
            }
            Msg::Event(visiocraft_ai::Event::Usage { input, output, cost }) => app.assistant.usage = (input, output, cost),
            Msg::Event(visiocraft_ai::Event::Error(e)) => app.assistant.transcript.push(("!".into(), e)),
            Msg::Done { outcome, ops, branch } => {
                done = true;
                app.assistant.busy = false;
                match outcome {
                    Ok(visiocraft_ai::Outcome::Resumable(e)) => app.assistant.last_error = Some(format!("{e} — pulsa Continuar")),
                    Ok(_) => {}
                    Err(e) => app.assistant.last_error = Some(e),
                }
                if app.session.journal.len() != app.assistant.started_at {
                    app.assistant.last_error = Some("El dibujo cambió mientras el asistente trabajaba; su resultado se descartó.".into());
                    continue;
                }
                let base = app.session.doc.clone();
                if !ops.is_empty() {
                    // Edit (and Comment) mode: apply as one undo step.
                    let mut preview = base.clone();
                    let _ = visiocraft_engine::visiocraft_collab_replay(&mut preview, &ops);
                    app.session.branch = Some(visiocraft_engine::Branch { label: "Asistente".into(), base: base.clone(), ops, preview });
                    let _ = app.run("ai.apply", json!({}));
                }
                if let Some(mut b) = branch.map(|b| *b) {
                    b.base = app.session.doc.clone();
                    app.session.branch = Some(b);
                }
            }
        }
    }
    if !done {
        app.assistant.rx = Some(rx);
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

#[cfg(target_arch = "wasm32")]
pub fn poll(_app: &mut VisioApp, _ctx: &egui::Context) {}

/// The pane.
pub fn pane(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl("Assistant")).strong().size(14.0));
    if app.assistant.provider.is_empty() {
        app.assistant.provider = "openai".into();
        app.assistant.mode = 2;
    }
    egui::ComboBox::from_id_salt("provider").selected_text(providers::provider(&app.assistant.provider).map(|p| p.name).unwrap_or("")).show_ui(
        ui,
        |ui| {
            for p in providers::PROVIDERS {
                ui.selectable_value(&mut app.assistant.provider, p.id.to_string(), p.name);
            }
        },
    );
    let prov = providers::provider(&app.assistant.provider).unwrap_or(&providers::PROVIDERS[0]);
    ui.horizontal(|ui| {
        ui.label("Modelo");
        ui.add(egui::TextEdit::singleline(&mut app.assistant.model).hint_text(prov.default_model).desired_width(160.0));
    });
    if prov.local {
        ui.colored_label(t.green, "Modelo local: nada sale del equipo.");
    } else {
        ui.horizontal(|ui| {
            match keys::get(prov) {
                Some(k) => ui.label(format!("Clave: {}", keys::masked(&k))),
                None => ui.colored_label(t.red, "Sin clave"),
            };
            ui.add(egui::TextEdit::singleline(&mut app.assistant.key_input).password(true).hint_text("pegar clave").desired_width(110.0));
            if ui.small_button("Guardar").clicked() && !app.assistant.key_input.is_empty() {
                let k = std::mem::take(&mut app.assistant.key_input);
                if let Err(e) = keys::set(prov.id, &k) {
                    app.assistant.last_error = Some(e.to_string());
                }
            }
        });
    }
    ui.horizontal(|ui| {
        for (i, (name, _)) in MODES.iter().enumerate() {
            ui.selectable_value(&mut app.assistant.mode, i, *name);
        }
    });
    ui.checkbox(&mut app.assistant.vision, "Enviar imágenes de regiones (modelos con visión; aumenta el coste)");
    ui.separator();
    egui::ScrollArea::vertical().max_height(ui.available_height() - 190.0).stick_to_bottom(true).show(ui, |ui| {
        for (who, text) in &app.assistant.transcript {
            match who.as_str() {
                "·" => ui.label(egui::RichText::new(text).small().color(t.text_dim)),
                "!" => ui.label(egui::RichText::new(text).small().color(t.red)),
                _ => ui.label(egui::RichText::new(format!("{who}: {text}")).color(t.text)),
            };
        }
    });
    if let Some(e) = &app.assistant.last_error {
        ui.colored_label(t.red, e);
    }
    if app.session.branch.is_some() {
        let d = app.session.run("ai.preview", &json!({})).unwrap_or_default();
        ui.colored_label(
            t.accent_text,
            format!(
                "Propuesta: +{} −{} ~{}",
                d["added"].as_array().map(Vec::len).unwrap_or(0),
                d["removed"].as_array().map(Vec::len).unwrap_or(0),
                d["changed"].as_array().map(Vec::len).unwrap_or(0)
            ),
        );
        ui.horizontal(|ui| {
            if ui.button(tl("Apply")).clicked() {
                let _ = app.run("ai.apply", json!({}));
            }
            if ui.button(tl("Discard")).clicked() {
                let _ = app.run("ai.discard", json!({}));
            }
        });
    }
    let (i, o, c) = app.assistant.usage;
    ui.label(
        egui::RichText::new(format!("Tokens: {i} entrada · {o} salida{}", if c > 0.0 { format!(" · ${c:.4}") } else { String::new() }))
            .small()
            .color(t.text_dim),
    );
    egui::CollapsingHeader::new("Acciones rápidas").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, text) in QUICK {
                if ui.small_button(*name).clicked() {
                    app.assistant.input = text.to_string();
                }
            }
        });
    });
    ui.add(
        egui::TextEdit::multiline(&mut app.assistant.input).hint_text("Pide un diagrama o un cambio…").desired_rows(3).desired_width(f32::INFINITY),
    );
    ui.horizontal(|ui| {
        let busy = app.assistant.busy;
        if ui.add_enabled(!busy && !app.assistant.input.trim().is_empty(), egui::Button::new(tl("Send"))).clicked() {
            let prompt = std::mem::take(&mut app.assistant.input);
            #[cfg(not(target_arch = "wasm32"))]
            start(app, prompt);
            #[cfg(target_arch = "wasm32")]
            {
                let _ = prompt;
                app.assistant.last_error = Some("En el navegador, usa la app de escritorio o la CLI para el asistente.".into());
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if busy
            && ui.button(tl("Stop")).clicked()
            && let Some(s) = &app.assistant.stop
        {
            s.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if !busy && app.assistant.last_error.as_deref().is_some_and(|e| e.contains("Continuar")) && ui.button(tl("Continue")).clicked() {
            let p = format!("Continúa: {}", app.assistant.last_prompt);
            #[cfg(not(target_arch = "wasm32"))]
            start(app, p);
            #[cfg(target_arch = "wasm32")]
            let _ = p;
        }
        if busy {
            ui.spinner();
        }
    });
}
