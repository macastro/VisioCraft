//! VisioCraft plugins (L2): WebAssembly modules run in a sandbox (wasmi, a pure-Rust
//! interpreter) with a fuel budget and a memory cap. A plugin can't touch files, the network or
//! the clock: it receives JSON and answers JSON — usually a list of commands for the engine to
//! run (which the engine filters).
//!
//! ABI (see `docs/plugins.md`):
//! - export `memory`, `alloc(len: i32) -> i32` and `run(ptr: i32, len: i32) -> i64`
//!   (the result packs `ptr << 32 | len` of the UTF-8 JSON answer);
//! - optional import `env.log(ptr: i32, len: i32)` to write to the plugin log.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasmi::{Caller, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

/// Limits of one run.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Instructions (roughly) a run may execute.
    pub fuel: u64,
    /// Linear memory cap in bytes.
    pub memory: usize,
    /// Largest module accepted.
    pub module_bytes: usize,
    /// Largest answer accepted.
    pub output_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { fuel: 200_000_000, memory: 64 * 1024 * 1024, module_bytes: 16 * 1024 * 1024, output_bytes: 8 * 1024 * 1024 }
    }
}

/// What a plugin answers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    /// Commands to run, in order, as one undo step.
    #[serde(default)]
    pub commands: Vec<Call>,
    /// A message for the user.
    #[serde(default)]
    pub message: Option<String>,
    /// Any other result.
    #[serde(default)]
    pub result: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub id: String,
    #[serde(default)]
    pub params: Value,
}

/// A run's outcome.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub answer: Answer,
    pub log: String,
    pub fuel_used: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("invalid plugin: {0}")]
    Invalid(String),
    #[error("the plugin ran out of fuel (took too long)")]
    OutOfFuel,
    #[error("the plugin failed: {0}")]
    Trap(String),
    #[error("bad answer from the plugin: {0}")]
    Answer(String),
}

struct Host {
    limits: StoreLimits,
    log: String,
}

fn invalid(e: impl std::fmt::Display) -> PluginError {
    PluginError::Invalid(e.to_string())
}

/// Checks that bytes are a loadable plugin with the expected exports.
pub fn validate(bytes: &[u8], limits: &Limits) -> Result<(), PluginError> {
    if bytes.len() > limits.module_bytes {
        return Err(PluginError::Invalid("module too large".into()));
    }
    let engine = Engine::new(&Config::default());
    let module = Module::new(&engine, bytes).map_err(invalid)?;
    let names: Vec<&str> = module.exports().map(|e| e.name()).collect();
    for need in ["memory", "alloc", "run"] {
        if !names.contains(&need) {
            return Err(PluginError::Invalid(format!("missing export `{need}`")));
        }
    }
    Ok(())
}

