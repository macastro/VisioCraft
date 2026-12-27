//! Spelling: repeated words and spacing always; unknown words against dictionaries of the
//! person's system or their own files (`word` lists and Hunspell-style `.dic` + `.aff`), never
//! shipped with VisioCraft; and the forms preferred in French, Spanish and Portuguese.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session};

/// Largest dictionary read, and most words of one.
const MOST_BYTES: usize = 64 * 1024 * 1024;
const MOST_WORDS: usize = 2_000_000;
const MOST_RULES: usize = 200_000;

/// What the check looks at (File › Options › Proofing and Language).
#[derive(Clone, Debug, PartialEq)]
pub struct SpellRules {
    /// Skipped: words in CAPITALS, with numbers, and addresses.
    pub skip_upper: bool,
    pub skip_numbers: bool,
    pub skip_addresses: bool,
    pub repeated: bool,
    /// French capitals keep their accents.
    pub french_capitals: bool,
    /// Suggestions never come from the person's own dictionaries.
    pub main_only: bool,
    /// `both`, `traditional` or `new`.
    pub french: String,
    /// `tuteo`, `voseo` or `both`.
    pub spanish: String,
    /// `new` (after the 1990 agreement), `old` or `both`.
    pub portuguese: String,
    /// Languages the drawings are written in (`es-ES`, `en-US`…).
    pub languages: Vec<String>,
    /// The person's own words and dictionary files.
    pub words: Vec<String>,
    pub files: Vec<String>,
}

impl Default for SpellRules {
    fn default() -> Self {
        SpellRules {
            skip_upper: true,
            skip_numbers: true,
            skip_addresses: true,
            repeated: true,
            french_capitals: false,
            main_only: false,
            french: "both".into(),
            spanish: "both".into(),
            portuguese: "both".into(),
            languages: vec!["es-ES".into(), "en-US".into()],
            words: Vec::new(),
            files: Vec::new(),
        }
    }
}

/// Something to look at in a text.
#[derive(Clone, Debug, PartialEq)]
pub struct Mistake {
    /// Bytes of the text.
    pub range: Range<usize>,
    /// `repeated`, `unknown`, `form` (another form is preferred) or `accent`.
    pub kind: &'static str,
    pub word: String,
    /// The form preferred, when there is one.
    pub better: Option<String>,
}

/// Words of the 1990 French rectifications: traditional, new.
const FRENCH: &[(&str, &str)] = &[
    ("oignon", "ognon"),
    ("nénuphar", "nénufar"),
    ("événement", "évènement"),
    ("connaître", "connaitre"),
    ("paraître", "paraitre"),
    ("disparaître", "disparaitre"),
    ("coût", "cout"),
    ("goût", "gout"),
    ("août", "aout"),
    ("boîte", "boite"),
    ("chaîne", "chaine"),
    ("maître", "maitre"),
    ("fraîche", "fraiche"),
    ("entraîner", "entrainer"),
    ("brûler", "bruler"),
    ("croûte", "croute"),
    ("naître", "naitre"),
    ("réglementaire", "règlementaire"),
    ("allégement", "allègement"),
    ("sécheresse", "sècheresse"),
];

/// Spanish: the form for «tú» and for «vos» (only the ones that are nothing else).
const SPANISH: &[(&str, &str)] = &[
    ("eres", "sos"),
    ("tienes", "tenés"),
    ("puedes", "podés"),
    ("quieres", "querés"),
    ("sabes", "sabés"),
    ("haces", "hacés"),
    ("debes", "debés"),
    ("necesitas", "necesitás"),
    ("contigo", "con vos"),
    ("haz", "hacé"),
    ("pon", "poné"),
];

/// Portuguese before and after the 1990 agreement.
const PORTUGUESE: &[(&str, &str)] = &[
    ("idéia", "ideia"),
    ("idéias", "ideias"),
    ("assembléia", "assembleia"),
    ("vôo", "voo"),
    ("vôos", "voos"),
    ("freqüente", "frequente"),
    ("freqüência", "frequência"),
    ("lingüiça", "linguiça"),
    ("tranqüilo", "tranquilo"),
    ("conseqüência", "consequência"),
    ("seqüência", "sequência"),
    ("cinqüenta", "cinquenta"),
    ("heróico", "heroico"),
    ("platéia", "plateia"),
    ("européia", "europeia"),
    ("eqüipamento", "equipamento"),
];

