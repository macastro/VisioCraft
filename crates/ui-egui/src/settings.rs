//! The choices of File › Options beyond the first ones of [`crate::prefs::Prefs`]: their
//! defaults, their limits, and putting them into effect. The window is in [`crate::options`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use visiocraft_engine::cmd::spell::SpellRules;

use crate::VisioApp;

/// Languages a drawing can be written in: code, name in English and in Spanish, and the
/// encoding of its old text files.
pub const LANGUAGES: &[(&str, &str, &str, &str)] = &[
    ("de-DE", "German (Germany)", "Alemán (Alemania)", "windows-1252"),
    ("ar-SA", "Arabic", "Árabe", "windows-1256"),
    ("ca-ES", "Catalan", "Catalán", "windows-1252"),
    ("cs-CZ", "Czech", "Checo", "windows-1250"),
    ("zh-CN", "Chinese (simplified)", "Chino (simplificado)", "gbk"),
    ("ko-KR", "Korean", "Coreano", "euc-kr"),
    ("es-EC", "Spanish (Ecuador)", "Español (Ecuador)", "windows-1252"),
    ("es-ES", "Spanish (Spain)", "Español (España)", "windows-1252"),
    ("es-MX", "Spanish (Mexico)", "Español (México)", "windows-1252"),
    ("es-AR", "Spanish (Argentina)", "Español (Argentina)", "windows-1252"),
    ("fr-FR", "French (France)", "Francés (Francia)", "windows-1252"),
    ("el-GR", "Greek", "Griego", "windows-1253"),
    ("he-IL", "Hebrew", "Hebreo", "windows-1255"),
    ("en-US", "English (United States)", "Inglés (Estados Unidos)", "windows-1252"),
    ("en-GB", "English (United Kingdom)", "Inglés (Reino Unido)", "windows-1252"),
    ("it-IT", "Italian (Italy)", "Italiano (Italia)", "windows-1252"),
    ("ja-JP", "Japanese", "Japonés", "shift_jis"),
    ("nl-NL", "Dutch (Netherlands)", "Neerlandés (Países Bajos)", "windows-1252"),
    ("pl-PL", "Polish", "Polaco", "windows-1250"),
    ("pt-BR", "Portuguese (Brazil)", "Portugués (Brasil)", "windows-1252"),
    ("pt-PT", "Portuguese (Portugal)", "Portugués (Portugal)", "windows-1252"),
    ("ru-RU", "Russian", "Ruso", "windows-1251"),
    ("tr-TR", "Turkish", "Turco", "windows-1254"),
];

/// The name of a writing language.
pub fn language_name(code: &str) -> String {
    LANGUAGES.iter().find(|l| l.0 == code).map_or_else(|| code.to_string(), |l| crate::i18n::l(l.1, l.2).to_string())
}

/// Tabs the ribbon has of its own that can be moved and hidden.
pub const OWN_TABS: &[&str] = &["Home", "Insert", "Design", "Data", "Process", "Review", "View", "Developer", "Board", "Help"];

/// The groups of each of those tabs.
pub const GROUPS: &[(&str, &[&str])] = &[
    ("Home", &["Clipboard", "Font", "Paragraph", "Tools", "Shape Styles", "Arrange", "Editing"]),
    ("Insert", &["Pages", "Illustrations", "Diagram Parts", "Links", "Text"]),
    ("Design", &["Page Setup", "Themes", "Variants", "Backgrounds", "Layout"]),
    ("Data", &["External Data", "Data Graphics", "Display Data", "Show/Hide", "Advanced Data Linking", "Create from Data"]),
    ("Process", &["Subprocess", "Diagram Validation", "Workflow", "Diagram as Code"]),
    ("Review", &["Proofing", "Accessibility", "Language", "Comments", "Reports", "Collaborate"]),
    ("View", &["Views", "Show", "Zoom", "Visual Aids", "Window", "Macros", "Appearance"]),
    ("Developer", &["Shape Design", "Masters", "Code"]),
    ("Board", &["Sticky Notes", "Board", "Session"]),
    ("Help", &["Help", "Program"]),
];

