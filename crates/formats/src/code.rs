//! Diagrams as code, both ways (plan §5.1): Mermaid (flowchart, sequence, class, ER, state,
//! mind map), a PlantUML subset (class, sequence, use case, state, components) and Graphviz DOT.
//!
//! Every syntax parses into a [`Spec`] (nodes, edges, groups, a diagram kind and a direction),
//! which becomes a laid-out [`Document`]; the other way, a page's semantic graph becomes a `Spec`
//! and then text. The syntaxes come from their public documentation; the implementation is ours
//! (PlantUML is GPL: no code from it is used).

use std::collections::{BTreeMap, HashMap};

use visiocraft_autolayout::{Algo, Direction, LEdge, LNode, Options, Point, layout};
use visiocraft_doc::{Cell, Document, Glue, Page, Shape, ShapeId, ShapeKind, names};

use crate::FormatError;

/// A node.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SNode {
    pub id: String,
    pub label: String,
    /// Shape hint: `process`, `decision`, `terminator`, `data`, `database`, `circle`,
    /// `subprocess`, `preparation`, `manual`, `class`, `table`, `state`, `start`, `end`,
    /// `actor`, `usecase`, `lifeline`, `topic`, `central`, `component`, `note`.
    pub shape: String,
    pub group: Option<String>,
}

/// An edge. `style`: `arrow`, `line`, `dotted`, `thick`, `inherit`, `depends`, `message`,
/// `reply`, `composition`, `aggregation`, `one-many`, `one-one`, `many-many`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SEdge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub style: String,
}

/// A parsed diagram.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Spec {
    /// `flowchart`, `sequence`, `class`, `er`, `state`, `mindmap`, `usecase`.
    pub kind: String,
    pub direction: String,
    pub nodes: Vec<SNode>,
    pub edges: Vec<SEdge>,
    pub groups: Vec<(String, String)>,
    /// Mind maps: parent of each node.
    pub parents: Vec<(String, String)>,
}

/// Longest input accepted.
pub const MAX_CODE: usize = 2 * 1024 * 1024;
pub const MAX_ITEMS: usize = 20_000;

fn bad(m: impl Into<String>) -> FormatError {
    FormatError::Invalid(m.into())
}

impl Spec {
    fn node(&mut self, id: &str, label: Option<&str>, shape: Option<&str>, group: Option<&str>) -> Result<(), FormatError> {
        let id = id.trim();
        if id.is_empty() {
            return Ok(());
        }
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
            if let Some(l) = label {
                n.label = l.to_string();
            }
            if let Some(s) = shape {
                n.shape = s.to_string();
            }
            if n.group.is_none() {
                n.group = group.map(String::from);
            }
            return Ok(());
        }
        if self.nodes.len() >= MAX_ITEMS {
            return Err(FormatError::TooLarge);
        }
        self.nodes.push(SNode {
            id: id.to_string(),
            label: label.unwrap_or(id).to_string(),
            shape: shape.unwrap_or("process").to_string(),
            group: group.map(String::from),
        });
        Ok(())
    }
    fn edge(&mut self, from: &str, to: &str, label: &str, style: &str) -> Result<(), FormatError> {
        if self.edges.len() >= MAX_ITEMS {
            return Err(FormatError::TooLarge);
        }
        self.edges.push(SEdge {
            from: from.trim().to_string(),
            to: to.trim().to_string(),
            label: label.trim().to_string(),
            style: style.to_string(),
        });
        Ok(())
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(s);
    s.replace("<br>", "\n").replace("<br/>", "\n").replace("\\n", "\n")
}

// ------------------------------------------------------------------------------------------
// Mermaid

/// Node shape delimiters (open, close, shape), longest first.
const MM_SHAPES: &[(&str, &str, &str)] = &[
    ("(((", ")))", "circle"),
    ("([", "])", "terminator"),
    ("[[", "]]", "subprocess"),
    ("[(", ")]", "database"),
    ("((", "))", "circle"),
    ("{{", "}}", "preparation"),
    ("[/", "/]", "data"),
    ("[\\", "\\]", "data"),
    ("[/", "\\]", "manual"),
    (">", "]", "process"),
    ("[", "]", "process"),
    ("(", ")", "rounded"),
    ("{", "}", "decision"),
];

/// Parses `A[label]` / `A` → (id, label, shape).
fn mm_node(tok: &str) -> (String, Option<String>, Option<String>) {
    let tok = tok.trim();
    let idx = tok.find(['[', '(', '{', '>']).unwrap_or(tok.len());
    let (id, rest) = tok.split_at(idx);
    let id = id.trim().split(":::").next().unwrap_or("").to_string();
    for (o, c, shape) in MM_SHAPES {
        if let Some(inner) = rest.strip_prefix(o).and_then(|x| x.strip_suffix(c)) {
            return (id, Some(unquote(inner)), Some(shape.to_string()));
        }
    }
    (id, None, None)
}

/// Edge operators, longest first: (op, style).
const MM_EDGES: &[(&str, &str)] = &[
    ("<-->", "arrow"),
    ("-.->", "dotted"),
    ("==>", "thick"),
    ("-->", "arrow"),
    ("--o", "arrow"),
    ("--x", "arrow"),
    ("-.-", "dotted"),
    ("===", "thick"),
    ("---", "line"),
];

/// Splits a flowchart statement into node tokens and edges.
fn mm_flow_line(spec: &mut Spec, line: &str, group: Option<&str>) -> Result<(), FormatError> {
    // Labels written as `-- text -->` / `-. text .->` / `== text ==>` become `-->|text|`.
    let mut l = line.to_string();
    for (open, close, op) in [("-- ", " -->", "-->"), ("-. ", " .->", "-.->"), ("== ", " ==>", "==>")] {
        while let Some(a) = l.find(open) {
            let Some(b) = l.get(a + open.len()..).and_then(|x| x.find(close)) else { break };
            let label = l.get(a + open.len()..a + open.len() + b).unwrap_or("").to_string();
            l = format!("{}{op}|{label}|{}", l.get(..a).unwrap_or(""), l.get(a + open.len() + b + close.len()..).unwrap_or(""));
        }
    }
    // Tokenize: node groups separated by edge operators (outside brackets).
    let chars: Vec<char> = l.chars().collect();
    let mut parts: Vec<(String, Option<(String, String)>)> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth -= 1,
            '"' => {
                // Skip quoted text.
                cur.push(c);
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    cur.push(chars[i]);
                    i += 1;
                }
            }
            _ => {}
        }
        if depth <= 0 {
            let rest: String = chars[i..].iter().collect();
            if let Some((op, style)) = MM_EDGES.iter().find(|(op, _)| rest.starts_with(op)) {
                let mut j = i + op.chars().count();
                // Extra dashes (`---->`) and `|label|`.
                while j < chars.len() && matches!(chars[j], '-' | '>' | '=' | '.') {
                    j += 1;
                }
                let mut label = String::new();
                let tail: String = chars[j..].iter().collect();
                let tail_trim = tail.trim_start();
                if let Some(t) = tail_trim.strip_prefix('|')
                    && let Some(end) = t.find('|')
                {
                    label = t.get(..end).unwrap_or("").to_string();
                    j += tail.len() - tail_trim.len() + 1 + t.get(..end).map(|x| x.chars().count()).unwrap_or(0) + 1;
                }
                parts.push((std::mem::take(&mut cur), Some((style.to_string(), unquote(&label)))));
                i = j;
                continue;
            }
        }
        cur.push(c);
        i += 1;
    }
    parts.push((cur, None));
    let mut prev: Vec<String> = Vec::new();
    let mut pending: Option<(String, String)> = None;
    for (tok, edge) in parts {
        let mut ids = Vec::new();
        for n in tok.split(" & ") {
            let (id, label, shape) = mm_node(n);
            if id.is_empty() {
                continue;
            }
            spec.node(&id, label.as_deref(), shape.as_deref(), group)?;
            ids.push(id);
        }
        if let Some((style, label)) = pending.take() {
            for a in &prev {
                for b in &ids {
                    spec.edge(a, b, &label, &style)?;
                }
            }
        }
        prev = ids;
        pending = edge;
    }
    Ok(())
}

