//! The person's preferences (File › Options), the recent and pinned drawings and the
//! assistant's settings: one JSON file in the profile folder. Only the desktop app saves them
//! ([`crate::VisioApp::persist`]); tests, screenshots and the web build never touch the profile.
//! API keys are not here (see `visiocraft_ai::keys`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// At most this many recent and pinned drawings.
pub const MAX_RECENT: usize = 50;

/// What the Quick Access Toolbar can hold: command, icon, name.
pub const QAT_CHOICES: &[(&str, &str, &str, &str)] = &[
    ("file.new", "blankPage", "New", "Nuevo"),
    ("file.open", "open", "Open", "Abrir"),
    ("file.save", "save", "Save", "Guardar"),
    ("edit.undo", "undo", "Undo", "Deshacer"),
    ("edit.redo", "redo", "Redo", "Rehacer"),
    ("file.print", "print", "Print", "Imprimir"),
    ("file.export", "export", "Export", "Exportar"),
    ("ui.find", "find", "Find", "Buscar"),
    ("ui.zoomFit", "zoom", "Fit to window", "Ajustar a la ventana"),
    ("present.start", "present", "Present", "Presentar"),
];

/// The assistant's settings page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AssistantPrefs {
    pub provider: String,
    pub model: String,
    /// Address of the custom provider.
    pub base_url: String,
    /// `ask`, `comment`, `propose` or `edit`.
    pub mode: String,
    pub vision: bool,
    pub stream: bool,
    pub max_steps: usize,
    pub budget_tokens: u64,
}

impl Default for AssistantPrefs {
    fn default() -> Self {
        AssistantPrefs {
            provider: "openai".into(),
            model: String::new(),
            base_url: String::new(),
            mode: "propose".into(),
            vision: false,
            stream: true,
            max_steps: 24,
            budget_tokens: 600_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    /// `es` or `en`.
    pub language: String,
    /// `light`, `dark` or `system`.
    pub theme: String,
    /// The mandala of the title bar.
    pub ornament: bool,
    /// Hover cards say what a command does (else only its name and shortcut).
    pub tips: bool,
    /// The small formatting toolbar next to the selection.
    pub mini_toolbar: bool,
    /// The author of comments and votes.
    pub user_name: String,
    /// Open on File › Home when no drawing is given.
    pub start_on_home: bool,
    pub recent_count: usize,
    /// Save a drawing that has a file every this many minutes (0: never).
    pub autosave_minutes: u32,
    pub qat: Vec<String>,
    pub recent: Vec<String>,
    pub favorites: Vec<String>,
    pub assistant: AssistantPrefs,
    pub macros: Vec<crate::macros::Macro>,
    /// The rest of File › Options.
    pub settings: crate::settings::Settings,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            language: "es".into(),
            theme: "light".into(),
            ornament: true,
            tips: true,
            mini_toolbar: true,
            user_name: String::new(),
            start_on_home: true,
            recent_count: 10,
            autosave_minutes: 0,
            qat: vec!["file.save".into(), "edit.undo".into(), "edit.redo".into()],
            recent: Vec::new(),
            favorites: Vec::new(),
            assistant: AssistantPrefs::default(),
            macros: Vec::new(),
            settings: crate::settings::Settings::default(),
        }
    }
}

fn clean(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in list {
        if !p.trim().is_empty() && p.len() <= 4096 && !out.contains(&p) && out.len() < MAX_RECENT {
            out.push(p);
        }
    }
    out
}

impl Prefs {
    /// Values a hand-edited file may have wrong, back in range.
    pub fn sanitized(mut self) -> Prefs {
        if !matches!(self.language.as_str(), "es" | "en") {
            self.language = "es".into();
        }
        if !matches!(self.theme.as_str(), "light" | "dark" | "system") {
            self.theme = "light".into();
        }
        self.recent_count = self.recent_count.clamp(1, MAX_RECENT);
        self.autosave_minutes = self.autosave_minutes.min(120);
        self.user_name = self.user_name.chars().take(80).collect();
        self.recent = clean(self.recent);
        self.favorites = clean(self.favorites);
        self.qat = crate::settings::clean_bar(self.qat);
        self.settings = self.settings.sanitized();
        // The language chosen elsewhere goes first in the list of the options.
        if self.settings.display.first().is_none_or(|d| d != "system") {
            self.put_language_first();
        }
        self.macros.truncate(crate::macros::MOST_MACROS);
        for m in &mut self.macros {
            m.name = m.name.chars().take(80).collect();
            m.steps.truncate(crate::macros::MOST_STEPS);
        }
        let a = &mut self.assistant;
        a.max_steps = a.max_steps.clamp(1, 200);
        a.budget_tokens = a.budget_tokens.clamp(1_000, 50_000_000);
        if visiocraft_ai::providers::provider(&a.provider).is_none() {
            a.provider = AssistantPrefs::default().provider;
        }
        self
    }

    /// The person's initials: the ones written, or those of the name.
    pub fn initials(&self) -> String {
        let own = self.settings.initials.trim();
        if own.is_empty() { crate::settings::initials(&self.user_name) } else { own.to_string() }
    }

    pub(crate) fn put_language_first(&mut self) {
        self.settings.display.retain(|d| *d != self.language);
        self.settings.display.insert(0, self.language.clone());
    }

    /// A drawing was opened or saved: it goes first in the recent list.
    pub fn touch_recent(&mut self, path: &str) {
        let full = std::path::absolute(path).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| path.to_string());
        self.recent.retain(|p| *p != full);
        self.recent.insert(0, full);
        self.recent.truncate(MAX_RECENT);
    }

    pub fn toggle_favorite(&mut self, path: &str) {
        if self.favorites.iter().any(|p| p == path) {
            self.favorites.retain(|p| p != path);
        } else {
            self.favorites.insert(0, path.to_string());
            self.favorites.truncate(MAX_RECENT);
        }
    }

    pub fn load_from(path: &Path) -> Prefs {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Prefs>(&t).ok()).unwrap_or_default().sanitized()
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap_or_default())
    }
}

/// Where the desktop app keeps them.
pub fn file() -> PathBuf {
    visiocraft_ai::keys::profile_dir().join("prefs.json")
}

/// "Plano.vcraft" and its folder.
pub fn name_and_folder(path: &str) -> (String, String) {
    match path.rsplit_once(['/', '\\']) {
        Some((d, n)) if !n.is_empty() => (n.to_string(), d.to_string()),
        _ => (path.to_string(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_survive_a_restart_and_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("vc-prefs-{}", std::process::id()));
        let path = dir.join("prefs.json");
        let mut p = Prefs { user_name: "Marta".into(), theme: "dark".into(), ..Prefs::default() };
        p.touch_recent("a.vcraft");
        p.touch_recent("b.vsdx");
        p.touch_recent("a.vcraft");
        assert_eq!(p.recent.len(), 2, "no repeats");
        assert!(p.recent[0].ends_with("a.vcraft"), "the last one opened goes first");
        p.save_to(&path).unwrap();
        assert_eq!(Prefs::load_from(&path), p);
        std::fs::write(&path, r#"{"theme":"pink","recentCount":9999,"qat":["file.save","no such","file.save"],"assistant":{"provider":"x"}}"#)
            .unwrap();
        let q = Prefs::load_from(&path);
        assert_eq!((q.theme.as_str(), q.recent_count, q.qat.len(), q.assistant.provider.as_str()), ("light", MAX_RECENT, 1, "openai"));
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Prefs::load_from(&path), Prefs::default());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(name_and_folder("C:\\x\\Plano.vcraft"), ("Plano.vcraft".into(), "C:\\x".into()));
    }
}
