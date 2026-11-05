//! `cargo xtask <task>`: the project's quality gates and harnesses.
//!
//! Tasks: `ci` (fmt, clippy, tests, layers, assets, wasm, parity floor, fast bench, corpus subset),
//! `layers`, `assets`, `parity`, `wasm`, `bench`, `vsdx-corpus`, `visual-diff`, `ai-eval`,
//! `graph-bench`, `version`, `dist <linux|windows|macos|web>`, `dist-test linux`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod assets;
mod dist;
mod layers;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
}

fn cargo() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

/// Runs a command in the workspace root; `Err` names the step that failed.
fn run(step: &str, args: &[&str]) -> Result<(), String> {
    eprintln!("== {step}: cargo {}", args.join(" "));
    let status = Command::new(cargo()).args(args).current_dir(root()).status().map_err(|e| format!("{step}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{step} failed")) }
}

/// Runs one of the CLI's harness subcommands (bench, corpus, parity, ai-eval) in release-ish mode.
fn cli(step: &str, args: &[&str]) -> Result<(), String> {
    let mut full = vec!["run", "-q", "-p", "visiocraft-cli", "--"];
    full.extend_from_slice(args);
    run(step, &full)
}

fn wasm() -> Result<(), String> {
    // Everything below L6 plus the web app must build for the browser.
    let crates = [
        "visiocraft-geom",
        "visiocraft-color",
        "visiocraft-units",
        "visiocraft-doc",
        "visiocraft-text",
        "visiocraft-cells",
        "visiocraft-graph",
        "visiocraft-autolayout",
        "visiocraft-pathops",
        "visiocraft-collab",
        "visiocraft-render",
        "visiocraft-formats",
        "visiocraft-export",
        "visiocraft-engine",
        "visiocraft-mcp",
        "visiocraft-ui-egui",
        "visiocraft-web",
    ];
    let mut args = vec!["check", "--target", "wasm32-unknown-unknown"];
    for c in &crates {
        args.push("-p");
        args.push(c);
    }
    run("wasm", &args)
}

fn ci() -> Result<(), String> {
    run("fmt", &["fmt", "--all", "--check"])?;
    run("clippy", &["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])?;
    run("test", &["test", "--workspace"])?;
    layers::check(&root())?;
    assets::check(&root())?;
    wasm()?;
    cli("parity floor", &["parity", "--check"])?;
    cli("bench (fast)", &["bench", "--fast"])?;
    cli("vsdx corpus", &["corpus", "--subset"])?;
    eprintln!("== ci: all gates green");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let task = args.first().map(String::as_str).unwrap_or("help");
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let result = match task {
        "ci" => ci(),
        "dist" => dist::dist(rest.first().copied().unwrap_or("linux")),
        "dist-test" => dist::dist_test(rest.first().copied().unwrap_or("linux")),
        "layers" => layers::check(&root()),
        "assets" => assets::check(&root()),
        "wasm" => wasm(),
        "parity" => cli("parity", &[&["parity", "--write"][..], &rest].concat()),
        "bench" => cli("bench", &[&["bench"][..], &rest].concat()),
        "vsdx-corpus" => cli("vsdx corpus", &[&["corpus"][..], &rest].concat()),
        "visual-diff" => cli("visual diff", &[&["visual-diff"][..], &rest].concat()),
        "graph-bench" => cli("graph bench", &[&["graph-bench"][..], &rest].concat()),
        "ai-eval" => cli("ai eval", &[&["ai", "eval"][..], &rest].concat()),
        "version" => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            eprintln!("usage: cargo xtask <ci|layers|assets|wasm|parity|bench|vsdx-corpus|visual-diff|graph-bench|ai-eval|version>");
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