fn strip_comment(l: &str) -> &str {
    match l.find("%%") {
        Some(i) => l.get(..i).unwrap_or(""),
        None => l,
    }
}

fn mermaid_flowchart(spec: &mut Spec, lines: &[&str]) -> Result<(), FormatError> {
    let mut groups: Vec<String> = Vec::new();
    for raw in lines {
        let line = strip_comment(raw).trim().trim_end_matches(';');
        if line.is_empty() || ["classDef", "class ", "style ", "linkStyle", "click ", "direction "].iter().any(|k| line.starts_with(k)) {
            continue;
        }
        if let Some(rest) = line.strip_prefix("subgraph") {
            let rest = rest.trim();
            let (id, label) = match rest.find('[') {
                Some(i) => (rest.get(..i).unwrap_or("").trim().to_string(), unquote(rest.get(i + 1..).unwrap_or("").trim_end_matches(']'))),
                None => (rest.replace(' ', "_"), unquote(rest)),
            };
            let id = if id.is_empty() { format!("g{}", spec.groups.len() + 1) } else { id };
            spec.groups.push((id.clone(), label));
            groups.push(id);
            continue;
        }
        if line == "end" {
            groups.pop();
            continue;
        }
        let g = groups.last().cloned();
        mm_flow_line(spec, line, g.as_deref())?;
    }
    Ok(())
}

fn mermaid_sequence(spec: &mut Spec, lines: &[&str]) -> Result<(), FormatError> {
    for raw in lines {
        let line = strip_comment(raw).trim();
        if line.is_empty()
            || line.starts_with("Note")
            || line.starts_with("note")
            || line.starts_with("autonumber")
            || ["loop", "alt", "else", "opt", "par", "end", "rect", "activate", "deactivate"]
                .iter()
                .any(|k| line.split_whitespace().next() == Some(k))
        {
            continue;
        }
        for kw in ["participant ", "actor "] {
            if let Some(rest) = line.strip_prefix(kw) {
                let (id, label) = match rest.split_once(" as ") {
                    Some((i, l)) => (i.trim(), Some(l.trim())),
                    None => (rest.trim(), None),
                };
                spec.node(id, label, Some("lifeline"), None)?;
            }
        }
        if line.starts_with("participant ") || line.starts_with("actor ") {
            continue;
        }
        let ops = ["-->>", "->>", "--x", "-x", "-->", "->", "--)", "-)"];
        if let Some((a, rest)) = ops.iter().find_map(|op| line.split_once(op).map(|(a, b)| (a, (op, b)))) {
            let (op, rest) = rest;
            let (b, msg) = rest.split_once(':').unwrap_or((rest, ""));
            let (a, b) = (a.trim().trim_end_matches(['+', '-']), b.trim().trim_start_matches(['+', '-']));
            spec.node(a, None, Some("lifeline"), None)?;
            spec.node(b, None, Some("lifeline"), None)?;
            spec.edge(a, b, msg, if op.starts_with("--") { "reply" } else { "message" })?;
        }
    }
    Ok(())
}

/// The id and the name of a class or table: `X`, `X["Long name"]` or `"Long name" as X`.
fn named(s: &str) -> (String, String) {
    let s = s.trim();
    if let Some((id, rest)) = s.split_once('[')
        && let Some(name) = rest.trim_end().strip_suffix(']')
    {
        return (id.trim().to_string(), unquote(name));
    }
    if s.starts_with('"')
        && let Some((name, id)) = s.rsplit_once(" as ")
    {
        return (id.trim().to_string(), unquote(name));
    }
    (s.to_string(), s.to_string())
}

/// The name of a class or table (its first line) in quotes, when its id does not say it.
fn long_name(n: &SNode) -> Option<String> {
    let first = n.label.lines().next().unwrap_or("").trim();
    (!first.is_empty() && first != n.id).then(|| format!("\"{}\"", first.replace('"', "'")))
}

