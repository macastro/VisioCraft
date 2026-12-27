//! The stack machine that runs compiled formulas.

use visiocraft_doc::CellValue;

use crate::parse::{BinOp, Func, Op, Program, Ref};

/// Maximum instructions one evaluation may run.
pub const MAX_STEPS: usize = 20_000;
const MAX_STACK: usize = 1024;

/// Where references are read from.
pub trait Env {
    fn get(&mut self, r: &Ref) -> CellValue;
    /// A theme value (`THEMEVAL("fill")`).
    fn theme(&self, _key: &str) -> CellValue {
        CellValue::Num(0.0)
    }
}

fn err(m: &str) -> CellValue {
    CellValue::Error(m.to_string())
}

fn nums(args: &[CellValue]) -> Result<Vec<f64>, CellValue> {
    let mut v = Vec::with_capacity(args.len());
    for a in args {
        if let CellValue::Error(_) = a {
            return Err(a.clone());
        }
        v.push(a.num());
    }
    Ok(v)
}

fn finite(v: f64) -> CellValue {
    if v.is_finite() { CellValue::Num(v) } else { err("not a finite number") }
}

fn round_to(v: f64, n: f64, f: fn(f64) -> f64) -> f64 {
    let n = n.clamp(-15.0, 15.0).trunc();
    let m = 10f64.powf(n);
    f(v * m) / m
}

fn chars_take(s: &str, n: usize, from_end: bool) -> String {
    let len = s.chars().count();
    if from_end { s.chars().skip(len.saturating_sub(n)).collect() } else { s.chars().take(n).collect() }
}

fn call(f: Func, args: &[CellValue], env: &dyn Env) -> CellValue {
    if f != Func::IsErr
        && let Some(e) = args.iter().find(|a| a.is_error())
    {
        return e.clone();
    }
    let n = |i: usize| args.get(i).map(CellValue::num).unwrap_or(0.0);
    let s = |i: usize| args.get(i).map(CellValue::text).unwrap_or_default();
    match f {
        Func::Not => CellValue::Bool(!args.first().is_some_and(CellValue::boolean)),
        Func::Min => nums(args).map(|v| finite(v.into_iter().fold(f64::INFINITY, f64::min))).unwrap_or_else(|e| e),
        Func::Max => nums(args).map(|v| finite(v.into_iter().fold(f64::NEG_INFINITY, f64::max))).unwrap_or_else(|e| e),
        Func::Sum => nums(args).map(|v| finite(v.iter().sum())).unwrap_or_else(|e| e),
        Func::Avg => nums(args).map(|v| finite(v.iter().sum::<f64>() / v.len().max(1) as f64)).unwrap_or_else(|e| e),
        Func::Abs => finite(n(0).abs()),
        Func::Sqrt if n(0) < 0.0 => err("SQRT of a negative number"),
        Func::Sqrt => finite(n(0).sqrt()),
        Func::Pow => finite(n(0).powf(n(1))),
        Func::Round => finite(round_to(n(0), n(1), f64::round)),
        Func::Int | Func::Floor if args.len() < 2 => finite(n(0).floor()),
        Func::Floor => finite(if n(1) == 0.0 { 0.0 } else { (n(0) / n(1)).floor() * n(1) }),
        Func::Int => finite(n(0).floor()),
        Func::Trunc => finite(round_to(n(0), n(1), f64::trunc)),
        Func::Ceiling if args.len() < 2 => finite(n(0).ceil()),
        Func::Ceiling => finite(if n(1) == 0.0 { 0.0 } else { (n(0) / n(1)).ceil() * n(1) }),
        Func::Mod if n(1) == 0.0 => err("MODULUS by zero"),
        Func::Mod => finite(n(0).rem_euclid(n(1))),
        Func::Sin => finite(n(0).sin()),
        Func::Cos => finite(n(0).cos()),
        Func::Tan => finite(n(0).tan()),
        Func::Asin => finite(n(0).clamp(-1.0, 1.0).asin()),
        Func::Acos => finite(n(0).clamp(-1.0, 1.0).acos()),
        Func::Atan => finite(n(0).atan()),
        Func::Atan2 => finite(n(0).atan2(n(1))),
        Func::Pi => CellValue::Num(std::f64::consts::PI),
        Func::Deg => finite(n(0).to_degrees()),
        Func::Rad => finite(n(0).to_radians()),
        Func::Guard => args.first().cloned().unwrap_or_default(),
        Func::Len => CellValue::Num(s(0).chars().count() as f64),
        Func::Upper => CellValue::Str(s(0).to_uppercase()),
        Func::Lower => CellValue::Str(s(0).to_lowercase()),
        Func::Left => CellValue::Str(chars_take(&s(0), if args.len() > 1 { n(1).max(0.0) as usize } else { 1 }, false)),
        Func::Right => CellValue::Str(chars_take(&s(0), if args.len() > 1 { n(1).max(0.0) as usize } else { 1 }, true)),
        Func::Mid => CellValue::Str(s(0).chars().skip((n(1).max(1.0) as usize).saturating_sub(1)).take(n(2).max(0.0) as usize).collect()),
        Func::Find => {
            let hay = s(1).to_lowercase();
            let start = (n(2).max(1.0) as usize).saturating_sub(1);
            let tail: String = hay.chars().skip(start).collect();
            match tail.find(&s(0).to_lowercase()) {
                Some(b) => CellValue::Num((tail.get(..b).map(|t| t.chars().count()).unwrap_or(0) + start + 1) as f64),
                None => CellValue::Num(0.0),
            }
        }
        Func::Concat => CellValue::Str(args.iter().map(CellValue::text).collect()),
        Func::StrSame => {
            let ignore = args.get(2).is_some_and(CellValue::boolean);
            CellValue::Bool(if ignore { s(0).eq_ignore_ascii_case(&s(1)) } else { s(0) == s(1) })
        }
        Func::Index => {
            let delim = if args.len() > 2 { s(2) } else { ";".into() };
            let delim = if delim.is_empty() { ";".to_string() } else { delim };
            let i = n(0);
            if i < 0.0 {
                return CellValue::Str(String::new());
            }
            CellValue::Str(s(1).split(delim.as_str()).nth(i as usize).unwrap_or("").to_string())
        }
        Func::Rgb => {
            let c = |v: f64| v.clamp(0.0, 255.0).round() as u8;
            CellValue::Str(format!("#{:02X}{:02X}{:02X}", c(n(0)), c(n(1)), c(n(2))))
        }
        Func::Red | Func::Green | Func::Blue => {
            let at = match f {
                Func::Red => 1,
                Func::Green => 3,
                _ => 5,
            };
            let c = s(0);
            // What is not a colour counts as white, like an empty fill.
            let v = c.strip_prefix('#').and(c.get(at..at + 2)).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(255);
            CellValue::Num(f64::from(v))
        }
        Func::Bound => finite(n(0).clamp(n(1).min(n(2)), n(1).max(n(2)))),
        Func::IsErr => CellValue::Bool(args.first().is_some_and(CellValue::is_error)),
        Func::Magnitude => finite(n(0).hypot(n(1))),
        Func::Format => {
            let pat = s(1);
            let decimals = pat.split_once('.').map(|(_, d)| d.chars().filter(|c| *c == '0' || *c == '#').count()).unwrap_or(0);
            CellValue::Str(format!("{:.*}", decimals.min(12), n(0)))
        }
        Func::ThemeVal => env.theme(&s(0)),
        Func::Sign => finite(if n(0) > 0.0 {
            1.0
        } else if n(0) < 0.0 {
            -1.0
        } else {
            0.0
        }),
        Func::Ln if n(0) <= 0.0 => err("LN of a non-positive number"),
        Func::Ln => finite(n(0).ln()),
        Func::Exp => finite(n(0).exp()),
    }
}