/// The preferred form of a word, if this is another.
fn preferred(w: &str, rules: &SpellRules) -> Option<String> {
    let speaks = |code: &str| rules.languages.iter().any(|l| l.get(..2).is_some_and(|x| x.eq_ignore_ascii_case(code)));
    let look = |table: &[(&str, &str)], keep: &str, first: &str, second: &str| {
        let (first, second) = (keep == first, keep == second);
        table.iter().find_map(|(a, b)| {
            if first && w == *b {
                Some((*a).to_string())
            } else if second && w == *a {
                Some((*b).to_string())
            } else {
                None
            }
        })
    };
    let mut out = None;
    if speaks("fr") {
        out = out.or_else(|| look(FRENCH, &rules.french, "traditional", "new"));
    }
    if speaks("es") {
        out = out.or_else(|| look(SPANISH, &rules.spanish, "tuteo", "voseo"));
    }
    if speaks("pt") {
        out = out.or_else(|| look(PORTUGUESE, &rules.portuguese, "old", "new"));
    }
    out
}

/// One ending or beginning a `.aff` file adds to words.
struct Affix {
    flag: u32,
    strip: String,
    /// Characters the stem has to end (or begin) with: per place, the ones allowed or refused.
    cond: Vec<(bool, Vec<char>)>,
}

impl Affix {
    fn fits(&self, stem: &str, suffix: bool) -> bool {
        let n = stem.chars().count();
        let Some(skip) = n.checked_sub(self.cond.len()) else { return false };
        let skip = if suffix { skip } else { 0 };
        self.cond.iter().zip(stem.chars().skip(skip)).all(|((not, set), c)| set.is_empty() || set.contains(&c) != *not)
    }
}

/// The words of some dictionaries.
#[derive(Default)]
pub struct Dictionary {
    words: HashMap<String, Vec<u32>>,
    suffixes: HashMap<String, Vec<Affix>>,
    prefixes: HashMap<String, Vec<Affix>>,
    longest: usize,
    /// Without accents → as it is written, for the words that have them.
    accented: HashMap<String, String>,
}

/// Without the accents of the languages of these dictionaries.
fn plain(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// A condition such as `[^aeiou]r`.
fn condition(s: &str) -> Vec<(bool, Vec<char>)> {
    let mut out = Vec::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if out.len() >= 64 {
            break;
        }
        match c {
            '.' => out.push((false, Vec::new())),
            '[' => {
                let mut set: Vec<char> = it.by_ref().take_while(|c| *c != ']').take(200).collect();
                let not = set.first() == Some(&'^');
                if not {
                    set.remove(0);
                }
                out.push((not, set));
            }
            c => out.push((false, vec![c])),
        }
    }
    // A lone dot is no condition at all.
    if s == "." { Vec::new() } else { out }
}

/// How the flags after a word's `/` are written.
#[derive(Clone, Copy, Default)]
enum Flags {
    #[default]
    Char,
    Long,
    Num,
}

fn flags(s: &str, how: Flags) -> Vec<u32> {
    let out: Vec<u32> = match how {
        Flags::Char => s.chars().map(u32::from).collect(),
        Flags::Num => s.split(',').filter_map(|n| n.trim().parse().ok()).collect(),
        Flags::Long => {
            let c: Vec<char> = s.chars().collect();
            c.chunks(2).map(|p| p.iter().fold(0, |a, c| (a << 11) ^ u32::from(*c))).collect()
        }
    };
    out.into_iter().take(500).collect()
}

/// The encoding a `.aff` says its files are in.
fn declared(aff: &[u8]) -> Option<String> {
    let head = String::from_utf8_lossy(aff.get(..aff.len().min(4096)).unwrap_or(aff)).to_string();
    head.lines().find_map(|l| l.strip_prefix("SET ").map(|e| e.trim().replace("ISO8859-", "ISO-8859-")))
}

