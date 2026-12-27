//! Formula grammar → bytecode.
//!
//! ```text
//! expr    := cmp
//! cmp     := concat (("=" | "<>" | "<" | ">" | "<=" | ">=") concat)*
//! concat  := add ("&" add)*
//! add     := mul (("+" | "-") mul)*
//! mul     := pow (("*" | "/") pow)*
//! pow     := unary ("^" unary)*
//! unary   := ("-" | "+") unary | postfix
//! postfix := primary "%"?
//! primary := number unit? | string | TRUE | FALSE | ref | func "(" args ")" | "(" expr ")"
//! ref     := (("Sheet." int | "ThePage" | name) "!")? cellname
//! ```

use std::rc::Rc;

use crate::FormulaError;

/// Maximum nesting while parsing.
pub const MAX_DEPTH: usize = 64;
/// Maximum formula length (bytes).
pub const MAX_LEN: usize = 4096;

/// Which sheet a reference reads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// The shape that owns the formula.
    This,
    /// Another shape by id (`Sheet.5!Width`).
    Id(u64),
    /// Another shape by name (`Process.3!Width`).
    Name(String),
    /// The page (`ThePage!PageWidth`).
    Page,
}

/// A cell reference.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ref {
    pub sheet: Sheet,
    pub cell: String,
}

/// A bytecode instruction for the stack machine.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Num(f64),
    Str(Rc<str>),
    Bool(bool),
    Load(usize),
    Neg,
    Percent,
    Bin(BinOp),
    Call(Func, usize),
    /// Pops; jumps when false (keeps nothing).
    JumpIfFalse(usize),
    Jump(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

/// Built-in functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Func {
    Not,
    Min,
    Max,
    Abs,
    Sqrt,
    Pow,
    Round,
    Int,
    Trunc,
    Floor,
    Ceiling,
    Mod,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Pi,
    Deg,
    Rad,
    Guard,
    Len,
    Upper,
    Lower,
    Left,
    Right,
    Mid,
    Find,
    Concat,
    StrSame,
    Index,
    Rgb,
    Sum,
    Avg,
    Bound,
    IsErr,
    Magnitude,
    Format,
    ThemeVal,
    Red,
    Green,
    Blue,
    Sign,
    Ln,
    Exp,
}

/// Function name table (name, function, min args, max args).
pub const FUNCS: &[(&str, Func, usize, usize)] = &[
    ("NOT", Func::Not, 1, 1),
    ("MIN", Func::Min, 1, 64),
    ("MAX", Func::Max, 1, 64),
    ("ABS", Func::Abs, 1, 1),
    ("SQRT", Func::Sqrt, 1, 1),
    ("POW", Func::Pow, 2, 2),
    ("ROUND", Func::Round, 1, 2),
    ("INT", Func::Int, 1, 1),
    ("TRUNC", Func::Trunc, 1, 2),
    ("FLOOR", Func::Floor, 1, 2),
    ("CEILING", Func::Ceiling, 1, 2),
    ("MODULUS", Func::Mod, 2, 2),
    ("MOD", Func::Mod, 2, 2),
    ("SIN", Func::Sin, 1, 1),
    ("COS", Func::Cos, 1, 1),
    ("TAN", Func::Tan, 1, 1),
    ("ASIN", Func::Asin, 1, 1),
    ("ACOS", Func::Acos, 1, 1),
    ("ATAN", Func::Atan, 1, 1),
    ("ATAN2", Func::Atan2, 2, 2),
    ("PI", Func::Pi, 0, 0),
    ("DEG", Func::Deg, 1, 1),
    ("RAD", Func::Rad, 1, 1),
    ("GUARD", Func::Guard, 1, 1),
    ("LEN", Func::Len, 1, 1),
    ("UPPER", Func::Upper, 1, 1),
    ("LOWER", Func::Lower, 1, 1),
    ("LEFT", Func::Left, 1, 2),
    ("RIGHT", Func::Right, 1, 2),
    ("MID", Func::Mid, 3, 3),
    ("FIND", Func::Find, 2, 3),
    ("CONCATENATE", Func::Concat, 1, 64),
    ("CONCAT", Func::Concat, 1, 64),
    ("STRSAME", Func::StrSame, 2, 3),
    ("INDEX", Func::Index, 2, 3),
    ("RGB", Func::Rgb, 3, 3),
    ("SUM", Func::Sum, 1, 64),
    ("AVG", Func::Avg, 1, 64),
    ("BOUND", Func::Bound, 3, 3),
    ("ISERR", Func::IsErr, 1, 1),
    ("ISERROR", Func::IsErr, 1, 1),
    ("MAGNITUDE", Func::Magnitude, 2, 2),
    ("FORMAT", Func::Format, 2, 2),
    ("THEMEVAL", Func::ThemeVal, 1, 2),
    ("RED", Func::Red, 1, 1),
    ("GREEN", Func::Green, 1, 1),
    ("BLUE", Func::Blue, 1, 1),
    ("SIGN", Func::Sign, 1, 1),
    ("LN", Func::Ln, 1, 1),
    ("EXP", Func::Exp, 1, 1),
];