fn mermaid_class(spec: &mut Spec, lines: &[&str]) -> Result<(), FormatError> {
    let mut in_class: Option<(String, Vec<String>)> = None;
    let mut id = String::new();
    for raw in lines {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some((name, members)) = in_class.as_mut() {
            if line == "}" {
                let label = std::iter::once(name.clone()).chain(members.iter().cloned()).collect::<Vec<_>>().join("\n");
                spec.node(&id, Some(&label), Some("class"), None)?;
                in_class = None;
            } else {
                members.push(line.to_string());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let (n, name) = named(rest.trim_end_matches('{'));
            if rest.trim_end().ends_with('{') {
                id = n;
                in_class = Some((name, Vec::new()));
            } else {
                spec.node(&n, (name != n).then_some(name.as_str()), Some("class"), None)?;
            }
            continue;
        }
        if let Some((a, b)) = line.split_once(" : ").filter(|(a, _)| !a.contains("--") && !a.contains("..")) {
            // `Animal : +int age` member line.
            let n = a.trim().to_string();
            let existing = spec.nodes.iter().find(|x| x.id == n).map(|x| x.label.clone()).unwrap_or_else(|| n.clone());
            spec.node(&n, Some(&format!("{existing}\n{}", b.trim())), Some("class"), None)?;
            continue;
        }
        let rels: &[(&str, &str, bool)] = &[
            ("<|--", "inherit", true),
            ("--|>", "inherit", false),
            ("<|..", "realize", true),
            ("..|>", "realize", false),
            // The diamond is at the whole, where the line starts.
            ("*--", "composition", false),
            ("--*", "composition", true),
            (" o--", "aggregation", false),
            ("--o ", "aggregation", true),
            ("..>", "depends", false),
            ("<..", "depends", true),
            ("-->", "arrow", false),
            ("<--", "arrow", true),
            ("..", "dotted", false),
            ("--", "line", false),
        ];
        if let Some((a, b, style, rev)) = rels.iter().find_map(|(op, st, rev)| line.split_once(op).map(|(a, b)| (a, b, *st, *rev))) {
            let (b, label) = b.split_once(':').unwrap_or((b, ""));
            let clean = |s: &str| s.split_whitespace().rfind(|t| !t.starts_with('"')).unwrap_or("").to_string();
            let (a, b) = (clean(a), clean(b));
            spec.node(&a, None, Some("class"), None)?;
            spec.node(&b, None, Some("class"), None)?;
            // Inheritance arrows point at the parent: child → parent.
            if rev { spec.edge(&b, &a, label, style)? } else { spec.edge(&a, &b, label, style)? }
        }
    }
    Ok(())
}

fn mermaid_er(spec: &mut Spec, lines: &[&str]) -> Result<(), FormatError> {
    let mut in_entity: Option<(String, Vec<String>)> = None;
    let mut id = String::new();
    for raw in lines {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some((name, attrs)) = in_entity.as_mut() {
            if line == "}" {
                let label = std::iter::once(name.clone()).chain(attrs.iter().cloned()).collect::<Vec<_>>().join("\n");
                spec.node(&id, Some(&label), Some("table"), None)?;
                in_entity = None;
            } else {
                attrs.push(line.to_string());
            }
            continue;
        }
        if let Some(name) = line.strip_suffix('{') {
            let (n, name) = named(name);
            id = n;
            in_entity = Some((name, Vec::new()));
            continue;
        }
        // A table alone, without columns.
        let (n, name) = named(line);
        if name != n || !line.contains(char::is_whitespace) {
            spec.node(&n, (name != n).then_some(name.as_str()), Some("table"), None)?;
            continue;
        }
        // CUSTOMER ||--o{ ORDER : places
        let parts: Vec<&str> = line.splitn(2, ':').collect();
        let lhs = parts.first().copied().unwrap_or("");
        let label = parts.get(1).map(|x| unquote(x)).unwrap_or_default();
        let toks: Vec<&str> = lhs.split_whitespace().collect();
        if toks.len() == 3 {
            let (a, card, b) = (toks[0], toks[1], toks[2]);
            let many_right = card.ends_with('{') || card.ends_with("}|") || card.contains("o{") || card.contains("|{");
            let many_left = card.starts_with('}');
            let style = match (many_left, many_right) {
                (true, true) => "many-many",
                (false, true) => "one-many",
                _ => "one-one",
            };
            spec.node(a, None, Some("table"), None)?;
            spec.node(b, None, Some("table"), None)?;
            spec.edge(a, b, &label, style)?;
        }
    }
    Ok(())
}

fn mermaid_state(spec: &mut Spec, lines: &[&str]) -> Result<(), FormatError> {
    let mut starts = 0;
    let mut ends = 0;
    for raw in lines {
        let line = strip_comment(raw).trim();
        let Some((a, rest)) = line.split_once("-->") else {
            if let Some(rest) = line.strip_prefix("state ")
                && let Some((label, id)) = rest.split_once(" as ")
            {
                spec.node(id.trim(), Some(&unquote(label)), Some("state"), None)?;
            }
            continue;
        };
        let (b, label) = rest.split_once(':').unwrap_or((rest, ""));
        let mut map = |t: &str, is_from: bool| -> Result<String, FormatError> {
            let t = t.trim();
            if t == "[*]" {
                if is_from {
                    starts += 1;
                    let id = format!("__start{starts}");
                    spec.node(&id, Some(""), Some("start"), None)?;
                    Ok(id)
                } else {
                    ends += 1;
                    let id = format!("__end{ends}");
                    spec.node(&id, Some(""), Some("end"), None)?;
                    Ok(id)
                }
            } else {
                spec.node(t, None, Some("state"), None)?;
                Ok(t.to_string())
            }
        };
        let a = map(a, true)?;
        let b = map(b, false)?;
        spec.edge(&a, &b, label, "arrow")?;
    }
    Ok(())
}

fn mermaid_mindmap(spec: &mut Spec, lines: &[&str]) -> Result<(), FormatError> {
    let mut stack: Vec<(usize, String)> = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let line = strip_comment(raw);
        if line.trim().is_empty() {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let (id, label, _) = mm_node(line.trim());
        let label = label.unwrap_or_else(|| line.trim().to_string());
        let id = if id.is_empty() || spec.nodes.iter().any(|n| n.id == id) { format!("n{i}") } else { id };
        while stack.last().is_some_and(|(d, _)| *d >= indent) {
            stack.pop();
        }
        let shape = if stack.is_empty() { "central" } else { "topic" };
        spec.node(&id, Some(&label), Some(shape), None)?;
        if let Some((_, parent)) = stack.last() {
            spec.edge(parent, &id, "", "line")?;
            spec.parents.push((id.clone(), parent.clone()));
        }
        stack.push((indent, id));
    }
    Ok(())
}

/// Parses Mermaid.
pub fn parse_mermaid(src: &str) -> Result<Spec, FormatError> {
    if src.len() > MAX_CODE {
        return Err(FormatError::TooLarge);
    }
    let lines: Vec<&str> = src.lines().filter(|l| !l.trim().starts_with("---") && !l.trim().starts_with("title:")).collect();
    let first = lines.iter().position(|l| !strip_comment(l).trim().is_empty()).ok_or_else(|| bad("empty Mermaid"))?;
    let head = strip_comment(lines[first]).trim();
    let body = &lines[first + 1..];
    let mut spec = Spec::default();
    let word = head.split_whitespace().next().unwrap_or("");
    match word {
        "graph" | "flowchart" => {
            spec.kind = "flowchart".into();
            spec.direction = head.split_whitespace().nth(1).unwrap_or("TD").to_string();
            mermaid_flowchart(&mut spec, body)?;
        }
        "sequenceDiagram" => {
            spec.kind = "sequence".into();
            mermaid_sequence(&mut spec, body)?;
        }
        "classDiagram" | "classDiagram-v2" => {
            spec.kind = "class".into();
            mermaid_class(&mut spec, body)?;
        }
        "erDiagram" => {
            spec.kind = "er".into();
            mermaid_er(&mut spec, body)?;
        }
        "stateDiagram" | "stateDiagram-v2" => {
            spec.kind = "state".into();
            mermaid_state(&mut spec, body)?;
        }
        "mindmap" => {
            spec.kind = "mindmap".into();
            mermaid_mindmap(&mut spec, body)?;
        }
        other => return Err(bad(format!("unsupported Mermaid diagram `{other}`"))),
    }
    Ok(spec)
}

fn mm_escape(s: &str) -> String {
    let s = s.replace('\n', "<br>");
    if s.chars().any(|c| matches!(c, '[' | ']' | '(' | ')' | '{' | '}' | '|' | '"' | '<' | '>')) && !s.contains("<br>") || s.contains('"') {
        format!("\"{}\"", s.replace('"', "#quot;"))
    } else {
        s
    }
}

fn mm_id(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

fn mm_sequence(spec: &Spec, out: &mut String) {
    let id = mm_id;
    out.push_str("sequenceDiagram\n");
    for n in &spec.nodes {
        out.push_str(&format!("    participant {} as {}\n", id(&n.id), n.label.replace('\n', " ")));
    }
    for e in &spec.edges {
        let op = if e.style == "reply" { "-->>" } else { "->>" };
        out.push_str(&format!("    {}{op}{}: {}\n", id(&e.from), id(&e.to), e.label));
    }
}

fn mm_class(spec: &Spec, out: &mut String) {
    let id = mm_id;
    out.push_str("classDiagram\n");
    for n in &spec.nodes {
        let mut lines = n.label.lines();
        let name = id(&n.id) + &long_name(n).map(|l| format!("[{l}]")).unwrap_or_default();
        let members: Vec<&str> = lines.by_ref().skip(1).collect();
        if members.is_empty() {
            out.push_str(&format!("    class {name}\n"));
        } else {
            out.push_str(&format!("    class {name} {{\n"));
            for m in members {
                out.push_str(&format!("        {m}\n"));
            }
            out.push_str("    }\n");
        }
    }
    for e in &spec.edges {
        let op = match e.style.as_str() {
            "inherit" => "--|>",
            "realize" => "..|>",
            "composition" => "*--",
            "aggregation" => "o--",
            "depends" => "..>",
            "dotted" => "..",
            "line" => "--",
            _ => "-->",
        };
        let label = if e.label.is_empty() { String::new() } else { format!(" : {}", e.label) };
        out.push_str(&format!("    {} {op} {}{label}\n", id(&e.from), id(&e.to)));
    }
}

fn mm_er(spec: &Spec, out: &mut String) {
    let id = mm_id;
    out.push_str("erDiagram\n");
    for e in &spec.edges {
        let card = match e.style.as_str() {
            "many-many" => "}o--o{",
            "one-one" => "||--||",
            _ => "||--o{",
        };
        let label = if e.label.is_empty() { "\"\"".to_string() } else { format!("\"{}\"", e.label) };
        out.push_str(&format!("    {} {card} {} : {label}\n", id(&e.from), id(&e.to)));
    }
    for n in &spec.nodes {
        let attrs: Vec<&str> = n.label.lines().skip(1).collect();
        let name = id(&n.id) + &long_name(n).map(|l| format!("[{l}]")).unwrap_or_default();
        if attrs.is_empty() {
            out.push_str(&format!("    {name}\n"));
        } else {
            out.push_str(&format!("    {name} {{\n"));
            for a in attrs {
                out.push_str(&format!("        {a}\n"));
            }
            out.push_str("    }\n");
        }
    }
}

fn mm_state(spec: &Spec, out: &mut String) {
    let id = mm_id;
    out.push_str("stateDiagram-v2\n");
    let name = |n: &str| -> String {
        match spec.nodes.iter().find(|x| x.id == n).map(|x| x.shape.as_str()) {
            Some("start") | Some("end") => "[*]".into(),
            _ => id(n),
        }
    };
    for n in spec.nodes.iter().filter(|n| n.shape == "state" && n.label != n.id) {
        out.push_str(&format!("    state \"{}\" as {}\n", n.label.replace('\n', " "), id(&n.id)));
    }
    for e in &spec.edges {
        let label = if e.label.is_empty() { String::new() } else { format!(" : {}", e.label) };
        out.push_str(&format!("    {} --> {}{label}\n", name(&e.from), name(&e.to)));
    }
}

fn mm_mindmap(spec: &Spec, out: &mut String) {
    out.push_str("mindmap\n");
    let children = |p: &str| -> Vec<&SNode> {
        spec.parents.iter().filter(|(_, par)| par == p).filter_map(|(c, _)| spec.nodes.iter().find(|n| &n.id == c)).collect()
    };
    let root = spec.nodes.iter().find(|n| !spec.parents.iter().any(|(c, _)| c == &n.id));
    let mut stack: Vec<(&SNode, usize)> = root.map(|r| vec![(r, 1)]).unwrap_or_default();
    let mut guard = 0;
    while let Some((n, depth)) = stack.pop() {
        guard += 1;
        if guard > MAX_ITEMS {
            break;
        }
        let text = n.label.replace('\n', " ");
        if depth == 1 {
            out.push_str(&format!("  root(({text}))\n"));
        } else {
            out.push_str(&format!("{}{text}\n", "  ".repeat(depth)));
        }
        for c in children(&n.id).into_iter().rev() {
            stack.push((c, depth + 1));
        }
    }
}

fn mm_flowchart(spec: &Spec, out: &mut String) {
    let id = mm_id;
    out.push_str(&format!("flowchart {}\n", if spec.direction.is_empty() { "TD" } else { &spec.direction }));
    let shape = |n: &SNode| -> (String, String) {
        let (o, c) = match n.shape.as_str() {
            "decision" => ("{", "}"),
            "terminator" | "start" | "end" => ("([", "])"),
            "database" => ("[(", ")]"),
            "data" => ("[/", "/]"),
            "manual" => ("[/", "\\]"),
            "circle" => ("((", "))"),
            "subprocess" => ("[[", "]]"),
            "preparation" => ("{{", "}}"),
            "rounded" | "state" | "task" => ("(", ")"),
            _ => ("[", "]"),
        };
        (o.to_string(), c.to_string())
    };
    let mut grouped: BTreeMap<String, Vec<&SNode>> = BTreeMap::new();
    for n in &spec.nodes {
        if let Some(g) = &n.group {
            grouped.entry(g.clone()).or_default().push(n);
        }
    }
    for n in spec.nodes.iter().filter(|n| n.group.is_none()) {
        let (o, c) = shape(n);
        out.push_str(&format!("    {}{o}{}{c}\n", id(&n.id), mm_escape(&n.label)));
    }
    for (g, nodes) in &grouped {
        let label = spec.groups.iter().find(|(i, _)| i == g).map(|(_, l)| l.clone()).unwrap_or_else(|| g.clone());
        out.push_str(&format!("    subgraph {} [{}]\n", id(g), mm_escape(&label)));
        for n in nodes {
            let (o, c) = shape(n);
            out.push_str(&format!("        {}{o}{}{c}\n", id(&n.id), mm_escape(&n.label)));
        }
        out.push_str("    end\n");
    }
    for e in &spec.edges {
        let op = match e.style.as_str() {
            "dotted" => "-.->",
            "thick" => "==>",
            "line" => "---",
            _ => "-->",
        };
        if e.label.is_empty() {
            out.push_str(&format!("    {} {op} {}\n", id(&e.from), id(&e.to)));
        } else {
            out.push_str(&format!("    {} {op}|{}| {}\n", id(&e.from), mm_escape(&e.label), id(&e.to)));
        }
    }
}

/// Emits Mermaid.
pub fn emit_mermaid(spec: &Spec) -> String {
    let mut out = String::new();
    match spec.kind.as_str() {
        "sequence" => mm_sequence(spec, &mut out),
        "class" => mm_class(spec, &mut out),
        "er" => mm_er(spec, &mut out),
        "state" => mm_state(spec, &mut out),
        "mindmap" => mm_mindmap(spec, &mut out),
        _ => mm_flowchart(spec, &mut out),
    }
    out
}

// ------------------------------------------------------------------------------------------
// PlantUML (subset)

/// Parses a PlantUML subset.
pub fn parse_plantuml(src: &str) -> Result<Spec, FormatError> {
    if src.len() > MAX_CODE {
        return Err(FormatError::TooLarge);
    }
    let lines: Vec<&str> = src
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with('\'')
                && !l.starts_with("@start")
                && !l.starts_with("@end")
                && !l.starts_with("skinparam")
                && !l.starts_with("title")
        })
        .collect();
    let text = lines.join("\n");
    let mut spec = Spec::default();
    let has = |k: &str| lines.iter().any(|l| l.starts_with(k));
    spec.kind = if has("class ") || has("interface ") || has("abstract ") || text.contains("<|--") || text.contains("--|>") {
        "class".into()
    } else if has("participant ")
        || (text.contains("->") && !text.contains("-->") && !text.contains('[') && !has("actor "))
        || (has("actor ") && !text.contains('('))
    {
        "sequence".into()
    } else if text.contains("[*]") {
        "state".into()
    } else if has("actor ") || text.contains('(') {
        "usecase".into()
    } else {
        "flowchart".into()
    };
    match spec.kind.as_str() {
        "class" => {
            let converted: Vec<String> = lines
                .iter()
                .map(|l| {
                    l.replace("interface ", "class ").replace("abstract class ", "class ").replace("abstract ", "class ").replace("enum ", "class ")
                })
                .collect();
            let refs: Vec<&str> = converted.iter().map(String::as_str).collect();
            mermaid_class(&mut spec, &refs)?;
        }
        "sequence" => {
            for l in &lines {
                for kw in ["participant ", "actor ", "database ", "boundary ", "control ", "entity "] {
                    if let Some(rest) = l.strip_prefix(kw) {
                        let (label, id) = match rest.split_once(" as ") {
                            Some((a, b)) => (unquote(a), b.trim().to_string()),
                            None => (unquote(rest), unquote(rest)),
                        };
                        spec.node(&id, Some(&label), Some("lifeline"), None)?;
                    }
                }
                let ops = ["-->", "->>", "->"];
                if let Some((a, op, rest)) = ops.iter().find_map(|op| l.split_once(op).map(|(a, b)| (a, *op, b))) {
                    let (b, msg) = rest.split_once(':').unwrap_or((rest, ""));
                    let (a, b) = (a.trim(), b.trim());
                    if a.is_empty() || b.is_empty() {
                        continue;
                    }
                    spec.node(a, None, Some("lifeline"), None)?;
                    spec.node(b, None, Some("lifeline"), None)?;
                    spec.edge(a, b, msg, if op == "-->" { "reply" } else { "message" })?;
                }
            }
        }
        "state" => mermaid_state(&mut spec, &lines)?,
        "usecase" => {
            let mut alias: HashMap<String, String> = HashMap::new();
            for l in &lines {
                if let Some(rest) = l.strip_prefix("actor ") {
                    let (label, id) = match rest.split_once(" as ") {
                        Some((a, b)) => (unquote(a), b.trim().to_string()),
                        None => (unquote(rest), unquote(rest).trim_matches(':').to_string()),
                    };
                    spec.node(&id, Some(&label), Some("actor"), None)?;
                    alias.insert(rest.trim().to_string(), id);
                    continue;
                }
                if let Some(rest) = l.strip_prefix("usecase ") {
                    let (label, id) = match rest.split_once(" as ") {
                        Some((a, b)) => (unquote(a.trim_matches(|c| c == '(' || c == ')')), b.trim().to_string()),
                        None => (unquote(rest), unquote(rest)),
                    };
                    spec.node(&id, Some(&label), Some("usecase"), None)?;
                    continue;
                }
                if let Some((a, rest)) = l.split_once("-->").or_else(|| l.split_once("->")).or_else(|| l.split_once("--")) {
                    let (b, label) = rest.split_once(':').unwrap_or((rest, ""));
                    let a = uc_node(&mut spec, &alias, a)?;
                    let b = uc_node(&mut spec, &alias, b)?;
                    spec.edge(&a, &b, label, "arrow")?;
                }
            }
        }
        _ => {
            for l in &lines {
                for kw in ["rectangle ", "node ", "component ", "database ", "cloud "] {
                    if let Some(rest) = l.strip_prefix(kw) {
                        let rest = rest.trim_end_matches('{').trim();
                        let (label, id) = match rest.split_once(" as ") {
                            Some((a, b)) => (unquote(a.trim_matches(|c| c == '[' || c == ']')), b.trim().to_string()),
                            None => (unquote(rest.trim_matches(|c| c == '[' || c == ']')), unquote(rest.trim_matches(|c| c == '[' || c == ']'))),
                        };
                        spec.node(&id, Some(&label), Some(if kw == "database " { "database" } else { "component" }), None)?;
                    }
                }
                if let Some((a, rest)) = l.split_once("-->").or_else(|| l.split_once("->")) {
                    let (b, label) = rest.split_once(':').unwrap_or((rest, ""));
                    let clean = |s: &str| s.trim().trim_matches(|c| c == '[' || c == ']').to_string();
                    let (a, b) = (clean(a), clean(b));
                    spec.node(&a, None, None, None)?;
                    spec.node(&b, None, None, None)?;
                    spec.edge(&a, &b, label, "arrow")?;
                }
            }
        }
    }
    Ok(spec)
}

