//! Every asset file (images, fonts, stencils, templates, sounds) must have a row in
//! `ATTRIBUTION.md` naming it, with author, source and licence (plan §2.2).

use std::path::{Path, PathBuf};

const ASSET_EXT: &[&str] =
    &["png", "jpg", "jpeg", "gif", "webp", "svg", "ico", "icns", "ttf", "otf", "woff", "woff2", "wav", "ogg", "mp3", "vcstencil", "vctemplate"];
const SKIP_DIRS: &[&str] = &["target", ".git", "plan", "corpus/out", "dist"];

fn walk(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        if SKIP_DIRS.iter().any(|s| rel == *s || rel.starts_with(&format!("{s}/")) || rel.starts_with("target-")) {
            continue;
        }
        if p.is_dir() {
            walk(&p, root, out);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| ASSET_EXT.contains(&x.to_ascii_lowercase().as_str())) {
            out.push(p);
        }
    }
}

pub fn check(root: &Path) -> Result<(), String> {
    eprintln!("== assets");
    let attribution = std::fs::read_to_string(root.join("ATTRIBUTION.md")).map_err(|e| format!("ATTRIBUTION.md: {e}"))?;
    let mut files = Vec::new();
    walk(root, root, &mut files);
    let missing: Vec<String> = files
        .iter()
        .map(|p| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/"))
        .filter(|rel| !attribution.contains(rel.as_str()))
        .collect();
    if missing.is_empty() {
        eprintln!("   {} asset files attributed", files.len());
        Ok(())
    } else {
        Err(format!("asset files without a row in ATTRIBUTION.md:\n{}", missing.join("\n")))
    }
}