/// A compiled formula.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub ops: Vec<Op>,
    pub refs: Vec<Ref>,
    /// The formula is wrapped in `GUARD(…)`: edits from the UI must not replace it.
    pub guarded: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Op(&'static str),
    LParen,
    RParen,
    Comma,
    Bang,
}

fn lex(src: &str) -> Result<Vec<Tok>, FormulaError> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while let Some(&c) = chars.get(i) {
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            while chars.get(i).is_some_and(|d| d.is_ascii_digit() || *d == '.') {
                i += 1;
            }
            if chars.get(i).is_some_and(|e| *e == 'e' || *e == 'E') {
                let signed = chars.get(i + 1).is_some_and(|d| *d == '-' || *d == '+');
                let digit_at = if signed { i + 2 } else { i + 1 };
                if chars.get(digit_at).is_some_and(|d| d.is_ascii_digit()) {
                    i = digit_at;
                    while chars.get(i).is_some_and(|d| d.is_ascii_digit()) {
                        i += 1;
                    }
                }
            }
            let s: String = chars.get(start..i).unwrap_or(&[]).iter().collect();
            let mut v: f64 = s.parse().map_err(|_| FormulaError::Syntax(format!("bad number `{s}`")))?;
            // Unit suffix: letters right after (optionally one space) that name a unit.
            let mut j = i;
            while chars.get(j) == Some(&' ') {
                j += 1;
            }
            let ustart = j;
            while chars.get(j).is_some_and(|d| d.is_ascii_alphabetic()) {
                j += 1;
            }
            let word: String = chars.get(ustart..j).unwrap_or(&[]).iter().collect();
            let quote = chars.get(i).copied().filter(|q| *q == '"' || *q == '\'');
            if let Some(u) = (!word.is_empty()).then(|| visiocraft_units::Unit::from_suffix(&word)).flatten() {
                // A following "(" or "!" means it's an identifier after all, not a unit.
                if !matches!(chars.get(j), Some('(' | '!' | '.')) {
                    v = u.to_internal(v);
                    i = j;
                }
            } else if let Some(q) = quote
                && q == '\''
            {
                v = visiocraft_units::Unit::Ft.to_internal(v);
                i += 1;
            }
            out.push(Tok::Num(v));
            continue;
        }
        if c == '"' {
            i += 1;
            let mut s = String::new();
            loop {
                match chars.get(i) {
                    None => return Err(FormulaError::Syntax("unterminated string".into())),
                    Some('"') if chars.get(i + 1) == Some(&'"') => {
                        s.push('"');
                        i += 2;
                    }
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some(ch) => {
                        s.push(*ch);
                        i += 1;
                    }
                }
            }
            out.push(Tok::Str(s));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while chars.get(i).is_some_and(|d| d.is_alphanumeric() || *d == '_' || *d == '.') {
                i += 1;
            }
            out.push(Tok::Ident(chars.get(start..i).unwrap_or(&[]).iter().collect()));
            continue;
        }
        let two: String = chars.get(i..i + 2).unwrap_or(&[]).iter().collect();
        let op2 = ["<>", "<=", ">="].into_iter().find(|o| *o == two);
        if let Some(o) = op2 {
            out.push(Tok::Op(o));
            i += 2;
            continue;
        }
        let t = match c {
            '+' => Tok::Op("+"),
            '-' => Tok::Op("-"),
            '*' => Tok::Op("*"),
            '/' => Tok::Op("/"),
            '^' => Tok::Op("^"),
            '&' => Tok::Op("&"),
            '=' => Tok::Op("="),
            '<' => Tok::Op("<"),
            '>' => Tok::Op(">"),
            '%' => Tok::Op("%"),
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            ',' | ';' => Tok::Comma,
            '!' => Tok::Bang,
            _ => return Err(FormulaError::Syntax(format!("unexpected `{c}`"))),
        };
        out.push(t);
        i += 1;
    }
    Ok(out)
}