fn uc_node(spec: &mut Spec, alias: &HashMap<String, String>, t: &str) -> Result<String, FormatError> {
    let t = t.trim();
    if let Some(u) = t.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        spec.node(u, Some(u), Some("usecase"), None)?;
        return Ok(u.to_string());
    }
    let id = alias.get(t).cloned().unwrap_or_else(|| t.trim_matches(':').to_string());
    spec.node(&id, None, None, None)?;
    Ok(id)
}

/// Emits PlantUML.
pub fn emit_plantuml(spec: &Spec) -> String {
    let id = |s: &str| -> String { s.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect() };
    let mut out = String::from("@startuml\n");
    match spec.kind.as_str() {
        "class" => {
            for n in &spec.nodes {
                let members: Vec<&str> = n.label.lines().skip(1).collect();
                let name = long_name(n).map(|l| format!("{l} as ")).unwrap_or_default() + &id(&n.id);
                if members.is_empty() {
                    out.push_str(&format!("class {name}\n"));
                } else {
                    out.push_str(&format!("class {name} {{\n"));
                    for m in members {
                        out.push_str(&format!("  {m}\n"));
                    }
                    out.push_str("}\n");
                }
            }
            for e in &spec.edges {
                let op = match e.style.as_str() {
                    "inherit" => "--|>",
                    "composition" => "*--",
                    "aggregation" => "o--",
                    "depends" => "..>",
                    "realize" => "..|>",
                    _ => "-->",
                };
                let label = if e.label.is_empty() { String::new() } else { format!(" : {}", e.label) };
                out.push_str(&format!("{} {op} {}{label}\n", id(&e.from), id(&e.to)));
            }
        }
        "sequence" => {
            for n in &spec.nodes {
                out.push_str(&format!("participant \"{}\" as {}\n", n.label.replace('\n', " "), id(&n.id)));
            }
            for e in &spec.edges {
                let op = if e.style == "reply" { "-->" } else { "->" };
                out.push_str(&format!("{} {op} {} : {}\n", id(&e.from), id(&e.to), e.label));
            }
        }
        "usecase" => {
            for n in &spec.nodes {
                if n.shape == "actor" {
                    out.push_str(&format!("actor \"{}\" as {}\n", n.label, id(&n.id)));
                } else {
                    out.push_str(&format!("usecase \"{}\" as {}\n", n.label, id(&n.id)));
                }
            }
            for e in &spec.edges {
                out.push_str(&format!("{} --> {}\n", id(&e.from), id(&e.to)));
            }
        }
        "state" => {
            for e in &spec.edges {
                let name = |n: &str| match spec.nodes.iter().find(|x| x.id == n).map(|x| x.shape.as_str()) {
                    Some("start") | Some("end") => "[*]".to_string(),
                    _ => id(n),
                };
                let label = if e.label.is_empty() { String::new() } else { format!(" : {}", e.label) };
                out.push_str(&format!("{} --> {}{label}\n", name(&e.from), name(&e.to)));
            }
        }
        _ => {
            for n in &spec.nodes {
                out.push_str(&format!("rectangle \"{}\" as {}\n", n.label.replace('\n', " "), id(&n.id)));
            }
            for e in &spec.edges {
                let label = if e.label.is_empty() { String::new() } else { format!(" : {}", e.label) };
                out.push_str(&format!("{} --> {}{label}\n", id(&e.from), id(&e.to)));
            }
        }
    }
    out.push_str("@enduml\n");
    out
}