fn cmp(a: &CellValue, b: &CellValue) -> std::cmp::Ordering {
    match (a, b) {
        (CellValue::Str(x), CellValue::Str(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
        _ => a.num().partial_cmp(&b.num()).unwrap_or(std::cmp::Ordering::Equal),
    }
}

fn bin(op: BinOp, a: CellValue, b: CellValue) -> CellValue {
    if a.is_error() {
        return a;
    }
    if b.is_error() {
        return b;
    }
    use std::cmp::Ordering::{Equal, Greater, Less};
    match op {
        BinOp::Add => finite(a.num() + b.num()),
        BinOp::Sub => finite(a.num() - b.num()),
        BinOp::Mul => finite(a.num() * b.num()),
        BinOp::Div if b.num() == 0.0 => err("division by zero"),
        BinOp::Div => finite(a.num() / b.num()),
        BinOp::Pow => finite(a.num().powf(b.num())),
        BinOp::Concat => CellValue::Str(a.text() + &b.text()),
        BinOp::Eq => CellValue::Bool(cmp(&a, &b) == Equal),
        BinOp::Ne => CellValue::Bool(cmp(&a, &b) != Equal),
        BinOp::Lt => CellValue::Bool(cmp(&a, &b) == Less),
        BinOp::Gt => CellValue::Bool(cmp(&a, &b) == Greater),
        BinOp::Le => CellValue::Bool(cmp(&a, &b) != Greater),
        BinOp::Ge => CellValue::Bool(cmp(&a, &b) != Less),
    }
}

/// Runs a program. Never panics: stack under/overflow and step limits become error values.
pub fn run(p: &Program, env: &mut dyn Env) -> CellValue {
    let mut stack: Vec<CellValue> = Vec::with_capacity(16);
    let mut pc = 0usize;
    let mut steps = 0usize;
    while let Some(op) = p.ops.get(pc) {
        steps += 1;
        if steps > MAX_STEPS || stack.len() > MAX_STACK {
            return err("formula too complex");
        }
        pc += 1;
        match op {
            Op::Num(n) => stack.push(CellValue::Num(*n)),
            Op::Str(s) => stack.push(CellValue::Str(s.to_string())),
            Op::Bool(b) => stack.push(CellValue::Bool(*b)),
            Op::Load(i) => {
                let v = p.refs.get(*i).map(|r| env.get(r)).unwrap_or_else(|| err("bad reference"));
                stack.push(v);
            }
            Op::Neg => {
                let v = stack.pop().unwrap_or_default();
                stack.push(if v.is_error() { v } else { finite(-v.num()) });
            }
            Op::Percent => {
                let v = stack.pop().unwrap_or_default();
                stack.push(if v.is_error() { v } else { finite(v.num() / 100.0) });
            }
            Op::Bin(b) => {
                let r = stack.pop().unwrap_or_default();
                let l = stack.pop().unwrap_or_default();
                stack.push(bin(*b, l, r));
            }
            Op::Call(f, n) => {
                let at = stack.len().saturating_sub(*n);
                let args = stack.split_off(at);
                stack.push(call(*f, &args, env));
            }
            Op::JumpIfFalse(t) => {
                let v = stack.pop().unwrap_or_default();
                if v.is_error() {
                    return v;
                }
                if !v.boolean() {
                    pc = *t;
                }
            }
            Op::Jump(t) => pc = *t,
        }
    }
    stack.pop().unwrap_or_else(|| err("empty result"))
}
