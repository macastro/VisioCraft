//! `visiocraft-cli`: VisioCraft without a window.
//!
//! ```text
//! visiocraft-cli convert <in> <out>                 # any readable format → any writable one
//! visiocraft-cli layout <in> [--algo A] [--dir D] --out <out>
//! visiocraft-cli run [--open F | --template T] --cmd 'id={json}'… [--save OUT] [--print]
//! visiocraft-cli commands                           # every command with its schema (JSON)
//! visiocraft-cli parity [--write] [--check]
//! visiocraft-cli mcp                                # MCP server on stdio
//! visiocraft-cli info <in>
//! visiocraft-cli bench [--fast]                     # performance budgets (§1.2)
//! visiocraft-cli graph-bench                        # layout quality metrics
//! ```
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

/// `println!` that never panics when stdout is closed (e.g. piped into `head`).
macro_rules! say {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($t)*);
    }};
}

mod ai;
mod bench;

use std::io::{BufRead, Write};
use std::process::ExitCode;

use serde_json::{Value, json};
use visiocraft_engine::{Session, catalog};

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn has(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = !matches!(a.as_str(), "--write" | "--check" | "--fast" | "--print" | "--subset" | "--json");
            continue;
        }
        out.push(a.clone());
    }
    out
}

fn open(path: &str) -> Result<Session, String> {
    let mut s = Session::new();
    s.run("file.open", &json!({"path": path})).map_err(|e| e.to_string())?;
    Ok(s)
}

fn save(s: &mut Session, path: &str) -> Result<(), String> {
    s.run("file.save", &json!({"path": path})).map(|_| ()).map_err(|e| e.to_string())
}