// ------------------------------------------------------------------------------------------
// DOT

fn dot_tokens(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') || c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if c == '"' {
            let mut s = String::new();
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    s.push(if chars[i] == 'n' { '\n' } else { chars[i] });
                } else {
                    s.push(chars[i]);
                }
                i += 1;
            }
            i += 1;
            out.push(format!("\"{s}"));
        } else if c == '-' && matches!(chars.get(i + 1), Some('>') | Some('-')) {
            out.push(chars[i..i + 2].iter().collect());
            i += 2;
        } else if "{}[];=,".contains(c) {
            out.push(c.to_string());
            i += 1;
        } else {
            let mut s = String::new();
            while i < chars.len()
                && !chars[i].is_whitespace()
                && !"{}[];=,\"".contains(chars[i])
                && !(chars[i] == '-' && matches!(chars.get(i + 1), Some('>') | Some('-')))
            {
                s.push(chars[i]);
                i += 1;
            }
            if s.is_empty() {
                i += 1;
            } else {
                out.push(s);
            }
        }
    }
    out
}

fn tok_text(t: &str) -> String {
    t.strip_prefix('"').map(String::from).unwrap_or_else(|| t.to_string())
}

/// Parses Graphviz DOT.
pub fn parse_dot(src: &str) -> Result<Spec, FormatError> {
    if src.len() > MAX_CODE {
        return Err(FormatError::TooLarge);
    }
    let toks = dot_tokens(src);
    let mut spec = Spec { kind: "flowchart".into(), direction: "TB".into(), ..Spec::default() };
    let mut i = toks.iter().position(|t| t == "{").ok_or_else(|| bad("DOT: no graph body"))? + 1;
    let mut groups: Vec<Option<String>> = vec![None];
    let attrs = |toks: &[String], i: &mut usize| -> Vec<(String, String)> {
        let mut out = Vec::new();
        if toks.get(*i).map(String::as_str) != Some("[") {
            return out;
        }
        *i += 1;
        while let Some(t) = toks.get(*i) {
            if t == "]" {
                *i += 1;
                break;
            }
            if t == "," || t == ";" {
                *i += 1;
                continue;
            }
            let k = tok_text(t);
            if toks.get(*i + 1).map(String::as_str) == Some("=") {
                let v = toks.get(*i + 2).map(|v| tok_text(v)).unwrap_or_default();
                out.push((k, v));
                *i += 3;
            } else {
                *i += 1;
            }
        }
        out
    };
    let shape_of = |s: &str| match s {
        "diamond" => "decision",
        "ellipse" | "oval" | "circle" => "circle",
        "cylinder" => "database",
        "parallelogram" => "data",
        "hexagon" => "preparation",
        _ => "process",
    };
    let mut steps = 0;
    while i < toks.len() {
        steps += 1;
        if steps > 10 * MAX_ITEMS {
            return Err(FormatError::TooLarge);
        }
        let t = toks[i].clone();
        match t.as_str() {
            "}" => {
                groups.pop();
                i += 1;
                if groups.is_empty() {
                    break;
                }
            }
            ";" | "," => i += 1,
            "subgraph" => {
                let name = toks.get(i + 1).filter(|x| *x != "{").map(|x| tok_text(x)).unwrap_or_else(|| format!("g{}", spec.groups.len() + 1));
                spec.groups.push((name.clone(), name.clone()));
                groups.push(Some(name));
                i = toks.iter().skip(i).position(|x| x == "{").map(|p| p + i + 1).unwrap_or(toks.len());
            }
            "graph" | "node" | "edge" => {
                i += 1;
                let _ = attrs(&toks, &mut i);
            }
            _ => {
                if toks.get(i + 1).map(String::as_str) == Some("=") {
                    let v = toks.get(i + 2).map(|v| tok_text(v)).unwrap_or_default();
                    if t == "rankdir" {
                        spec.direction = v;
                    } else if t == "label"
                        && let Some(Some(g)) = groups.last()
                        && let Some(entry) = spec.groups.iter_mut().find(|(id, _)| id == g)
                    {
                        entry.1 = v;
                    }
                    i += 3;
                    continue;
                }
                // node or chain a -> b -> c [attrs]
                let mut chain = vec![tok_text(&t)];
                i += 1;
                while matches!(toks.get(i).map(String::as_str), Some("->") | Some("--")) {
                    if let Some(n) = toks.get(i + 1) {
                        chain.push(tok_text(n));
                    }
                    i += 2;
                }
                let a = attrs(&toks, &mut i);
                let get = |k: &str| a.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
                let group = groups.last().cloned().flatten();
                if chain.len() == 1 {
                    let shape = get("shape").map(|s| shape_of(&s).to_string());
                    spec.node(&chain[0], get("label").as_deref(), shape.as_deref(), group.as_deref())?;
                } else {
                    for n in &chain {
                        spec.node(n, None, None, group.as_deref())?;
                    }
                    let style = if get("style").as_deref() == Some("dashed") { "dotted" } else { "arrow" };
                    for w in chain.windows(2) {
                        spec.edge(&w[0], &w[1], &get("label").unwrap_or_default(), style)?;
                    }
                }
            }
        }
    }
    Ok(spec)
}