/// Runs a plugin with an input JSON.
pub fn run(bytes: &[u8], input: &Value, limits: &Limits) -> Result<Outcome, PluginError> {
    if bytes.len() > limits.module_bytes {
        return Err(PluginError::Invalid("module too large".into()));
    }
    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, bytes).map_err(invalid)?;
    let host = Host { limits: StoreLimitsBuilder::new().memory_size(limits.memory).instances(1).memories(1).tables(4).build(), log: String::new() };
    let mut store = Store::new(&engine, host);
    store.limiter(|h| &mut h.limits);
    store.set_fuel(limits.fuel).map_err(invalid)?;
    let mut linker = <Linker<Host>>::new(&engine);
    linker
        .func_wrap("env", "log", |caller: Caller<'_, Host>, ptr: i32, len: i32| {
            let Some(mem) = caller.get_export("memory").and_then(|e| e.into_memory()) else { return };
            let len = (len.max(0) as usize).min(64 * 1024);
            let mut buf = vec![0u8; len];
            if mem.read(&caller, ptr.max(0) as usize, &mut buf).is_ok() {
                let text = String::from_utf8_lossy(&buf).to_string();
                let mut caller = caller;
                let log = &mut caller.data_mut().log;
                if log.len() < 1024 * 1024 {
                    log.push_str(&text);
                    log.push('\n');
                }
            }
        })
        .map_err(invalid)?;
    let trap = |e: wasmi::Error| -> PluginError {
        let s = e.to_string();
        if s.contains("fuel") { PluginError::OutOfFuel } else { PluginError::Trap(s) }
    };
    let instance = linker.instantiate(&mut store, &module).map_err(trap)?.start(&mut store).map_err(trap)?;
    let memory = instance.get_memory(&store, "memory").ok_or_else(|| PluginError::Invalid("missing export `memory`".into()))?;
    let alloc = instance.get_typed_func::<i32, i32>(&store, "alloc").map_err(invalid)?;
    let run = instance.get_typed_func::<(i32, i32), i64>(&store, "run").map_err(invalid)?;
    let input = serde_json::to_vec(input).map_err(|e| PluginError::Answer(e.to_string()))?;
    let len = i32::try_from(input.len()).map_err(|_| PluginError::Invalid("input too large".into()))?;
    let ptr = alloc.call(&mut store, len).map_err(trap)?;
    memory.write(&mut store, ptr.max(0) as usize, &input).map_err(|e| PluginError::Trap(e.to_string()))?;
    let packed = run.call(&mut store, (ptr, len)).map_err(trap)?;
    let (out_ptr, out_len) = (((packed as u64) >> 32) as usize, (packed as u64 & 0xFFFF_FFFF) as usize);
    if out_len > limits.output_bytes {
        return Err(PluginError::Answer("answer too large".into()));
    }
    let mut out = vec![0u8; out_len];
    memory.read(&store, out_ptr, &mut out).map_err(|e| PluginError::Answer(e.to_string()))?;
    let answer: Answer = if out.iter().all(|b| b.is_ascii_whitespace()) {
        Answer::default()
    } else {
        serde_json::from_slice(&out).map_err(|e| PluginError::Answer(e.to_string()))?
    };
    let fuel_used = limits.fuel.saturating_sub(store.get_fuel().unwrap_or(0));
    let log = std::mem::take(&mut store.data_mut().log);
    Ok(Outcome { answer, log, fuel_used })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin that logs and answers with a fixed command list.
    pub const HELLO: &str = r#"(module
      (import "env" "log" (func $log (param i32 i32)))
      (memory (export "memory") 1)
      (global $top (mut i32) (i32.const 4096))
      (data (i32.const 16) "{\"commands\":[{\"id\":\"shape.add\",\"params\":{\"master\":\"flow.process\",\"text\":\"Desde plugin\"}}],\"message\":\"listo\"}")
      (data (i32.const 1024) "hola desde el plugin")
      (func (export "alloc") (param $n i32) (result i32)
        (local $p i32)
        (local.set $p (global.get $top))
        (global.set $top (i32.add (global.get $top) (local.get $n)))
        (local.get $p))
      (func (export "run") (param $p i32) (param $n i32) (result i64)
        (call $log (i32.const 1024) (i32.const 20))
        (i64.or (i64.shl (i64.const 16) (i64.const 32)) (i64.const 108))))"#;

    const LOOP: &str = r#"(module
      (memory (export "memory") 1)
      (func (export "alloc") (param i32) (result i32) (i32.const 1024))
      (func (export "run") (param i32 i32) (result i64) (loop $l (br $l)) (i64.const 0)))"#;

    const GREEDY: &str = r#"(module
      (memory (export "memory") 1)
      (func (export "alloc") (param i32) (result i32) (i32.const 1024))
      (func (export "run") (param i32 i32) (result i64)
        (drop (memory.grow (i32.const 60000)))
        (if (i32.eq (memory.grow (i32.const 60000)) (i32.const -1)) (then (unreachable)))
        (i64.const 0)))"#;

    #[test]
    fn hello_runs_and_logs() {
        let wasm = wat::parse_str(HELLO).unwrap();
        validate(&wasm, &Limits::default()).unwrap();
        let out = run(&wasm, &serde_json::json!({"command": "x"}), &Limits::default()).unwrap();
        assert_eq!(out.answer.commands.len(), 1, "{out:?}");
        assert_eq!(out.answer.commands[0].id, "shape.add");
        assert_eq!(out.answer.message.as_deref(), Some("listo"));
        assert!(out.log.contains("hola desde el plugin"));
        assert!(out.fuel_used > 0);
    }

    #[test]
    fn sandbox_limits_hold() {
        let looped = wat::parse_str(LOOP).unwrap();
        assert!(matches!(run(&looped, &serde_json::json!({}), &Limits { fuel: 100_000, ..Limits::default() }), Err(PluginError::OutOfFuel)));
        let greedy = wat::parse_str(GREEDY).unwrap();
        assert!(run(&greedy, &serde_json::json!({}), &Limits { memory: 8 * 1024 * 1024, ..Limits::default() }).is_err());
        assert!(validate(b"not wasm", &Limits::default()).is_err());
        let no_exports = wat::parse_str("(module)").unwrap();
        assert!(validate(&no_exports, &Limits::default()).is_err());
    }
}