pub const MOST_TABS: usize = 30;
pub const MOST_GROUPS: usize = 80;
pub const MOST_COMMANDS: usize = 60;
/// What divides the quick access toolbar.
pub const SEPARATOR: &str = "|";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TabPref {
    pub id: String,
    /// Another name; empty: its own.
    pub name: String,
    pub on: bool,
}

impl Default for TabPref {
    fn default() -> Self {
        TabPref { id: String::new(), name: String::new(), on: true }
    }
}

/// A group of commands the person made.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GroupPref {
    pub tab: String,
    pub name: String,
    /// Keys of [`crate::catalog`].
    pub commands: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RibbonPrefs {
    /// In order.
    pub tabs: Vec<TabPref>,
    /// `Home/Font`.
    pub hidden: Vec<String>,
    /// Other names of groups, by `Home/Font`.
    pub names: BTreeMap<String, String>,
    pub groups: Vec<GroupPref>,
}

impl Default for RibbonPrefs {
    fn default() -> Self {
        RibbonPrefs {
            tabs: OWN_TABS.iter().map(|t| TabPref { id: (*t).into(), ..TabPref::default() }).collect(),
            hidden: Vec::new(),
            names: BTreeMap::new(),
            groups: Vec::new(),
        }
    }
}

fn short(s: &str, most: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(most).collect()
}

impl RibbonPrefs {
    pub fn shows(&self, tab: &str) -> bool {
        self.tabs.iter().any(|t| t.id == tab && t.on)
    }

    pub fn show(&mut self, tab: &str, on: bool) {
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
            t.on = on;
        }
    }

    /// The name of a tab as it is shown.
    pub fn name(&self, tab: &str) -> String {
        match self.tabs.iter().find(|t| t.id == tab) {
            Some(t) if !t.name.is_empty() => t.name.clone(),
            _ => crate::i18n::tl(tab).to_string(),
        }
    }

    /// An identifier no tab has.
    pub fn fresh(&self) -> String {
        let n = (1..=MOST_TABS + 1).find(|n| !self.tabs.iter().any(|t| t.id == format!("user-{n}"))).unwrap_or(MOST_TABS + 1);
        format!("user-{n}")
    }

    /// Every own tab once, the person's within limits, and no group of a tab that is gone.
    pub fn sanitized(mut self) -> RibbonPrefs {
        let mut tabs: Vec<TabPref> = Vec::new();
        for mut t in self.tabs {
            let known = OWN_TABS.contains(&t.id.as_str()) || t.id.strip_prefix("user-").is_some_and(|n| n.parse::<u16>().is_ok());
            if known && !tabs.iter().any(|x| x.id == t.id) && tabs.len() < MOST_TABS {
                t.name = short(&t.name, 40);
                tabs.push(t);
            }
        }
        for t in OWN_TABS {
            if !tabs.iter().any(|x| x.id == *t) {
                tabs.push(TabPref { id: (*t).into(), ..TabPref::default() });
            }
        }
        // The ribbon is never empty.
        if !tabs.iter().any(|t| t.on)
            && let Some(t) = tabs.iter_mut().find(|t| t.id == "Home")
        {
            t.on = true;
        }
        self.tabs = tabs;
        let own = |k: &str| k.split_once('/').is_some_and(|(t, g)| GROUPS.iter().any(|x| x.0 == t && x.1.contains(&g)));
        self.hidden.retain(|k| own(k));
        self.hidden.sort();
        self.hidden.dedup();
        self.names.retain(|k, _| own(k));
        for n in self.names.values_mut() {
            *n = short(n, 40);
        }
        self.groups.truncate(MOST_GROUPS);
        self.groups.retain(|g| self.tabs.iter().any(|t| t.id == g.tab));
        for g in &mut self.groups {
            g.name = short(&g.name, 40);
            g.commands.retain(|c| crate::catalog::plausible(c));
            g.commands.truncate(MOST_COMMANDS);
        }
        self
    }
}

/// How a button of the quick access toolbar looks when it was changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    pub icon: String,
    pub name: String,
}