/// Emits DOT.
pub fn emit_dot(spec: &Spec) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
    let mut out = format!("digraph G {{\n  rankdir={};\n", if spec.direction.is_empty() || spec.direction == "TD" { "TB" } else { &spec.direction });
    let shape = |s: &str| match s {
        "decision" => "diamond",
        "circle" | "start" | "end" => "ellipse",
        "database" => "cylinder",
        "data" => "parallelogram",
        "preparation" => "hexagon",
        _ => "box",
    };
    let mut grouped: BTreeMap<String, Vec<&SNode>> = BTreeMap::new();
    for n in &spec.nodes {
        match &n.group {
            Some(g) => grouped.entry(g.clone()).or_default().push(n),
            None => out.push_str(&format!("  {} [label={}, shape={}];\n", q(&n.id), q(&n.label), shape(&n.shape))),
        }
    }
    for (g, nodes) in &grouped {
        let label = spec.groups.iter().find(|(i, _)| i == g).map(|(_, l)| l.clone()).unwrap_or_else(|| g.clone());
        out.push_str(&format!("  subgraph {} {{\n    label={};\n", q(&format!("cluster_{g}")), q(&label)));
        for n in nodes {
            out.push_str(&format!("    {} [label={}, shape={}];\n", q(&n.id), q(&n.label), shape(&n.shape)));
        }
        out.push_str("  }\n");
    }
    for e in &spec.edges {
        let mut a = Vec::new();
        if !e.label.is_empty() {
            a.push(format!("label={}", q(&e.label)));
        }
        if e.style == "dotted" {
            a.push("style=dashed".into());
        }
        let attrs = if a.is_empty() { String::new() } else { format!(" [{}]", a.join(", ")) };
        out.push_str(&format!("  {} -> {}{attrs};\n", q(&e.from), q(&e.to)));
    }
    out.push_str("}\n");
    out
}

// ------------------------------------------------------------------------------------------
// Spec ↔ document

