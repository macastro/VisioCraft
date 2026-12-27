//! API keys: kept on this machine only (owner-only file on Unix), never in drawings, logs or the
//! control channel. Environment variables (`VISIOCRAFT_AI_KEY_<ID>` or the provider's usual one)
//! take precedence. `VISIOCRAFT_PROFILE_DIR` isolates profiles.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::providers::Provider;

pub fn profile_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("VISIOCRAFT_PROFILE_DIR") {
        return PathBuf::from(d);
    }
    #[cfg(windows)]
    if let Some(d) = std::env::var_os("APPDATA") {
        return PathBuf::from(d).join("VisioCraft");
    }
    unix_profile().unwrap_or_else(std::env::temp_dir)
}

fn unix_profile() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("visiocraft"))
}

/// Where earlier versions kept the keys on Windows (which has no `HOME`): read, never written.
fn earlier_paths() -> Vec<PathBuf> {
    if cfg!(windows) && std::env::var_os("VISIOCRAFT_PROFILE_DIR").is_none() {
        unix_profile().into_iter().chain([std::env::temp_dir()]).map(|d| d.join("ai-keys.json")).collect()
    } else {
        Vec::new()
    }
}

fn path() -> PathBuf {
    profile_dir().join("ai-keys.json")
}

fn load_all() -> BTreeMap<String, String> {
    std::iter::once(path())
        .chain(earlier_paths())
        .find_map(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// The key for a provider, if any.
pub fn get(p: &Provider) -> Option<String> {
    let env = format!("VISIOCRAFT_AI_KEY_{}", p.id.to_ascii_uppercase());
    std::env::var(&env)
        .ok()
        .or_else(|| (!p.key_env.is_empty()).then(|| std::env::var(p.key_env).ok()).flatten())
        .or_else(|| load_all().get(p.id).cloned())
        .filter(|k| !k.trim().is_empty())
}

/// Stores a key (an empty key removes it).
pub fn set(provider_id: &str, key: &str) -> std::io::Result<()> {
    let mut all = load_all();
    if key.trim().is_empty() {
        all.remove(provider_id);
    } else {
        all.insert(provider_id.to_string(), key.trim().to_string());
    }
    let p = path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(&p, serde_json::to_string_pretty(&all).unwrap_or_default())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// `sk-…abcd`: enough to recognise a key, never enough to use it.
pub fn masked(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "••••".into();
    }
    let head: String = chars.iter().take(3).collect();
    let tail: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{head}…{tail}")
}
