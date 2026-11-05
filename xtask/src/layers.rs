//! Dependency layering (plan §3.2): a crate may only depend on crates of a lower layer (or
//! earlier in an explicit intra-layer chain); UI toolkits only at L6; the network only at L6.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// Package name (without `visiocraft-`) → layer. `None` = exempt (apps, tooling).
pub const TABLE: &[(&str, Option<u8>)] = &[
    ("geom", Some(0)),
    ("color", Some(0)),
    ("units", Some(0)),
    ("doc", Some(1)),
    ("text", Some(1)),
    ("cells", Some(2)),
    ("graph", Some(2)),
    ("autolayout", Some(2)),
    ("pathops", Some(2)),
    ("collab", Some(2)),
    ("plugin", Some(2)),
    ("render", Some(3)),
    ("formats", Some(3)),
    ("export", Some(4)),
    ("engine", Some(5)),
    ("mcp", Some(6)),
    ("ai", Some(6)),
    ("collab-net", Some(6)),
    ("ui-egui", Some(6)),
    ("visiocraft", None),
    ("cli", None),
    ("web", None),
    ("server", None),
    ("xtask", None),
];

/// Same-layer edges allowed: earlier entries may be used by later ones.
pub const INTRA: &[&[&str]] = &[
    &["doc", "text"],
    &["cells", "graph", "autolayout"],
    &["pathops", "graph"],
    &["render", "formats"],
    &["ai", "ui-egui"],
    &["ai", "mcp"],
    &["collab-net", "ui-egui"],
];

pub const UI_CRATES: &[&str] = &["egui", "eframe", "winit", "egui_kittest", "rfd", "arboard"];
pub const NET_CRATES: &[&str] = &["ureq", "tungstenite", "reqwest", "hyper", "tokio"];

pub fn short(name: &str) -> &str {
    name.strip_prefix("visiocraft-").unwrap_or(name)
}

fn layer(name: &str) -> Result<Option<u8>, String> {
    let s = short(name);
    TABLE.iter().find(|(n, _)| *n == s).map(|(_, l)| *l).ok_or_else(|| format!("crate `{name}` is missing from the layer table"))
}

fn intra_ok(from: &str, to: &str) -> bool {
    INTRA.iter().any(|chain| match (chain.iter().position(|n| *n == short(from)), chain.iter().position(|n| *n == short(to))) {
        (Some(f), Some(t)) => t < f,
        _ => false,
    })
}

/// Checks one edge; `Err` explains the violation.
pub fn edge(from: &str, to: &str, workspace: bool) -> Result<(), String> {
    let Some(fl) = layer(from)? else { return Ok(()) };
    if workspace {
        let Some(tl) = layer(to)? else { return Err(format!("{from} (L{fl}) depends on app/tool {to}")) };
        if tl > fl || (tl == fl && !intra_ok(from, to)) {
            return Err(format!("{from} (L{fl}) must not depend on {to} (L{tl})"));
        }
    } else {
        if fl < 6 && UI_CRATES.contains(&to) {
            return Err(format!("{from} (L{fl}) must not depend on UI crate {to}"));
        }
        if fl < 6 && NET_CRATES.contains(&to) {
            return Err(format!("{from} (L{fl}) must not depend on network crate {to}"));
        }
    }
    Ok(())
}

pub fn check(root: &Path) -> Result<(), String> {
    eprintln!("== layers");
    let out = Command::new(super::cargo())
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    let meta: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata json: {e}"))?;
    let pkgs = meta.get("packages").and_then(Value::as_array).cloned().unwrap_or_default();
    let names: Vec<String> = pkgs.iter().filter_map(|p| p.get("name").and_then(Value::as_str).map(String::from)).collect();
    let mut errors = Vec::new();
    for p in &pkgs {
        let from = p.get("name").and_then(Value::as_str).unwrap_or("");
        if let Err(e) = layer(from) {
            errors.push(e);
            continue;
        }
        for d in p.get("dependencies").and_then(Value::as_array).into_iter().flatten() {
            if d.get("kind").and_then(Value::as_str) == Some("dev") {
                continue;
            }
            let to = d.get("name").and_then(Value::as_str).unwrap_or("");
            if let Err(e) = edge(from, to, names.iter().any(|n| n == to)) {
                errors.push(e);
            }
        }
    }
    if errors.is_empty() {
        eprintln!("   {} crates layered correctly", names.len());
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::edge;

    #[test]
    fn rules() {
        assert!(edge("visiocraft-doc", "visiocraft-geom", true).is_ok());
        assert!(edge("visiocraft-geom", "visiocraft-doc", true).is_err());
        assert!(edge("visiocraft-engine", "egui", false).is_err());
        assert!(edge("visiocraft-ui-egui", "egui", false).is_ok());
        assert!(edge("visiocraft-engine", "ureq", false).is_err());
        assert!(edge("visiocraft-graph", "visiocraft-cells", true).is_ok());
        assert!(edge("visiocraft-cells", "visiocraft-graph", true).is_err());
    }
}