fn master_for(kind: &str, shape: &str) -> &'static str {
    match (kind, shape) {
        (_, "decision") => "flow.decision",
        (_, "terminator") => "flow.terminator",
        (_, "data") => "flow.data",
        (_, "database") => "flow.database",
        (_, "subprocess") => "flow.predefined",
        (_, "preparation") => "flow.preparation",
        (_, "manual") => "flow.manualInput",
        (_, "circle") => "basic.circle",
        (_, "rounded") => "basic.roundedRectangle",
        (_, "class") => "uml.class",
        (_, "table") => "er.table",
        (_, "state") => "uml.state",
        (_, "start") => "uml.initial",
        (_, "end") => "uml.final",
        (_, "actor") => "uml.actor",
        (_, "usecase") => "uml.useCase",
        (_, "lifeline") => "uml.lifeline",
        (_, "central") => "mind.central",
        (_, "topic") => "mind.topic",
        (_, "component") => "uml.component",
        _ => "flow.process",
    }
}

fn edge_master(style: &str) -> &'static str {
    match style {
        "inherit" => "uml.inheritance",
        "depends" => "uml.dependency",
        "realize" => "uml.realization",
        "composition" => "uml.composition",
        "aggregation" => "uml.aggregation",
        "message" | "reply" => "uml.message",
        "one-many" | "one-one" | "many-many" => "er.oneToMany",
        "line" => "basic.line",
        _ => "basic.connector",
    }
}

/// The shape hint for a master id.
pub fn shape_hint(master: &str, role: &str) -> &'static str {
    match master {
        "flow.decision" | "bpmn.exclusiveGateway" | "bpmn.parallelGateway" => "decision",
        "flow.terminator" => "terminator",
        "flow.data" | "flow.manualInput" | "bpmn.dataObject" => "data",
        "flow.database" => "database",
        "flow.predefined" | "bpmn.subprocess" => "subprocess",
        "flow.preparation" => "preparation",
        "basic.circle" | "basic.ellipse" | "flow.onPage" | "bpmn.startEvent" | "bpmn.endEvent" | "bpmn.intermediateEvent" => "circle",
        "basic.roundedRectangle" | "bpmn.task" => "rounded",
        "uml.class" | "uml.interface" => "class",
        "er.table" | "er.entity" | "er.weakEntity" => "table",
        "uml.state" => "state",
        "uml.initial" => "start",
        "uml.final" => "end",
        "uml.actor" => "actor",
        "uml.useCase" => "usecase",
        "uml.lifeline" => "lifeline",
        "mind.central" => "central",
        "mind.topic" => "topic",
        "uml.component" => "component",
        _ => match role {
            "decision" => "decision",
            "terminator" => "terminator",
            _ => "process",
        },
    }
}

