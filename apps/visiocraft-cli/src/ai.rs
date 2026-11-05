//! `visiocraft-cli ai …`: providers, models, keys, a run on a drawing, and the evaluation bench.

use serde_json::json;
use visiocraft_ai::{Agent, Mode, Outcome, Settings, eval, keys, providers};
use visiocraft_engine::Session;

fn value(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn settings(args: &[String]) -> Result<Settings, String> {
    let provider = value(args, "--provider").unwrap_or_else(|| "openai".into());
    let p = providers::provider(&provider).ok_or_else(|| format!("unknown provider `{provider}` (see `ai providers`)"))?;
    let key = keys::get(p);
    if key.is_none() && !p.local {
        return Err(format!("no key for {}: set VISIOCRAFT_AI_KEY_{} or run `ai key {} <KEY>`", p.name, p.id.to_ascii_uppercase(), p.id));
    }
    Ok(Settings {
        provider: p.id.into(),
        model: value(args, "--model").unwrap_or_default(),
        base_url: value(args, "--base-url"),
        key,
        mode: Mode::parse(&value(args, "--mode").unwrap_or_else(|| "edit".into())),
        max_steps: value(args, "--steps").and_then(|v| v.parse().ok()).unwrap_or(24),
        vision: args.iter().any(|a| a == "--vision"),
        stream: args.iter().any(|a| a == "--stream"),
        text_tools: p.local || args.iter().any(|a| a == "--text-tools"),
        language: value(args, "--lang").unwrap_or_else(|| "es".into()),
        ..Settings::default()
    })
}

pub fn main(args: &[String]) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    let rest: Vec<String> = args.iter().skip(1).cloned().collect();
    match sub {
        "providers" => {
            for p in providers::PROVIDERS {
                let k = keys::get(p).map(|k| keys::masked(&k)).unwrap_or_else(|| if p.local { "local".into() } else { "—".into() });
                say!("{:<11} {:<30} {:<18} {:?} key: {k}", p.id, p.name, p.default_model, p.format);
            }
            Ok(())
        }
        "key" => {
            let (Some(id), Some(k)) = (rest.first(), rest.get(1)) else { return Err("usage: ai key <provider> <KEY> (empty to remove)".into()) };
            keys::set(id, k).map_err(|e| e.to_string())?;
            say!("saved ({})", keys::masked(k));
            Ok(())
        }
        "models" => {
            let p = providers::provider(rest.first().map(String::as_str).unwrap_or("openai")).ok_or("unknown provider")?;
            let mut t = visiocraft_ai::transport::Ureq::default();
            for m in visiocraft_ai::agent::models(p, keys::get(p).as_deref(), value(&rest, "--base-url").as_deref(), &mut t)? {
                say!("{m}");
            }
            Ok(())
        }
        "run" => {
            let prompt = rest
                .iter()
                .rev()
                .find(|a| !a.starts_with("--") && !rest.iter().any(|f| f.starts_with("--") && value(&rest, f).as_ref() == Some(a)))
                .cloned()
                .ok_or("usage: ai run [--open F] [--provider P] [--model M] [--mode ask|comment|propose|edit] \"prompt\" [--save OUT]")?;
            let mut s = Session::new();
            if let Some(f) = value(&rest, "--open") {
                s.run("file.open", &json!({"path": f})).map_err(|e| e.to_string())?;
            }
            let cfg = settings(&rest)?;
            let ctx = visiocraft_ai::agent::context(&mut s);
            let mut agent = Agent::new(cfg, &ctx, &prompt);
            let mut t = visiocraft_ai::transport::Ureq::default();
            let out = visiocraft_ai::run(&mut s, &mut agent, &mut t, &mut |e| eprintln!("{e:?}"), &|| false)?;
            match out {
                Outcome::Answer(a) => say!("{a}"),
                Outcome::Resumable(e) => say!("(resumable) {e}"),
                Outcome::Stopped => say!("(stopped)"),
            }
            if s.branch.is_some() {
                let _ = s.run("ai.apply", &json!({}));
            }
            if let Some(out) = value(&rest, "--save") {
                s.run("file.save", &json!({"path": out})).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        "eval" => {
            let tasks = eval::tasks();
            if rest.iter().any(|a| a == "--list") {
                for t in &tasks {
                    say!("{:<18} [{}] {}", t.id, t.mode, t.prompt.replace('\n', " "));
                }
                return Ok(());
            }
            let cfg = match settings(&rest) {
                Ok(c) => c,
                Err(e) => {
                    say!("ai-eval: {} tasks ready; no provider configured ({e}). Run with --provider/--model and a key.", tasks.len());
                    return Ok(());
                }
            };
            let mut passed = 0;
            for t in &tasks {
                let mut s = eval::setup(t);
                let mut c = cfg.clone();
                c.mode = Mode::parse(t.mode);
                let ctx = visiocraft_ai::agent::context(&mut s);
                let mut agent = Agent::new(c, &ctx, t.prompt);
                let mut tr = visiocraft_ai::transport::Ureq::default();
                let answer = match visiocraft_ai::run(&mut s, &mut agent, &mut tr, &mut |_| {}, &|| false) {
                    Ok(Outcome::Answer(a)) => a,
                    Ok(o) => format!("{o:?}"),
                    Err(e) => format!("error: {e}"),
                };
                if s.branch.is_some() {
                    let _ = s.run("ai.apply", &json!({}));
                }
                let r = (t.check)(&mut s, &answer);
                if r.is_ok() {
                    passed += 1;
                }
                say!(
                    "{:<18} {}  ({} tokens)",
                    t.id,
                    match &r {
                        Ok(()) => "ok".to_string(),
                        Err(e) => format!("FAIL: {e}"),
                    },
                    agent.input_tokens + agent.output_tokens
                );
            }
            say!("ai-eval: {passed}/{} ({:.0} %)", tasks.len(), passed as f64 * 100.0 / tasks.len() as f64);
            Ok(())
        }
        _ => Err("usage: ai <providers|key|models|run|eval> …".into()),
    }
}