impl Dictionary {
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Adds a word list, or a `.dic` with the endings of its `.aff`.
    pub fn add(&mut self, dic: &[u8], aff: Option<&[u8]>) {
        let set = aff.and_then(declared);
        let read = |b: &[u8]| super::io::decode(b, set.as_deref());
        let mut how = Flags::Char;
        let mut aliases: Vec<Vec<u32>> = Vec::new();
        // The same letter means something else in each dictionary.
        let base = (self.suffixes.len() as u32).wrapping_mul(0x0100_0193) << 8;
        let mine = |f: Vec<u32>| f.into_iter().map(|x| x ^ base).collect::<Vec<u32>>();
        if let Some(text) = aff.map(read) {
            for line in text.lines().take(MOST_RULES) {
                let part: Vec<&str> = line.split_whitespace().collect();
                match part.as_slice() {
                    ["FLAG", "long", ..] => how = Flags::Long,
                    ["FLAG", "num", ..] => how = Flags::Num,
                    ["AF", f, ..] => aliases.push(mine(flags(f, how))),
                    [kind @ ("SFX" | "PFX"), flag, strip, add, cond, ..] => {
                        let none = |s: &str| if s == "0" { String::new() } else { s.to_lowercase() };
                        let add = none(add.split('/').next().unwrap_or(""));
                        let Some(flag) = mine(flags(flag, how)).first().copied() else { continue };
                        self.longest = self.longest.max(add.chars().count()).min(40);
                        let table = if *kind == "SFX" { &mut self.suffixes } else { &mut self.prefixes };
                        table.entry(add).or_default().push(Affix { flag, strip: none(strip), cond: condition(cond) });
                    }
                    _ => {}
                }
            }
        }
        for line in read(dic).lines().take(MOST_WORDS) {
            let line = line.split('\t').next().unwrap_or("");
            let (word, f) = line.split_once('/').unwrap_or((line, ""));
            let word = word.trim().to_lowercase();
            if word.is_empty() || word.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let f = match f.trim().parse::<usize>() {
                Ok(n) if aliases.len() > 1 => aliases.get(n).cloned().unwrap_or_default(),
                _ => mine(flags(f.split_whitespace().next().unwrap_or(""), how)),
            };
            let bare = plain(&word);
            if bare != word {
                self.accented.insert(bare, word.clone());
            }
            self.words.entry(word).or_default().extend(f);
        }
    }

    fn stem(&self, stem: &str, a: &Affix, suffix: bool) -> bool {
        self.words.get(stem).is_some_and(|f| f.contains(&a.flag)) && a.fits(stem, suffix)
    }

    /// Whether a word (in lower case) is in the dictionaries, as it is or with an ending.
    pub fn has(&self, w: &str) -> bool {
        if self.words.contains_key(w) {
            return true;
        }
        let ends: Vec<usize> = w.char_indices().map(|c| c.0).chain([w.len()]).collect();
        for at in ends.iter().rev().take(self.longest + 1) {
            let (root, end) = w.split_at(*at);
            for a in self.suffixes.get(end).into_iter().flatten() {
                if self.stem(&format!("{root}{}", a.strip), a, true) {
                    return true;
                }
            }
        }
        for at in ends.iter().take(self.longest + 1) {
            let (start, root) = w.split_at(*at);
            for a in self.prefixes.get(start).into_iter().flatten() {
                if self.stem(&format!("{}{root}", a.strip), a, false) {
                    return true;
                }
            }
        }
        // Plain word lists have no endings: plurals and the usual ones of English.
        self.suffixes.is_empty()
            && ["s", "es", "ed", "ing", "ly", "'s"].iter().any(|suf| w.strip_suffix(suf).is_some_and(|b| b.len() > 2 && self.words.contains_key(b)))
    }

    /// Words one letter away.
    pub fn suggest(&self, w: &str, most: usize) -> Vec<String> {
        let c: Vec<char> = w.chars().take(40).collect();
        let mut out: Vec<String> = Vec::new();
        let mut look = |v: Vec<char>| {
            let s: String = v.into_iter().collect();
            if out.len() < most && s != w && !out.contains(&s) && self.has(&s) {
                out.push(s);
            }
        };
        if let Some(a) = self.accented.get(&plain(w)) {
            look(a.chars().collect());
        }
        for i in 0..c.len() {
            let mut v = c.clone();
            if i + 1 < c.len() {
                v.swap(i, i + 1);
                look(v);
            }
            let mut v = c.clone();
            v.remove(i);
            look(v);
        }
        for i in 0..=c.len() {
            for l in "aeiosrntldcumpbgvyqhfzjñxkwáéíóúü".chars() {
                let mut v = c.clone();
                v.insert(i, l);
                look(v);
                if i < c.len() {
                    let mut v = c.clone();
                    if let Some(x) = v.get_mut(i) {
                        *x = l;
                    }
                    look(v);
                }
            }
        }
        out
    }
}