/// Builds a laid-out document page from a spec (connectors are routed when the engine opens it).
pub fn to_document(spec: &Spec) -> Document {
    let mut doc = Document::new();
    doc.meta.diagram_type = match spec.kind.as_str() {
        "class" => "uml.class",
        "sequence" => "uml.sequence",
        "state" => "uml.state",
        other => other,
    }
    .to_string();
    let page = &mut doc.pages[0];
    let mut ids: HashMap<String, ShapeId> = HashMap::new();
    let mut next = 1u64;
    let size = |master: &str| -> (f64, f64) {
        visiocraft_doc::stencils::all()
            .into_iter()
            .find(|m| m.id == master)
            .map(|m| {
                (
                    m.shape.cells.get(names::WIDTH).map(|c| c.value.num()).unwrap_or(1.0),
                    m.shape.cells.get(names::HEIGHT).map(|c| c.value.num()).unwrap_or(0.75),
                )
            })
            .unwrap_or((1.0, 0.75))
    };
    // Node sizes grow with their text.
    let mut nodes: Vec<(ShapeId, &SNode, &'static str, f64, f64)> = Vec::new();
    for n in &spec.nodes {
        let master = master_for(&spec.kind, &n.shape);
        let (mut w, mut h) = size(master);
        let lines = n.label.lines().count().max(1) as f64;
        let longest = n.label.lines().map(|l| visiocraft_text::measure(l, 0.1528)).fold(0.0, f64::max);
        if !matches!(n.shape.as_str(), "start" | "end" | "circle" | "actor" | "lifeline") {
            w = w.max(longest + 0.3);
            h = h.max(lines * 0.22 + if n.shape == "class" { 0.5 } else { 0.25 });
        }
        let id = ShapeId(next);
        next += 1;
        ids.insert(n.id.clone(), id);
        nodes.push((id, n, master, w, h));
    }
    // Layout.
    let lnodes: Vec<LNode> = nodes.iter().map(|(id, _, _, w, h)| LNode { id: id.0, w: *w, h: *h }).collect();
    let ledges: Vec<LEdge> = spec
        .edges
        .iter()
        .filter_map(|e| {
            let (a, b) = (ids.get(&e.from)?.0, ids.get(&e.to)?.0);
            // Parents above their children.
            let up = matches!(e.style.as_str(), "inherit" | "realize");
            Some(if up { LEdge { from: b, to: a } } else { LEdge { from: a, to: b } })
        })
        .collect();
    let mut pos: HashMap<u64, Point> = HashMap::new();
    if spec.kind == "sequence" {
        for (i, (id, ..)) in nodes.iter().enumerate() {
            pos.insert(id.0, Point::new(1.2 + i as f64 * 2.4, 6.0));
        }
    } else {
        let algo = match spec.kind.as_str() {
            "mindmap" => Algo::MindMap,
            _ => Algo::Layered,
        };
        let dir = Direction::parse(&spec.direction);
        pos = layout(&lnodes, &ledges, algo, &Options { direction: dir, node_gap: 0.6, layer_gap: 0.8, origin: Point::new(0.8, 10.0) });
    }
    // Containers for groups.
    let mut group_ids: HashMap<String, ShapeId> = HashMap::new();
    for (g, label) in &spec.groups {
        let members: Vec<&(ShapeId, &SNode, &str, f64, f64)> = nodes.iter().filter(|(_, n, ..)| n.group.as_deref() == Some(g.as_str())).collect();
        let mut r: Option<visiocraft_doc::kurbo::Rect> = None;
        for (id, _, _, w, h) in &members {
            if let Some(p) = pos.get(&id.0) {
                let b = visiocraft_doc::kurbo::Rect::from_center_size(*p, (*w, *h));
                r = Some(r.map_or(b, |x| x.union(b)));
            }
        }
        let Some(r) = r else { continue };
        let r = r.inflate(0.35, 0.35);
        let id = ShapeId(next);
        next += 1;
        let mut c = Shape::new(id, ShapeKind::Container);
        c.master = Some("container.plain".into());
        c.container = Some(visiocraft_doc::ContainerKind::Plain);
        c.text = Some(label.clone());
        c.set(names::PIN_X, r.center().x);
        c.set(names::PIN_Y, r.center().y + 0.15);
        c.set(names::WIDTH, r.width());
        c.set(names::HEIGHT, r.height() + 0.3);
        page.add(c);
        group_ids.insert(g.clone(), id);
    }
    for (id, n, master, w, h) in &nodes {
        let mut s = Shape::new(*id, ShapeKind::Shape);
        s.master = Some(master.to_string());
        if let Some(m) = visiocraft_doc::stencils::all().into_iter().find(|m| m.id == *master) {
            s.kind = m.shape.kind;
        }
        s.text = Some(n.label.clone());
        let p = pos.get(&id.0).copied().unwrap_or(Point::new(1.0, 1.0));
        s.set(names::PIN_X, p.x);
        s.set(names::PIN_Y, p.y);
        s.set(names::WIDTH, *w);
        s.set(names::HEIGHT, *h);
        s.member_of = n.group.as_ref().and_then(|g| group_ids.get(g)).copied();
        if n.shape == "lifeline" {
            let height = 1.0 + spec.edges.len() as f64 * 0.45 + 0.5;
            s.set(names::HEIGHT, height);
            s.set(names::PIN_Y, 8.0 - height / 2.0);
            // One connection point per message row.
            let k = spec.edges.len().max(1);
            for i in 0..k {
                s.cells.insert(format!("Connections.X{}", i + 1), Cell::formula("Width*0.5"));
                s.cells.insert(format!("Connections.Y{}", i + 1), Cell::value(height - 0.9 - i as f64 * 0.45));
            }
            s.connections = Some(k);
        }
        page.add(s);
    }
    for (k, e) in spec.edges.iter().enumerate() {
        let (Some(a), Some(b)) = (ids.get(&e.from), ids.get(&e.to)) else { continue };
        let id = ShapeId(next);
        next += 1;
        let mut c = Shape::new(id, ShapeKind::Connector);
        c.master = Some(edge_master(&e.style).to_string());
        if !e.label.is_empty() {
            c.text = Some(e.label.clone());
        }
        let static_points = spec.kind == "sequence";
        let point = if static_points { Some(k) } else { None };
        c.begin_glue = Some(Glue { shape: *a, point });
        c.end_glue = Some(Glue { shape: *b, point });
        match e.style.as_str() {
            "dotted" | "depends" | "reply" => c.set(names::LINE_PATTERN, 2.0),
            "thick" => c.set(names::LINE_WEIGHT, 0.03),
            "line" => c.set(names::END_ARROW, 0.0),
            "one-one" => c.set(names::END_ARROW, 10.0),
            "many-many" => c.set(names::BEGIN_ARROW, 11.0),
            _ => {}
        }
        if static_points {
            c.set(names::ROUTE_STYLE, 2.0);
        }
        page.add(c);
    }
    doc.next_id = next;
    doc
}

/// The spec of a page (its derived graph), for export to code.
pub fn from_page(doc: &Document, page: &Page) -> Spec {
    let g = visiocraft_graph::Graph::build(doc, page);
    // What the page holds says its kind: the drawing's own may be that of another page.
    let has = |masters: &[&str]| g.nodes.values().any(|n| masters.contains(&n.master.as_str()));
    let kind = if has(&["uml.lifeline"]) {
        "sequence"
    } else if has(&["uml.class", "uml.interface"]) {
        "class"
    } else if has(&["er.table", "er.entity"]) {
        "er"
    } else if has(&["mind.central"]) {
        "mindmap"
    } else if has(&["uml.state", "uml.initial"]) {
        "state"
    } else {
        "flowchart"
    }
    .to_string();
    // Classes and tables go by their name when it can be an id and no other has it.
    let mut names_of: HashMap<ShapeId, String> = HashMap::new();
    if kind == "class" || kind == "er" {
        let name = |t: &str| t.lines().next().unwrap_or("").trim().to_string();
        let mut times: HashMap<String, usize> = HashMap::new();
        for n in g.nodes.values() {
            *times.entry(name(&n.text)).or_default() += 1;
        }
        for n in g.nodes.values() {
            let t = name(&n.text);
            let plain = t.chars().next().is_some_and(char::is_alphabetic) && t.chars().all(|c| c.is_alphanumeric() || c == '_');
            if plain && times.get(&t) == Some(&1) {
                names_of.insert(n.id, t);
            }
        }
    }
    let id = |s: ShapeId| names_of.get(&s).cloned().unwrap_or_else(|| format!("n{}", s.0));
    let mut spec = Spec { kind: kind.clone(), direction: "TD".into(), ..Spec::default() };
    // Sequence: participants left to right.
    let mut nodes: Vec<&visiocraft_graph::Node> = g.nodes.values().collect();
    nodes.sort_by(|a, b| {
        a.bounds[0]
            .partial_cmp(&b.bounds[0])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.bounds[3].partial_cmp(&a.bounds[3]).unwrap_or(std::cmp::Ordering::Equal))
    });
    for n in nodes {
        let hint = shape_hint(&n.master, &n.role);
        let label = if n.text.is_empty() && !matches!(hint, "start" | "end") { id(n.id) } else { n.text.clone() };
        spec.nodes.push(SNode { id: id(n.id), label, shape: hint.to_string(), group: n.container.map(|c| format!("g{}", c.0)) });
    }
    for c in g.containers.values() {
        spec.groups.push((format!("g{}", c.id.0), if c.text.is_empty() { format!("g{}", c.id.0) } else { c.text.clone() }));
    }
    let mut edges: Vec<&visiocraft_graph::Edge> = g.edges.values().collect();
    // Messages top to bottom.
    edges.sort_by(|a, b| {
        let y = |e: &visiocraft_graph::Edge| page.shape(e.id).map(|s| doc.num(s, names::BEGIN_Y)).unwrap_or(0.0);
        y(b).partial_cmp(&y(a)).unwrap_or(std::cmp::Ordering::Equal)
    });
    for e in edges {
        let master = page.shape(e.id).and_then(|s| s.master.clone()).unwrap_or_default();
        let dashed = page.shape(e.id).map(|s| doc.num(s, names::LINE_PATTERN) as i64 == 2).unwrap_or(false);
        let style = match master.as_str() {
            "uml.inheritance" => "inherit",
            "uml.dependency" => "depends",
            "uml.realization" => "realize",
            "uml.composition" => "composition",
            "uml.aggregation" => "aggregation",
            "uml.message" if dashed => "reply",
            "uml.message" => "message",
            "er.oneToMany" => "one-many",
            "basic.line" | "mind.branch" => "line",
            _ if dashed => "dotted",
            _ => "arrow",
        };
        spec.edges.push(SEdge { from: id(e.from), to: id(e.to), label: e.text.clone(), style: style.into() });
        if kind == "mindmap" {
            spec.parents.push((id(e.to), id(e.from)));
        }
    }
    spec
}

/// Parses code in a language (`mermaid`, `plantuml`, `dot`).
pub fn parse(lang: &str, code: &str) -> Result<Spec, FormatError> {
    match lang.to_ascii_lowercase().as_str() {
        "mermaid" | "mmd" => parse_mermaid(code),
        "plantuml" | "puml" | "uml" => parse_plantuml(code),
        "dot" | "gv" | "graphviz" => parse_dot(code),
        other => Err(FormatError::Unsupported(other.to_string())),
    }
}

/// Emits code in a language.
pub fn emit(lang: &str, spec: &Spec) -> Result<String, FormatError> {
    match lang.to_ascii_lowercase().as_str() {
        "mermaid" | "mmd" => Ok(emit_mermaid(spec)),
        "plantuml" | "puml" | "uml" => Ok(emit_plantuml(spec)),
        "dot" | "gv" | "graphviz" => Ok(emit_dot(spec)),
        other => Err(FormatError::Unsupported(other.to_string())),
    }
}

#[cfg(test)]
mod tests;