struct P {
    toks: Vec<Tok>,
    pos: usize,
    ops: Vec<Op>,
    refs: Vec<Ref>,
    depth: usize,
}

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }
    fn eat_op(&mut self, ops: &[&'static str]) -> Option<&'static str> {
        if let Some(Tok::Op(o)) = self.peek()
            && let Some(found) = ops.iter().find(|x| *x == o)
        {
            let f = *found;
            self.pos += 1;
            return Some(f);
        }
        None
    }
    fn enter(&mut self) -> Result<(), FormulaError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH { Err(FormulaError::TooComplex) } else { Ok(()) }
    }
    fn expr(&mut self) -> Result<(), FormulaError> {
        self.enter()?;
        self.concat()?;
        while let Some(o) = self.eat_op(&["=", "<>", "<=", ">=", "<", ">"]) {
            self.concat()?;
            self.ops.push(Op::Bin(match o {
                "=" => BinOp::Eq,
                "<>" => BinOp::Ne,
                "<=" => BinOp::Le,
                ">=" => BinOp::Ge,
                "<" => BinOp::Lt,
                _ => BinOp::Gt,
            }));
        }
        self.depth -= 1;
        Ok(())
    }
    fn concat(&mut self) -> Result<(), FormulaError> {
        self.add()?;
        while self.eat_op(&["&"]).is_some() {
            self.add()?;
            self.ops.push(Op::Bin(BinOp::Concat));
        }
        Ok(())
    }
    fn add(&mut self) -> Result<(), FormulaError> {
        self.mul()?;
        while let Some(o) = self.eat_op(&["+", "-"]) {
            self.mul()?;
            self.ops.push(Op::Bin(if o == "+" { BinOp::Add } else { BinOp::Sub }));
        }
        Ok(())
    }
    fn mul(&mut self) -> Result<(), FormulaError> {
        self.pow()?;
        while let Some(o) = self.eat_op(&["*", "/"]) {
            self.pow()?;
            self.ops.push(Op::Bin(if o == "*" { BinOp::Mul } else { BinOp::Div }));
        }
        Ok(())
    }
    fn pow(&mut self) -> Result<(), FormulaError> {
        self.unary()?;
        while self.eat_op(&["^"]).is_some() {
            self.unary()?;
            self.ops.push(Op::Bin(BinOp::Pow));
        }
        Ok(())
    }
    fn unary(&mut self) -> Result<(), FormulaError> {
        self.enter()?;
        if let Some(o) = self.eat_op(&["-", "+"]) {
            self.unary()?;
            if o == "-" {
                self.ops.push(Op::Neg);
            }
        } else {
            self.primary()?;
            if self.eat_op(&["%"]).is_some() {
                self.ops.push(Op::Percent);
            }
        }
        self.depth -= 1;
        Ok(())
    }
    fn reference(&mut self, sheet: Sheet, cell: String) {
        let r = Ref { sheet, cell };
        let idx = self.refs.iter().position(|x| *x == r).unwrap_or_else(|| {
            self.refs.push(r);
            self.refs.len() - 1
        });
        self.ops.push(Op::Load(idx));
    }
    fn args(&mut self) -> Result<usize, FormulaError> {
        let mut n = 0;
        if matches!(self.peek(), Some(Tok::RParen)) {
            self.pos += 1;
            return Ok(0);
        }
        loop {
            self.expr()?;
            n += 1;
            match self.next() {
                Some(Tok::Comma) => continue,
                Some(Tok::RParen) => return Ok(n),
                _ => return Err(FormulaError::Syntax("expected `,` or `)`".into())),
            }
        }
    }
    /// `IF(c, a, b)`, `AND(…)`, `OR(…)` short-circuit with jumps.
    fn special(&mut self, name: &str) -> Result<bool, FormulaError> {
        match name {
            "IF" => {
                self.expr()?;
                self.expect_comma()?;
                let jf = self.ops.len();
                self.ops.push(Op::JumpIfFalse(0));
                self.expr()?;
                let j = self.ops.len();
                self.ops.push(Op::Jump(0));
                let else_at = self.ops.len();
                if matches!(self.peek(), Some(Tok::Comma)) {
                    self.pos += 1;
                    self.expr()?;
                } else {
                    self.ops.push(Op::Bool(false));
                }
                self.expect_rparen()?;
                let end = self.ops.len();
                if let Some(op) = self.ops.get_mut(jf) {
                    *op = Op::JumpIfFalse(else_at);
                }
                if let Some(op) = self.ops.get_mut(j) {
                    *op = Op::Jump(end);
                }
                Ok(true)
            }
            "AND" | "OR" => {
                // AND(a,b,c): if !a → false; if !b → false; c → bool. OR is the dual.
                let is_and = name == "AND";
                let mut patches = Vec::new();
                loop {
                    self.expr()?;
                    if !is_and {
                        self.ops.push(Op::Call(Func::Not, 1));
                    }
                    patches.push(self.ops.len());
                    self.ops.push(Op::JumpIfFalse(0));
                    match self.next() {
                        Some(Tok::Comma) => continue,
                        Some(Tok::RParen) => break,
                        _ => return Err(FormulaError::Syntax("expected `,` or `)`".into())),
                    }
                }
                self.ops.push(Op::Bool(is_and));
                let j = self.ops.len();
                self.ops.push(Op::Jump(0));
                let short = self.ops.len();
                self.ops.push(Op::Bool(!is_and));
                let end = self.ops.len();
                for p in patches {
                    if let Some(op) = self.ops.get_mut(p) {
                        *op = Op::JumpIfFalse(short);
                    }
                }
                if let Some(op) = self.ops.get_mut(j) {
                    *op = Op::Jump(end);
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    fn expect_comma(&mut self) -> Result<(), FormulaError> {
        match self.next() {
            Some(Tok::Comma) => Ok(()),
            _ => Err(FormulaError::Syntax("expected `,`".into())),
        }
    }
    fn expect_rparen(&mut self) -> Result<(), FormulaError> {
        match self.next() {
            Some(Tok::RParen) => Ok(()),
            _ => Err(FormulaError::Syntax("expected `)`".into())),
        }
    }
    fn primary(&mut self) -> Result<(), FormulaError> {
        match self.next() {
            Some(Tok::Num(n)) => self.ops.push(Op::Num(n)),
            Some(Tok::Str(s)) => self.ops.push(Op::Str(Rc::from(s.as_str()))),
            Some(Tok::LParen) => {
                self.expr()?;
                self.expect_rparen()?;
            }
            Some(Tok::Ident(id)) => {
                let upper = id.to_ascii_uppercase();
                if upper == "TRUE" || upper == "FALSE" {
                    self.ops.push(Op::Bool(upper == "TRUE"));
                    return Ok(());
                }
                if matches!(self.peek(), Some(Tok::LParen)) {
                    self.pos += 1;
                    if self.special(&upper)? {
                        return Ok(());
                    }
                    let (_, f, lo, hi) = FUNCS.iter().find(|(n, ..)| *n == upper).ok_or_else(|| FormulaError::UnknownFunction(id.clone()))?;
                    let n = self.args()?;
                    if n < *lo || n > *hi {
                        return Err(FormulaError::Arity(id.clone()));
                    }
                    self.ops.push(Op::Call(*f, n));
                    return Ok(());
                }
                if matches!(self.peek(), Some(Tok::Bang)) {
                    self.pos += 1;
                    let Some(Tok::Ident(cell)) = self.next() else { return Err(FormulaError::Syntax("expected a cell after `!`".into())) };
                    let sheet = if upper == "THEPAGE" {
                        Sheet::Page
                    } else if let Some(n) = upper.strip_prefix("SHEET.").and_then(|n| n.parse().ok()) {
                        Sheet::Id(n)
                    } else {
                        Sheet::Name(id)
                    };
                    self.reference(sheet, cell);
                    return Ok(());
                }
                self.reference(Sheet::This, id);
            }
            Some(t) => return Err(FormulaError::Syntax(format!("unexpected {t:?}"))),
            None => return Err(FormulaError::Syntax("unexpected end".into())),
        }
        Ok(())
    }
}

/// Compiles a formula (with or without a leading `=`).
pub fn compile(src: &str) -> Result<Program, FormulaError> {
    if src.len() > MAX_LEN {
        return Err(FormulaError::TooComplex);
    }
    let src = src.trim();
    let src = src.strip_prefix('=').unwrap_or(src);
    let toks = lex(src)?;
    if toks.is_empty() {
        return Err(FormulaError::Syntax("empty formula".into()));
    }
    let guarded = matches!(toks.first(), Some(Tok::Ident(g)) if g.eq_ignore_ascii_case("GUARD"));
    let mut p = P { toks, pos: 0, ops: Vec::new(), refs: Vec::new(), depth: 0 };
    p.expr()?;
    if p.pos < p.toks.len() {
        return Err(FormulaError::Syntax("unexpected trailing input".into()));
    }
    Ok(Program { ops: p.ops, refs: p.refs, guarded })
}