/// `id={json}` or `id`.
fn parse_cmd(c: &str) -> Result<(String, Value), String> {
    match c.split_once('=') {
        Some((id, p)) => Ok((id.trim().to_string(), serde_json::from_str(p).map_err(|e| format!("{id}: {e}"))?)),
        None => Ok((c.trim().to_string(), Value::Null)),
    }
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn parity(args: &[String]) -> Result<(), String> {
    let s = Session::new();
    let (done, total) = catalog::score(&s.registry);
    say!("parity: {done}/{total} ({:.0} %)", done as f64 * 100.0 / total.max(1) as f64);
    if has(args, "--write") {
        let path = root().join("docs/parity-checklist.md");
        std::fs::write(&path, catalog::checklist(&s.registry)).map_err(|e| e.to_string())?;
        say!("wrote {}", path.display());
    }
    if has(args, "--check") {
        let floor_src = std::fs::read_to_string(root().join("crates/engine/src/tests.rs")).unwrap_or_default();
        let floor: usize = floor_src
            .lines()
            .find_map(|l| l.strip_prefix("pub const PARITY_FLOOR: usize = "))
            .and_then(|v| v.trim_end_matches(';').parse().ok())
            .unwrap_or(0);
        if done < floor {
            return Err(format!("parity {done} is below the floor {floor}"));
        }
    }
    Ok(())
}

fn mcp() -> Result<(), String> {
    let mut server = visiocraft_mcp::Server::new(Session::new());
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if let Some(resp) = server.handle_line(&line) {
            writeln!(out, "{resp}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn run_cmds(args: &[String]) -> Result<(), String> {
    let mut s = match (arg_value(args, "--open"), arg_value(args, "--template")) {
        (Some(p), _) => open(&p)?,
        (None, Some(t)) => {
            let mut s = Session::new();
            s.run("file.new", &json!({"template": t})).map_err(|e| e.to_string())?;
            s
        }
        _ => Session::new(),
    };
    let mut i = 0;
    while i < args.len() {
        if args.get(i).map(String::as_str) == Some("--cmd") {
            let c = args.get(i + 1).ok_or("--cmd needs a value")?;
            let (id, p) = parse_cmd(c)?;
            let v = s.run(&id, &p).map_err(|e| format!("{id}: {e}"))?;
            if has(args, "--print") {
                say!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    if let Some(out) = arg_value(args, "--save") {
        save(&mut s, &out)?;
    }
    Ok(())
}

fn corpus(subset: bool) -> Result<(), String> {
    let results = visiocraft_engine::corpus::run(subset);
    let mut bad = Vec::new();
    for o in &results {
        let ok = o.structure_ok && o.pixel_diff <= visiocraft_engine::corpus::PIXEL_THRESHOLD;
        say!(
            "{:<26} {:>8} bytes  structure {}  pixels {:>6.3} %  {}",
            o.name,
            o.bytes,
            if o.structure_ok { "ok" } else { "DIFF" },
            o.pixel_diff * 100.0,
            if ok { "ok" } else { "FAIL" }
        );
        if !ok {
            bad.push(o.name);
        }
    }
    say!("vsdx corpus: {}/{} scenarios round-trip", results.len() - bad.len(), results.len());
    if bad.is_empty() { Ok(()) } else { Err(format!("failing: {}", bad.join(", "))) }
}

fn real_main() -> Result<(), String> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let cmd = all.first().cloned().unwrap_or_default();
    let args: Vec<String> = all.iter().skip(1).cloned().collect();
    let pos = positional(&args);
    match cmd.as_str() {
        "convert" => {
            let (Some(i), Some(o)) = (pos.first(), pos.get(1)) else { return Err("usage: convert <in> <out>".into()) };
            let mut s = open(i)?;
            save(&mut s, o)
        }
        "render" | "export" => {
            let (Some(i), Some(o)) = (pos.first(), pos.get(1)) else {
                return Err("usage: render <in> <out.png|svg|pdf> [--dpi N] [--page ID]".into());
            };
            let mut s = open(i)?;
            let mut p = json!({"path": o});
            if let Some(d) = arg_value(&args, "--dpi").and_then(|d| d.parse::<f64>().ok()) {
                p["dpi"] = json!(d);
            }
            if let Some(pg) = arg_value(&args, "--page").and_then(|d| d.parse::<u32>().ok()) {
                p["page"] = json!(pg);
            }
            s.run("file.export", &p).map(|_| ()).map_err(|e| e.to_string())
        }
        "layout" => {
            let i = pos.first().ok_or("usage: layout <in> --out <out>")?;
            let mut s = open(i)?;
            let mut p = json!({});
            if let Some(a) = arg_value(&args, "--algo") {
                p["algo"] = json!(a);
            }
            if let Some(d) = arg_value(&args, "--dir") {
                p["direction"] = json!(d);
            }
            let r = s.run("layout.apply", &p).map_err(|e| e.to_string())?;
            say!("{r}");
            save(&mut s, &arg_value(&args, "--out").ok_or("--out is required")?)
        }
        "run" => run_cmds(&args),
        "commands" => {
            say!("{}", serde_json::to_string_pretty(&Session::new().registry.describe()).unwrap_or_default());
            Ok(())
        }
        "info" => {
            let i = pos.first().ok_or("usage: info <in>")?;
            let mut s = open(i)?;
            let v = s.run("diagram.summary", &json!({})).map_err(|e| e.to_string())?;
            say!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            Ok(())
        }
        "parity" => parity(&args),
        "mcp" => mcp(),
        "bench" => bench::run(has(&args, "--fast")),
        "ai" => ai::main(&args),
        "corpus" => corpus(has(&args, "--subset")),
        "visual-diff" => {
            let (Some(a), Some(b)) = (pos.first(), pos.get(1)) else { return Err("usage: visual-diff a.png b.png".into()) };
            let (a, b) = (std::fs::read(a).map_err(|e| e.to_string())?, std::fs::read(b).map_err(|e| e.to_string())?);
            let d = visiocraft_engine::corpus::pixel_diff(&a, &b).ok_or("not PNG files")?;
            say!("{:.3} % of pixels differ", d * 100.0);
            if d > visiocraft_engine::corpus::PIXEL_THRESHOLD { Err("over the threshold".into()) } else { Ok(()) }
        }
        "fuzz" => {
            let n: usize = pos.first().and_then(|x| x.parse().ok()).unwrap_or(2000);
            let mut seeds = visiocraft_formats::fuzz::text_seeds();
            for (_, d) in visiocraft_engine::corpus::scenarios().into_iter().take(3) {
                if let Ok(b) = visiocraft_formats::vsdx::write(&d) {
                    seeds.push(("vsdx", b));
                }
            }
            let ran = visiocraft_formats::fuzz::run(&seeds, n, 0xC0FFEE);
            say!("fuzz: {ran} inputs, no panics");
            Ok(())
        }
        "graph-bench" => bench::graph_bench(),
        "icon" => {
            // `icon out.png [--size N]`, `icon out.ico`, `icon out.icns`: the app icon, drawn in code.
            let out = pos.first().ok_or("usage: icon <out.png|out.ico|out.icns> [--size N]")?;
            let size: u32 = arg_value(&args, "--size").and_then(|v| v.parse().ok()).unwrap_or(256);
            let bytes = match out.rsplit('.').next().unwrap_or("") {
                "ico" => visiocraft_export::app_icon_ico(),
                "icns" => visiocraft_export::app_icon_icns(),
                _ => visiocraft_export::app_icon_png(size),
            }
            .ok_or("could not draw the icon")?;
            std::fs::write(out, bytes).map_err(|e| format!("{out}: {e}"))
        }
        "--version" | "-V" | "version" => {
            say!("visiocraft-cli {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "" | "help" | "--help" | "-h" => {
            say!(
                "visiocraft-cli {} — <convert|layout|run|commands|info|parity|mcp|bench|graph-bench|corpus|fuzz|ai|icon|version> …",
                env!("CARGO_PKG_VERSION")
            );
            Ok(())
        }
        other => Err(format!("unknown subcommand `{other}`")),
    }
}

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
