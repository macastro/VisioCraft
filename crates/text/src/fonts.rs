//! The computer's own fonts, by family name. Only the file headers are read to list them; a
//! font is loaded the first time some text uses it. A family that isn't installed is replaced by
//! a metric-compatible one if there is one, else by the built-in face. The web build has only the
//! built-in one.

use std::cell::RefCell;
use std::collections::HashMap;

use ab_glyph::{Font, FontRef};
use visiocraft_geom::kurbo::{BezPath, Point};

/// The built-in family.
pub const BUILT_IN: &str = "Ubuntu";

/// Families with the same widths, tried in order when the first isn't installed.
const EQUIVALENTS: &[(&str, &[&str])] = &[
    ("calibri", &["Carlito"]),
    ("cambria", &["Caladea"]),
    ("arial", &["Liberation Sans", "Arimo"]),
    ("helvetica", &["Arial", "Liberation Sans"]),
    ("times new roman", &["Liberation Serif", "Tinos"]),
    ("courier new", &["Liberation Mono", "Cousine"]),
];

thread_local! {
    static FACES: RefCell<HashMap<String, Option<FontRef<'static>>>> = RefCell::new(HashMap::new());
}

/// The face of a family (the built-in one for an empty or unknown name).
pub fn face_of(font: &str) -> Option<FontRef<'static>> {
    if font.is_empty() || font.eq_ignore_ascii_case(BUILT_IN) {
        return crate::face();
    }
    FACES.with(|faces| {
        let mut faces = faces.borrow_mut();
        if let Some(f) = faces.get(font) {
            return f.clone();
        }
        let key = font.to_lowercase();
        let mut found = system::load(&key);
        for (_, same) in EQUIVALENTS.iter().filter(|e| e.0 == key) {
            for name in same.iter() {
                found = found.or_else(|| system::load(&name.to_lowercase()));
            }
        }
        let face = found.or_else(crate::face);
        if faces.len() > 256 {
            faces.clear();
        }
        faces.insert(font.to_string(), face.clone());
        face
    })
}

/// The outline of a family's own name written in its own letters, for a list to choose from.
/// Nothing is kept: a list shows hundreds. `None` when the family lacks some of the letters
/// (those of symbols).
pub fn sample(family: &str, size: f64) -> Option<BezPath> {
    let at = Point::new(0.0, 0.0);
    if family.eq_ignore_ascii_case(BUILT_IN) {
        let f = crate::face()?;
        return Some(crate::outline_with(&f, family, size, at));
    }
    let f = system::read(&family.to_lowercase())?;
    let has = |c: char| {
        let g = f.glyph_id(c);
        g.0 != 0 && f.outline(g).is_some_and(|o| !o.curves.is_empty())
    };
    family.chars().all(|c| c.is_whitespace() || has(c)).then(|| crate::outline_with(&f, family, size, at))
}

/// The families a text can use: the built-in one and the computer's, in alphabetical order.
pub fn families() -> Vec<String> {
    let mut out: Vec<String> = system::names();
    if !out.iter().any(|f| f.eq_ignore_ascii_case(BUILT_IN)) {
        out.push(BUILT_IN.to_string());
    }
    out.sort_by_key(|f| f.to_lowercase());
    out
}