/// The places where a system keeps its dictionaries.
fn system_files(languages: &[String]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    if let Some(v) = std::env::var_os("VISIOCRAFT_DICT") {
        paths.extend(std::env::split_paths(&v).map(|p| p.to_string_lossy().to_string()));
    }
    if cfg!(not(windows)) {
        for l in languages.iter().take(20) {
            let l: String = l.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(12).collect::<String>().replace('-', "_");
            for dir in ["/usr/share/hunspell", "/usr/share/myspell", "/usr/share/myspell/dicts", "/Library/Spelling"] {
                paths.push(format!("{dir}/{l}.dic"));
            }
            match l.get(..2) {
                Some("es") => paths.push("/usr/share/dict/spanish".into()),
                Some("en") => paths.push("/usr/share/dict/words".into()),
                _ => {}
            }
        }
    }
    paths
}

type Kept = Option<(Vec<String>, Arc<Dictionary>)>;

/// Dictionaries once read, for the last files asked for.
fn read_all(slot: &Mutex<Kept>, files: Vec<String>) -> Arc<Dictionary> {
    let Ok(mut kept) = slot.lock() else { return Arc::default() };
    if let Some((of, d)) = kept.as_ref()
        && *of == files
    {
        return d.clone();
    }
    let mut d = Dictionary::default();
    #[cfg(not(target_arch = "wasm32"))]
    for f in files.iter().take(50) {
        let read = |p: &str| std::fs::metadata(p).ok().filter(|m| m.is_file() && m.len() as usize <= MOST_BYTES).and_then(|_| std::fs::read(p).ok());
        let Some(words) = read(f) else { continue };
        let aff = f.strip_suffix(".dic").and_then(|b| read(&format!("{b}.aff")));
        d.add(&words, aff.as_deref());
    }
    let d = Arc::new(d);
    *kept = Some((files, d.clone()));
    d
}

/// The system's dictionaries and the person's own.
fn dictionaries(rules: &SpellRules) -> (Arc<Dictionary>, Arc<Dictionary>) {
    static SYSTEM: Mutex<Kept> = Mutex::new(None);
    static OWN: Mutex<Kept> = Mutex::new(None);
    (read_all(&SYSTEM, system_files(&rules.languages)), read_all(&OWN, rules.files.clone()))
}

fn is_address(token: &str) -> bool {
    let t = token.trim_matches(|c: char| !c.is_alphanumeric());
    if t.contains("://") || t.contains('@') || t.contains('\\') || t.starts_with("www.") {
        return true;
    }
    // `plano.vcraft`, `ejemplo.com/ruta`: a dot or a slash path between letters.
    let dotted = t.split('.').count() > 1 && t.split('.').all(|p| p.chars().next().is_some_and(char::is_alphanumeric));
    dotted || t.matches('/').count() > 1
}

/// What to look at in a text.
pub fn check(text: &str, rules: &SpellRules, own: &[String]) -> Vec<Mistake> {
    let (system, mine) = dictionaries(rules);
    check_with(text, rules, own, &system, &mine)
}