macro_rules! settings {
    ($($(#[$doc:meta])* $name:ident: $kind:ty = $value:expr,)*) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct Settings {
            $($(#[$doc])* pub $name: $kind,)*
        }

        impl Default for Settings {
            fn default() -> Self {
                Settings { $($name: $value,)* }
            }
        }
    };
}

settings! {
    // General.
    /// Pointing at a style or a colour shows it on the drawing.
    live_preview: bool = true,
    /// Pointing at a shape of the panel shows it large.
    shape_preview: bool = true,
    /// No hover cards at all.
    no_tips: bool = false,
    initials: String = String::new(),
    /// The name above also in live sessions, whatever was written to join.
    always_own_name: bool = false,

    // Proofing.
    fix_two_capitals: bool = true,
    fix_first_letter: bool = false,
    fix_replace: bool = true,
    replacements: Vec<[String; 2]> = REPLACEMENTS.iter().map(|r| r.map(String::from)).collect(),
    skip_upper: bool = true,
    skip_numbers: bool = true,
    skip_addresses: bool = true,
    repeated: bool = true,
    french_capitals: bool = false,
    main_only: bool = false,
    french: String = "both".into(),
    spanish: String = "tuteo".into(),
    portuguese: String = "new".into(),
    check_typing: bool = true,
    hide_errors: bool = false,
    words: Vec<String> = Vec::new(),
    dictionaries: Vec<String> = Vec::new(),

    // Save.
    /// `vcraft` or `vsdx`.
    format: String = "vcraft".into(),
    /// Keep a copy to recover every this many minutes (0: never).
    recover_minutes: u32 = 10,
    ask_properties: bool = false,
    /// Ctrl+O and Ctrl+S open the system's window at once.
    direct_files: bool = false,
    more_places: bool = true,
    /// New drawings are proposed in `save_folder` (else, wherever the last one was).
    save_here: bool = false,
    save_folder: String = String::new(),
    template_folder: String = String::new(),
    drafts_folder: String = String::new(),
    cache_days: u32 = 14,
    cache_on_close: bool = false,

    // Language.
    /// In order: `system`, `en`, `es`.
    display: Vec<String> = ["es", "en", "system"].map(String::from).to_vec(),
    writing: Vec<String> = ["es-ES", "en-US"].map(String::from).to_vec(),

    // Accessibility.
    tip_shortcuts: bool = true,
    map_columns: bool = false,

    // Advanced: editing.
    dynamic_grid: bool = true,
    split_connectors: bool = true,
    delete_connectors: bool = true,
    auto_connect: bool = true,
    transitions: bool = true,
    wheel_zoom: bool = false,
    center_zoom: bool = false,
    select_partial: bool = false,
    more_handles: bool = false,
    complete_formulas: bool = true,
    enter_commits: bool = false,
    undo_limit: usize = 500,
    /// Zoom in to edit a text smaller than this on screen (points; 0: never).
    edit_zoom: u32 = 8,
    /// Freehand outlines, 0 to 10.
    precision: u32 = 5,
    smoothing: u32 = 5,
    /// How soon a stroke of the pen becomes a shape, 0 to 10 (10: at once).
    pen_speed: u32 = 10,

    // Advanced: display.
    recent_folders: usize = 0,
    action_tags: bool = true,
    shapes_tips: bool = true,
    other_tips: bool = true,
    no_acceleration: bool = false,
    label_chars: u32 = 12,
    label_lines: u32 = 2,
    /// `pt`, `mm`, `in` or `px`; `deg` or `rad`.
    text_unit: String = "pt".into(),
    angle_unit: String = "deg".into(),
    ask_units: bool = false,

    // Advanced: save and open.
    warn_save: bool = false,
    warn_open: bool = false,
    /// `auto`, `ask` or `use`.
    text_mode: String = "auto".into(),
    text_language: String = "es-ES".into(),
    svg_drawing: bool = true,

    // Advanced: search and general.
    show_search: bool = true,
    search_any: bool = false,
    automation: bool = true,
    one_sheet: bool = true,

    // Ribbon, quick access, add-ins.
    ribbon: RibbonPrefs = RibbonPrefs::default(),
    qat_below: bool = false,
    qat_looks: BTreeMap<String, Look> = BTreeMap::new(),
    /// More buttons only for a drawing, by its path.
    qat_files: BTreeMap<String, Vec<String>> = BTreeMap::new(),
    plugins_off: Vec<String> = Vec::new(),
}

/// What typing these becomes.
const REPLACEMENTS: [[&str; 2]; 12] = [
    ["(c)", "©"],
    ["(r)", "®"],
    ["(tm)", "™"],
    ["...", "…"],
    ["-->", "→"],
    ["<--", "←"],
    ["==>", "⇒"],
    ["+-", "±"],
    ["qeu", "que"],
    ["teh", "the"],
    ["porceso", "proceso"],
    ["proecso", "proceso"],
];

fn one_of(v: &mut String, options: &[&str]) {
    if !options.contains(&v.as_str()) {
        *v = options.first().copied().unwrap_or("").into();
    }
}

fn names(list: Vec<String>, most: usize, long: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in list {
        let w = short(w.trim(), long);
        if !w.is_empty() && !out.contains(&w) && out.len() < most {
            out.push(w);
        }
    }
    out
}

/// Buttons of the quick access toolbar: plausible, each once, with as many dividers as wanted.
pub fn clean_bar(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in list {
        let new = k == SEPARATOR || (crate::catalog::plausible(&k) && !out.contains(&k));
        if new && out.len() < MOST_COMMANDS {
            out.push(k);
        }
    }
    out
}

impl Settings {
    /// Values a hand-edited file may have wrong, back in range.
    pub fn sanitized(mut self) -> Settings {
        self.initials = short(&self.initials, 5);
        one_of(&mut self.french, &["both", "traditional", "new"]);
        one_of(&mut self.spanish, &["tuteo", "voseo", "both"]);
        one_of(&mut self.portuguese, &["new", "old", "both"]);
        one_of(&mut self.format, &["vcraft", "vsdx"]);
        one_of(&mut self.text_unit, &["pt", "mm", "in", "px"]);
        one_of(&mut self.angle_unit, &["deg", "rad"]);
        one_of(&mut self.text_mode, &["auto", "ask", "use"]);
        self.replacements.retain(|r| !r[0].trim().is_empty());
        self.replacements.truncate(500);
        for r in &mut self.replacements {
            *r = [short(&r[0], 40), short(&r[1], 200)];
        }
        self.words = names(self.words, 5000, 60);
        self.dictionaries = names(self.dictionaries, 20, 4096);
        self.recover_minutes = self.recover_minutes.min(120);
        for f in [&mut self.save_folder, &mut self.template_folder, &mut self.drafts_folder] {
            *f = short(f.trim(), 4096);
        }
        self.cache_days = self.cache_days.clamp(1, 365);
        self.display = names(self.display, 3, 10);
        self.display.retain(|d| matches!(d.as_str(), "system" | "en" | "es"));
        for d in ["es", "en", "system"] {
            if !self.display.iter().any(|x| x == d) {
                self.display.push(d.into());
            }
        }
        let known = |c: &str| LANGUAGES.iter().any(|l| l.0 == c);
        self.writing = names(self.writing, LANGUAGES.len(), 10);
        self.writing.retain(|c| known(c));
        if self.writing.is_empty() {
            self.writing.push("es-ES".into());
        }
        if !known(&self.text_language) {
            self.text_language = "es-ES".into();
        }
        self.undo_limit = self.undo_limit.clamp(1, 1000);
        self.edit_zoom = self.edit_zoom.min(72);
        for v in [&mut self.precision, &mut self.smoothing, &mut self.pen_speed] {
            *v = (*v).min(10);
        }
        self.recent_folders = self.recent_folders.min(20);
        self.label_chars = self.label_chars.clamp(6, 40);
        self.label_lines = self.label_lines.clamp(1, 4);
        self.ribbon = self.ribbon.sanitized();
        self.qat_looks.retain(|k, l| crate::catalog::plausible(k) && l.icon.len() < 60);
        while self.qat_looks.len() > 200 {
            self.qat_looks.pop_first();
        }
        for l in self.qat_looks.values_mut() {
            l.name = short(&l.name, 60);
        }
        self.qat_files =
            std::mem::take(&mut self.qat_files).into_iter().map(|(k, v)| (k, clean_bar(v))).filter(|x| !x.1.is_empty()).take(100).collect();
        self.plugins_off = names(self.plugins_off, 500, 64);
        self
    }

    /// What the spelling check looks at.
    pub fn spell_rules(&self) -> SpellRules {
        SpellRules {
            skip_upper: self.skip_upper,
            skip_numbers: self.skip_numbers,
            skip_addresses: self.skip_addresses,
            repeated: self.repeated,
            french_capitals: self.french_capitals,
            main_only: self.main_only,
            french: self.french.clone(),
            spanish: self.spanish.clone(),
            portuguese: self.portuguese.clone(),
            languages: self.writing.clone(),
            words: self.words.clone(),
            files: self.dictionaries.clone(),
        }
    }

    /// The language of the interface: the first of the list, or the computer's.
    pub fn display_language(&self) -> &'static str {
        match self.display.first().map(String::as_str) {
            Some("en") => "en",
            Some("system") => system_language(),
            _ => "es",
        }
    }

    /// The encoding for old texts, when a language was chosen for them.
    pub fn encoding(&self) -> Option<&'static str> {
        (self.text_mode == "use").then(|| encoding_of(&self.text_language))
    }

    /// A text as it is left after writing it.
    pub fn corrected(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for word in text.split_inclusive(char::is_whitespace) {
            let bare = word.trim_end();
            let space = word.get(bare.len()..).unwrap_or("");
            let swap = self.replacements.iter().find(|r| self.fix_replace && r[0] == bare);
            let mut w = swap.map_or_else(|| bare.to_string(), |r| r[1].clone());
            if self.fix_two_capitals {
                let c: Vec<char> = w.chars().collect();
                let two = matches!(c.as_slice(), [a, b, rest @ ..] if a.is_uppercase() && b.is_uppercase() && rest.len() > 1 && rest.iter().all(|x| x.is_lowercase()));
                if two {
                    w = c.iter().enumerate().flat_map(|(i, x)| if i == 1 { x.to_lowercase().collect::<Vec<_>>() } else { vec![*x] }).collect();
                }
            }
            out.push_str(&w);
            out.push_str(space);
        }
        if self.fix_first_letter
            && let Some(c) = out.chars().next().filter(|c| c.is_lowercase())
        {
            let rest = out.get(c.len_utf8()..).unwrap_or("").to_string();
            out = c.to_uppercase().chain(rest.chars()).collect();
        }
        out
    }
}

/// The encoding of old texts in a language.
pub fn encoding_of(code: &str) -> &'static str {
    LANGUAGES.iter().find(|l| l.0 == code).map_or("windows-1252", |l| l.3)
}