#[cfg(target_arch = "wasm32")]
mod system {
    pub fn load(_family: &str) -> Option<ab_glyph::FontRef<'static>> {
        None
    }
    pub fn read(_family: &str) -> Option<ab_glyph::FontVec> {
        None
    }
    pub fn names() -> Vec<String> {
        Vec::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod system {
    use std::collections::{BTreeMap, HashMap};
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom};
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};

    use ab_glyph::FontRef;

    const MAX_FILES: usize = 6_000;
    const MAX_FONT: u64 = 64 * 1024 * 1024;
    /// Fonts kept loaded at most.
    const MAX_LOADED: usize = 96;

    fn folders() -> Vec<PathBuf> {
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
        let mut v = Vec::new();
        if let Some(w) = var("WINDIR") {
            v.push(w.join("Fonts"));
        }
        if let Some(l) = var("LOCALAPPDATA") {
            v.push(l.join("Microsoft/Windows/Fonts"));
        }
        if let Some(h) = var("HOME") {
            v.extend([h.join(".fonts"), h.join(".local/share/fonts"), h.join("Library/Fonts")]);
        }
        v.extend(["/usr/share/fonts", "/usr/local/share/fonts", "/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from));
        v
    }

    fn files() -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack: Vec<(PathBuf, usize)> = folders().into_iter().map(|f| (f, 0)).collect();
        while let Some((dir, depth)) = stack.pop() {
            let Ok(list) = std::fs::read_dir(&dir) else { continue };
            for e in list.flatten() {
                let p = e.path();
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    if depth < 4 {
                        stack.push((p, depth + 1));
                    }
                    continue;
                }
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                if matches!(ext.as_str(), "ttf" | "otf" | "ttc") && out.len() < MAX_FILES {
                    out.push(p);
                }
            }
        }
        out.sort();
        out
    }

    pub(super) fn u16_at(b: &[u8], i: usize) -> Option<usize> {
        Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize)
    }
    pub(super) fn u32_at(b: &[u8], i: usize) -> Option<u64> {
        Some(u64::from(u32::from_be_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?])))
    }

    fn read_at(f: &mut File, at: u64, len: usize) -> Option<Vec<u8>> {
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut b = Vec::new();
        f.take(len as u64).read_to_end(&mut b).ok()?;
        Some(b)
    }

    /// Family and style from a `name` table.
    pub(super) fn parse_names(b: &[u8]) -> Option<(String, String)> {
        let count = u16_at(b, 2)?.min(2_000);
        let strings = u16_at(b, 4)?;
        // For each name: how good its record is, and its text.
        let mut best: HashMap<usize, (u8, String)> = HashMap::new();
        for i in 0..count {
            let r = 6 + i * 12;
            let (Some(platform), Some(lang), Some(id)) = (u16_at(b, r), u16_at(b, r + 4), u16_at(b, r + 6)) else { break };
            if !matches!(id, 1 | 2 | 16 | 17) || !matches!(platform, 0 | 3) {
                continue;
            }
            let (Some(len), Some(at)) = (u16_at(b, r + 8), u16_at(b, r + 10)) else { break };
            let Some(raw) = b.get(strings + at..strings + at + len) else { continue };
            let wide: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
            let text = String::from_utf16_lossy(&wide).trim().to_string();
            let good = if platform == 3 && lang == 0x409 { 2 } else { 1 };
            if !text.is_empty() && best.get(&id).is_none_or(|x| x.0 < good) {
                best.insert(id, (good, text));
            }
        }
        let family = best.get(&16).or_else(|| best.get(&1))?.1.clone();
        let style = best.get(&17).or_else(|| best.get(&2)).map(|x| x.1.clone()).unwrap_or_default();
        Some((family, style))
    }

    fn names_of(p: &Path) -> Option<(String, String)> {
        let mut f = File::open(p).ok()?;
        let head = read_at(&mut f, 0, 16)?;
        let start = if head.starts_with(b"ttcf") { u32_at(&head, 12)? } else { 0 };
        let head = read_at(&mut f, start, 12)?;
        let n = u16_at(&head, 4)?.min(128);
        let dir = read_at(&mut f, start + 12, n * 16)?;
        let rec = dir.as_chunks::<16>().0.iter().find(|r| r.starts_with(b"name"))?;
        let (at, len) = (u32_at(rec, 8)?, u32_at(rec, 12)?);
        parse_names(&read_at(&mut f, at, len.min(1 << 20) as usize)?)
    }

    /// Family (lower case) → its name and the file of its regular style.
    fn index() -> &'static BTreeMap<String, (String, PathBuf)> {
        static INDEX: OnceLock<BTreeMap<String, (String, PathBuf)>> = OnceLock::new();
        INDEX.get_or_init(|| {
            let mut found: BTreeMap<String, (u8, String, PathBuf)> = BTreeMap::new();
            for p in files() {
                let Some((family, style)) = names_of(&p) else { continue };
                if family.starts_with('.') || family.chars().count() > 80 {
                    continue;
                }
                let rank = match style.to_lowercase().as_str() {
                    "regular" | "normal" | "roman" => 0,
                    "book" | "medium" | "" => 1,
                    _ => 2,
                };
                let key = family.to_lowercase();
                if found.get(&key).is_none_or(|x| rank < x.0) {
                    found.insert(key, (rank, family, p));
                }
            }
            found.into_iter().map(|(k, (_, n, p))| (k, (n, p))).collect()
        })
    }

    pub fn names() -> Vec<String> {
        index().values().map(|v| v.0.clone()).collect()
    }

    /// A family's file, read for this once.
    pub fn read(family: &str) -> Option<ab_glyph::FontVec> {
        let path = index().get(family).map(|x| x.1.clone())?;
        if std::fs::metadata(&path).ok()?.len() > MAX_FONT {
            return None;
        }
        ab_glyph::FontVec::try_from_vec(std::fs::read(path).ok()?).ok()
    }

    pub fn load(family: &str) -> Option<FontRef<'static>> {
        static LOADED: OnceLock<Mutex<HashMap<String, Option<&'static [u8]>>>> = OnceLock::new();
        let mut loaded = LOADED.get_or_init(Default::default).lock().ok()?;
        let bytes = match loaded.get(family) {
            Some(b) => *b,
            None => {
                let path = index().get(family).map(|x| x.1.clone());
                let fits = |p: &PathBuf| std::fs::metadata(p).is_ok_and(|m| m.len() <= MAX_FONT);
                // Kept for as long as the program runs, like the built-in one.
                let bytes: Option<&'static [u8]> = path
                    .filter(|p| loaded.len() < MAX_LOADED && fits(p))
                    .and_then(|p| std::fs::read(p).ok())
                    .map(|b| -> &'static [u8] { Box::leak(b.into_boxed_slice()) });
                loaded.insert(family.to_string(), bytes);
                bytes
            }
        };
        FontRef::try_from_slice(bytes?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_families_fall_back_and_the_list_has_the_built_in_one() {
        assert!(face_of("No existe esta fuente").is_some());
        let w = crate::measure_in("No existe esta fuente", "Hola", 0.2);
        assert!((w - crate::measure("Hola", 0.2)).abs() < 1e-12);
        let all = families();
        assert!(all.iter().any(|f| f == BUILT_IN));
        // Those listed can be used.
        for f in all.iter().take(5) {
            assert!(crate::measure_in(f, "Hola", 0.2).is_finite());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_damaged_name_table_is_not_read_past_its_end() {
        assert!(system::parse_names(&[]).is_none());
        assert!(system::parse_names(&[0, 0, 255, 255, 0, 6]).is_none());
        let mut b = vec![0, 0, 0, 1, 0, 18, 0, 3, 0, 1, 4, 9, 0, 1, 0, 200, 0, 0];
        assert!(system::parse_names(&b).is_none(), "a string longer than the table");
        b[15] = 2;
        b.extend([0, b'A']);
        assert_eq!(system::parse_names(&b), Some(("A".into(), String::new())));
        assert!(system::u32_at(&[1, 2, 3], 0).is_none());
    }
}