fn check_with(text: &str, rules: &SpellRules, own: &[String], system: &Dictionary, mine: &Dictionary) -> Vec<Mistake> {
    let mut out: Vec<Mistake> = Vec::new();
    // Without a dictionary of the language there is nothing to compare with.
    let some = !system.is_empty() || !mine.is_empty();
    let accepted = |w: &str| own.iter().chain(&rules.words).any(|o| o.to_lowercase() == w) || system.has(w) || mine.has(w);
    let mut before: Option<(Range<usize>, String)> = None;
    let mut at = 0;
    for token in text.split_inclusive(char::is_whitespace) {
        let start = at;
        at += token.len();
        let address = is_address(token.trim_end());
        let mut from: Option<usize> = None;
        for (i, c) in token.char_indices().chain([(token.len(), ' ')]) {
            let part = c.is_alphanumeric() || (matches!(c, '\'' | '’') && from.is_some());
            match (part, from) {
                (true, None) => from = Some(i),
                (false, Some(f)) => {
                    from = None;
                    let Some(raw) = token.get(f..i) else { continue };
                    let word = raw.trim_end_matches(['\'', '’']);
                    let range = start + f..start + f + word.len();
                    let low = word.to_lowercase().replace('’', "'");
                    let mut add = |kind, better| out.push(Mistake { range: range.clone(), kind, word: word.to_string(), better });
                    let letters = word.chars().any(char::is_alphabetic);
                    let twice = before.as_ref().is_some_and(|(r, w)| {
                        *w == low
                            && letters
                            && word.chars().count() > 1
                            && text.get(r.end..range.start).is_some_and(|g| g.chars().all(char::is_whitespace))
                    });
                    if twice && rules.repeated {
                        add("repeated", None);
                    }
                    before = Some((range.clone(), low.clone()));
                    if !letters || word.chars().count() < 2 || (address && rules.skip_addresses) {
                        continue;
                    }
                    let upper = word.chars().count() > 1 && !word.chars().any(char::is_lowercase);
                    let french = rules.french_capitals && rules.languages.iter().any(|l| l.starts_with("fr"));
                    if upper
                        && french
                        && let Some(a) = system.accented.get(&low).or_else(|| mine.accented.get(&low)).filter(|_| !accepted(&low))
                    {
                        add("accent", Some(a.to_uppercase()));
                        continue;
                    }
                    if upper && rules.skip_upper {
                        continue;
                    }
                    let own_word = own.iter().chain(&rules.words).any(|o| o.to_lowercase() == low);
                    if let Some(b) = preferred(&low, rules).filter(|_| !own_word) {
                        add("form", Some(b));
                        continue;
                    }
                    let numbers = word.chars().any(char::is_numeric);
                    // One capital at the beginning is taken for a name.
                    let name = !upper && word.chars().any(char::is_uppercase);
                    if some && !name && !(numbers && rules.skip_numbers) && !accepted(&low) {
                        add("unknown", None);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Words to put instead of a mistake.
pub fn suggestions(m: &Mistake, rules: &SpellRules) -> Vec<String> {
    if m.better.is_some() || m.kind == "repeated" {
        return m.better.clone().into_iter().collect();
    }
    let (system, mine) = dictionaries(rules);
    let low = m.word.to_lowercase();
    let mut out = system.suggest(&low, 5);
    if !rules.main_only {
        out.extend(rules.words.iter().filter(|w| plain(&w.to_lowercase()) == plain(&low)).cloned());
        out.extend(mine.suggest(&low, 5));
    }
    out.dedup();
    out.truncate(5);
    out
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpellParams {
    /// Words to accept (added to the document's dictionary).
    #[serde(default)]
    pub accept: Vec<String>,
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
    let (system, mine) = dictionaries(&s.spell);
    let mut issues = Vec::new();
    for pg in &s.doc.pages {
        for sh in pg.shapes.values() {
            let text = s.doc.text(sh);
            for x in check_with(text, &s.spell, &own, &system, &mine) {
                let message = match (x.kind, &x.better) {
                    ("repeated", _) => format!("palabra repetida «{0} {0}»", x.word),
                    (_, Some(b)) => format!("«{}»: se prefiere «{b}»", x.word),
                    _ => format!("«{}» no está en el diccionario", x.word),
                };
                let suggest = if issues.len() < 200 { suggestions(&x, &s.spell) } else { Vec::new() };
                issues.push(json!({"page": pg.id, "id": sh.id.0, "kind": x.kind, "word": x.word, "message": message, "suggestions": suggest}));
            }
            if text.contains("  ") {
                issues.push(json!({"page": pg.id, "id": sh.id.0, "kind": "spaces", "message": "espacios dobles"}));
            }
        }
    }
    let words = system.len() + mine.len();
    let dictionary = if words == 0 { "none (only repeated words and spacing are checked)" } else { "system" };
    Ok(json!({"issues": issues, "dictionary": dictionary, "words": words}))
}

pub fn register(r: &mut Registry) {
    r.add(
        m("review.spelling", "Spelling", "Ortografía", "Review", "Proofing").doc(
            "Repeated words and spacing always; unknown words against the system's own dictionaries (VISIOCRAFT_DICT, /usr/share/dict, hunspell) and the person's, when present.",
        ),
        spelling,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str, rules: &SpellRules, d: &Dictionary) -> Vec<(String, &'static str)> {
        check_with(text, rules, &[], d, &Dictionary::default()).into_iter().map(|m| (m.word, m.kind)).collect()
    }

    #[test]
    fn a_dictionary_with_endings_knows_the_words_they_make() {
        let mut d = Dictionary::default();
        let aff = "SET UTF-8\nSFX A Y 2\nSFX A ar ando ar\nSFX A 0 s [aeiou]\nPFX B Y 1\nPFX B 0 re .\n";
        d.add("4\nrevisar/A\nnota/A\nhacer/B\ncódigo\n".as_bytes(), Some(aff.as_bytes()));
        for w in ["revisar", "revisando", "notas", "rehacer", "código"] {
            assert!(d.has(w), "{w}");
        }
        for w in ["revisars", "rerevisar", "codigo", "notando"] {
            assert!(!d.has(w), "{w}");
        }
        assert_eq!(d.suggest("codigo", 5).first().map(String::as_str), Some("código"));
        assert!(d.suggest("ntoa", 5).contains(&"nota".to_string()));
        // Another encoding, declared; and garbage.
        let mut l = Dictionary::default();
        l.add(b"1\nse\xf1al\n", Some(b"SET ISO8859-1\n"));
        assert!(l.has("señal"));
        l.add(&[0xff; 300], Some(b"SFX\nSFX A\nSFX A Y\nSFX A [ ]] [[^\nAF 0\nPFX  0 0 .\n"));
        let _ = l.has("ñandú");
    }

    #[test]
    fn each_rule_can_be_turned_off() {
        let mut d = Dictionary::default();
        d.add("ver\nel\nplano\nen\nétat\n".as_bytes(), None);
        let text = "ver el el PLNAO en www.ejmplo.com plno2 xyz";
        let all = SpellRules::default();
        assert_eq!(kinds(text, &all, &d), [("el".to_string(), "repeated"), ("xyz".to_string(), "unknown")]);
        let none = SpellRules { skip_upper: false, skip_numbers: false, skip_addresses: false, repeated: false, ..SpellRules::default() };
        let words: Vec<String> = kinds(text, &none, &d).into_iter().map(|w| w.0).collect();
        assert_eq!(words, ["PLNAO", "www", "ejmplo", "com", "plno2", "xyz"]);
        let fr = SpellRules { french_capitals: true, languages: vec!["fr-FR".into()], ..SpellRules::default() };
        assert_eq!(kinds("ETAT", &fr, &d), [("ETAT".to_string(), "accent")]);
        assert!(kinds("ETAT", &all, &d).is_empty());
    }

    #[test]
    fn the_preferred_forms_of_each_language() {
        let none = Dictionary::default();
        let tu = SpellRules { spanish: "tuteo".into(), ..SpellRules::default() };
        assert_eq!(kinds("Si tenés dudas", &tu, &none), [("tenés".to_string(), "form")]);
        assert!(kinds("Si tienes dudas", &tu, &none).is_empty());
        assert!(kinds("Si tenés dudas", &SpellRules::default(), &none).is_empty(), "both are fine");
        let vos = SpellRules { spanish: "voseo".into(), ..SpellRules::default() };
        assert_eq!(kinds("Si tienes dudas", &vos, &none).len(), 1);
        let pt = SpellRules { portuguese: "new".into(), languages: vec!["pt-BR".into()], ..SpellRules::default() };
        assert_eq!(kinds("uma idéia", &pt, &none).len(), 1);
        let not = SpellRules { portuguese: "new".into(), ..SpellRules::default() };
        assert!(kinds("uma idéia", &not, &none).is_empty(), "only in the languages one writes in");
    }
}