/// `es` or `en`, as the computer is.
pub fn system_language() -> &'static str {
    match sys_locale::get_locale() {
        Some(l) if l.to_lowercase().starts_with("es") => "es",
        Some(_) => "en",
        None => "es",
    }
}

/// The initials to use for a name.
pub fn initials(name: &str) -> String {
    name.split_whitespace().take(2).filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect()
}

/// Millimetres, points… of a length of a text or of an angle, for cells written without a unit.
pub fn default_unit<'a>(cell: &str, s: &'a Settings) -> Option<&'a str> {
    let c = cell.rsplit('.').next().unwrap_or(cell);
    match c {
        "Size" if cell.starts_with("Char.") => Some(&s.text_unit),
        "LineWeight" | "LeftMargin" | "RightMargin" | "TopMargin" | "BottomMargin" => Some(&s.text_unit),
        "Angle" | "TxtAngle" => Some(&s.angle_unit),
        _ => None,
    }
}

impl VisioApp {
    /// Puts the options that others look at into effect: the engine's and the view's.
    pub(crate) fn apply_settings(&mut self) {
        let s = &self.ui.prefs.settings;
        self.session.undo_limit = s.undo_limit;
        self.session.automation = s.automation;
        self.session.plugins_off = s.plugins_off.iter().cloned().collect();
        self.session.spell = s.spell_rules();
        self.session.view.dynamic_grid = s.dynamic_grid;
        self.session.view.auto_connect = s.auto_connect;
        if !s.ribbon.shows(&self.ui.tab) && self.ui.tab != "Draw" {
            self.ui.tab = s.ribbon.tabs.iter().find(|t| t.on).map_or_else(|| "Home".into(), |t| t.id.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_out_of_range_come_back() {
        let bad = serde_json::json!({
            "initials": "ABCDEFGH", "french": "x", "format": "exe", "undoLimit": 0, "cacheDays": 0, "display": ["xx", "en"], "writing": ["zz"],
            "labelChars": 900, "precision": 99, "replacements": [["", "x"], ["a", "b"]], "words": ["uno", "uno", " "],
            "ribbon": {"tabs": [{"id": "View", "on": false}, {"id": "View"}, {"id": "malo"}, {"id": "user-1", "name": "Mía"}],
                       "hidden": ["Home/Font", "Home/Nada"], "groups": [{"tab": "nada", "commands": []}, {"tab": "user-1", "commands": ["edit.copy", "x y z", "no"]}]},
            "qatFiles": {"a": ["|", "edit.undo", "edit.undo", "??"]}
        });
        let s: Settings = serde_json::from_value(bad).unwrap();
        let s = s.sanitized();
        assert_eq!((s.initials.as_str(), s.french.as_str(), s.format.as_str(), s.undo_limit, s.cache_days), ("ABCDE", "both", "vcraft", 1, 1));
        assert_eq!((s.display.join(" "), s.writing.join(" ")), ("en es system".to_string(), "es-ES".to_string()));
        assert_eq!((s.label_chars, s.precision, s.replacements.len(), s.words.len()), (40, 10, 1, 1));
        let r = &s.ribbon;
        assert_eq!(r.tabs.len(), OWN_TABS.len() + 1);
        assert!(!r.shows("View") && r.shows("Home") && r.name("user-1") == "Mía" && r.fresh() == "user-2");
        assert_eq!((r.hidden.len(), r.groups.len(), r.groups[0].commands.clone()), (1, 1, vec!["edit.copy".to_string()]));
        assert_eq!(s.qat_files["a"], ["|", "edit.undo"]);
        assert_eq!(s.clone().sanitized(), s, "once is enough");
        let mut none = RibbonPrefs::default();
        none.tabs.iter_mut().for_each(|t| t.on = false);
        assert!(none.sanitized().shows("Home"), "the ribbon is never empty");
        assert_eq!(Settings::default().sanitized(), Settings::default());
    }

    #[test]
    fn corrections_while_writing() {
        let mut s = Settings::default();
        assert_eq!(s.corrected("REvisar teh plano (c)\nIDs PDF --> "), "Revisar the plano ©\nIDs PDF → ");
        s.fix_first_letter = true;
        assert_eq!(s.corrected("ñandú"), "Ñandú");
        (s.fix_first_letter, s.fix_replace, s.fix_two_capitals) = (false, false, false);
        assert_eq!(s.corrected("REvisar (c)"), "REvisar (c)");
    }

    #[test]
    fn the_first_language_of_the_list_is_the_one_shown() {
        let mut s = Settings { display: vec!["en".into()], ..Settings::default() };
        assert_eq!(s.display_language(), "en");
        s.display = vec!["system".into()];
        assert!(matches!(s.display_language(), "es" | "en"));
        assert_eq!(s.encoding(), None);
        (s.text_mode, s.text_language) = ("use".into(), "ru-RU".into());
        assert_eq!(s.encoding(), Some("windows-1251"));
        assert_eq!(initials("Marta de la Torre"), "MD");
    }
}
