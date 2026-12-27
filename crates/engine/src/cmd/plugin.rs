//! WASM plugins: install, list, run (in the sandbox of `visiocraft-plugin`), remove. A plugin
//! answers with commands; they run here as one undo step, minus the ones plugins may never run.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::names;

use super::NoParams;
use crate::registry::{Registry, m};
use crate::{CmdError, Session, fail};

/// Commands a plugin can't run.
const BLOCKED: &[&str] = &["file.", "plugin.", "collab.", "history.", "ai.", "prefs.", "shape.runAction"];

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InstallParams {
    pub name: String,
    /// A `.wasm` file (native) …
    #[serde(default)]
    pub path: Option<String>,
    /// … or its bytes in base64.
    #[serde(default)]
    pub base64: Option<String>,
    /// Also keep it in the user's plugin folder (native).
    #[serde(default)]
    pub persist: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunParams {
    pub name: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NameParam {
    pub name: String,
}

fn clean_name(n: &str) -> Result<String, CmdError> {
    let n: String = n.trim().chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(64).collect();
    if n.is_empty() { Err(CmdError::Params("plugin name: letters, digits, - and _".into())) } else { Ok(n) }
}

/// The user's plugin folder (`VISIOCRAFT_PLUGINS`, or the platform's config folder).
#[cfg(not(target_arch = "wasm32"))]
pub fn plugin_dir() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Some(d) = std::env::var_os("VISIOCRAFT_PLUGINS") {
        return Some(PathBuf::from(d));
    }
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("VisioCraft").join("plugins"));
    }
    if cfg!(target_os = "macos") {
        return std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/VisioCraft/plugins"));
    }
    let base =
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("visiocraft").join("plugins"))
}

/// Loads plugins from the user's folder that aren't loaded yet.
fn load_dir(s: &mut Session) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = plugin_dir()
        && let Ok(rd) = std::fs::read_dir(dir)
    {
        for e in rd.flatten().take(256) {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("wasm") {
                continue;
            }
            let Some(name) = p.file_stem().and_then(|x| x.to_str()).and_then(|n| clean_name(n).ok()) else { continue };
            if s.plugins.contains_key(&name) {
                continue;
            }
            if let Ok(b) = std::fs::read(&p)
                && visiocraft_plugin::validate(&b, &visiocraft_plugin::Limits::default()).is_ok()
            {
                s.plugins.insert(name, b);
            }
        }
    }
    let _ = s;
}

/// What a plugin sees: the current page in brief, the selection and its parameters.
fn input(s: &Session, params: Value) -> Value {
    let Some(page) = s.page() else { return json!({"params": params}) };
    let shapes: Vec<Value> = page
        .shapes
        .values()
        .take(20_000)
        .map(|sh| {
            let data: serde_json::Map<String, Value> = sh
                .cells
                .iter()
                .filter(|(k, _)| k.starts_with("Prop.") && !k.ends_with(".Label"))
                .map(|(k, c)| (k.trim_start_matches("Prop.").to_string(), json!(c.value.text())))
                .collect();
            json!({
                "id": sh.id.0, "master": sh.master, "kind": format!("{:?}", sh.kind).to_lowercase(), "text": s.doc.text(sh),
                "x": s.doc.num(sh, names::PIN_X), "y": s.doc.num(sh, names::PIN_Y),
                "width": s.doc.num(sh, names::WIDTH), "height": s.doc.num(sh, names::HEIGHT),
                "from": sh.begin_glue.map(|g| g.shape.0), "to": sh.end_glue.map(|g| g.shape.0), "data": data,
            })
        })
        .collect();
    json!({
        "params": params,
        "page": {"id": page.id, "name": page.name, "width": page.width, "height": page.height, "scale": page.scale.ratio()},
        "selection": s.selection.iter().map(|i| i.0).collect::<Vec<_>>(),
        "shapes": shapes,
    })
}

pub fn register(r: &mut Registry) {
    r.add(m("plugin.install", "Install Plugin", "Instalar complemento", "Developer", "Code"), |s, p: InstallParams| {
        let name = clean_name(&p.name)?;
        let bytes = match (&p.path, &p.base64) {
            (Some(path), _) => crate::cmd::file::read_file(path)?,
            (None, Some(b)) => {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD.decode(b.as_bytes()).map_err(|e| CmdError::Params(e.to_string()))?
            }
            _ => return fail("give `path` or `base64`"),
        };
        visiocraft_plugin::validate(&bytes, &visiocraft_plugin::Limits::default()).map_err(|e| CmdError::Params(e.to_string()))?;
        #[cfg(not(target_arch = "wasm32"))]
        if p.persist.unwrap_or(true)
            && let Some(dir) = plugin_dir()
        {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join(format!("{name}.wasm")), &bytes);
        }
        let _ = p.persist;
        let size = bytes.len();
        s.plugins.insert(name.clone(), bytes);
        Ok(json!({"installed": name, "bytes": size}))
    });
    r.add(m("plugin.list", "Plugins", "Complementos", "Developer", "Code").ro(), |s, _: NoParams| {
        load_dir(s);
        Ok(json!({"plugins": s.plugins.iter().map(|(k, v)| json!({"name": k, "bytes": v.len(), "on": !s.plugins_off.contains(k)})).collect::<Vec<_>>()}))
    });
    r.add(m("plugin.remove", "Remove Plugin", "Quitar complemento", "Developer", "Code"), |s, p: NameParam| {
        let name = clean_name(&p.name)?;
        if s.plugins.remove(&name).is_none() {
            return fail(format!("no plugin `{name}`"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = plugin_dir() {
            let _ = std::fs::remove_file(dir.join(format!("{name}.wasm")));
        }
        Ok(json!({"removed": name}))
    });
    r.add(
        m("plugin.run", "Run Plugin", "Ejecutar complemento", "Developer", "Code")
            .doc("Runs a WASM plugin in the sandbox; the commands it answers run as one undo step (no file, plugin, collaboration or assistant commands)."),
        |s, p: RunParams| {
            load_dir(s);
            let name = clean_name(&p.name)?;
            if s.plugins_off.contains(&name) {
                return fail(format!("the plugin `{name}` is turned off"));
            }
            let Some(bytes) = s.plugins.get(&name).cloned() else { return fail(format!("no plugin `{name}` (plugin.list)")) };
            let inp = input(s, p.params);
            let out = visiocraft_plugin::run(&bytes, &inp, &visiocraft_plugin::Limits::default()).map_err(|e| CmdError::Failed(e.to_string()))?;
            let mut ran = 0;
            let mut results = Vec::new();
            for call in out.answer.commands.iter().take(10_000) {
                if BLOCKED.iter().any(|b| call.id.starts_with(b)) {
                    return fail(format!("plugins can't run `{}`", call.id));
                }
                let params = if call.params.is_null() { json!({}) } else { call.params.clone() };
                results.push(s.run(&call.id, &params)?);
                ran += 1;
            }
            Ok(json!({"plugin": name, "ran": ran, "results": results, "message": out.answer.message, "result": out.answer.result, "log": out.log, "fuel": out.fuel_used}))
        },
    );
}
