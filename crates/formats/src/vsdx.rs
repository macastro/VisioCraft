//! VSDX (Visio 2013+ drawing): an OPC package (ECMA-376 part 2) of XML parts described by the
//! public [MS-VSDX] specification and Microsoft's Visio file format reference.
//!
//! **Reading** materializes masters into their instances (each shape carries the cells it shows),
//! keeps every cell as a cell (formulas VisioCraft can't evaluate are kept with their last value
//! and flagged `unsupported`), keeps sections it doesn't model as raw XML on the shape, and keeps
//! package parts it doesn't regenerate byte for byte.
//!
//! **Writing** regenerates pages and masters and writes every preserved part back unchanged, so
//! open → save keeps what VisioCraft doesn't understand.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};

use base64::Engine;
use visiocraft_doc::{Cell, CellValue, Document, GeomSection, Glue, Master, Page, RowKind, Shape, ShapeId, ShapeKind, geom_cell, names};

use crate::FormatError;
use crate::xml::{Element, Node, escape, escape_text, parse};

const NS: &str = "http://schemas.microsoft.com/office/visio/2012/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL_DOC: &str = "http://schemas.microsoft.com/visio/2010/relationships/document";
const REL_PAGES: &str = "http://schemas.microsoft.com/visio/2010/relationships/pages";
const REL_PAGE: &str = "http://schemas.microsoft.com/visio/2010/relationships/page";
const REL_MASTERS: &str = "http://schemas.microsoft.com/visio/2010/relationships/masters";
const REL_MASTER: &str = "http://schemas.microsoft.com/visio/2010/relationships/master";
const MAX_PART: u64 = 128 * 1024 * 1024;
const MAX_PARTS: usize = 20_000;

/// Parts VisioCraft regenerates on save; all others are preserved.
fn regenerated(path: &str) -> bool {
    path == "[Content_Types].xml" || path.starts_with("visio/pages/") || path.starts_with("visio/masters/") || path == "visio/document.xml" && false
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn unb64(s: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD.decode(s.as_bytes()).unwrap_or_default()
}

fn bad(m: impl Into<String>) -> FormatError {
    FormatError::Invalid(m.into())
}

// ---------------------------------------------------------------------------------------------
// Reading

struct Package {
    parts: BTreeMap<String, Vec<u8>>,
}

impl Package {
    fn open(bytes: &[u8]) -> Result<Package, FormatError> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| bad(format!("not a VSDX package: {e}")))?;
        if zip.len() > MAX_PARTS {
            return Err(FormatError::TooLarge);
        }
        let mut parts = BTreeMap::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().map_err(|e| bad(e.to_string()))?.trim_start_matches('/').to_string();
            let mut buf = Vec::new();
            let n = f.by_ref().take(MAX_PART + 1).read_to_end(&mut buf).map_err(|e| bad(e.to_string()))? as u64;
            if n > MAX_PART {
                return Err(FormatError::TooLarge);
            }
            total += n;
            if total > 4 * MAX_PART {
                return Err(FormatError::TooLarge);
            }
            parts.insert(name, buf);
        }
        Ok(Package { parts })
    }
    fn xml(&self, path: &str) -> Result<Element, FormatError> {
        let b = self.parts.get(path).ok_or_else(|| bad(format!("missing part {path}")))?;
        parse(&String::from_utf8_lossy(b))
    }
    /// Relationships of a part: id → (type, resolved target path).
    fn rels(&self, part: &str) -> HashMap<String, (String, String)> {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        let rels_path = if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") };
        let mut out = HashMap::new();
        let Ok(x) = self.xml(&rels_path) else { return out };
        for r in x.children_named("Relationship") {
            let (Some(id), Some(t), Some(target)) = (r.attr("Id"), r.attr("Type"), r.attr("Target")) else { continue };
            out.insert(id.to_string(), (t.to_string(), resolve(dir, target)));
        }
        out
    }
}

/// Resolves a relationship target against a part's directory.
fn resolve(dir: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = if dir.is_empty() { vec![] } else { dir.split('/').collect() };
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A colour value: `#RRGGBB`, or an index into the basic palette.
fn color_value(v: &str) -> CellValue {
    if v.starts_with('#') {
        return CellValue::Str(v.to_uppercase());
    }
    const PALETTE: [&str; 24] = [
        "#000000", "#FFFFFF", "#FF0000", "#00FF00", "#0000FF", "#FFFF00", "#FF00FF", "#00FFFF", "#800000", "#008000", "#000080", "#808000",
        "#800080", "#008080", "#C0C0C0", "#E6E6E6", "#CDCDCD", "#B3B3B3", "#9A9A9A", "#808080", "#666666", "#4D4D4D", "#333333", "#1A1A1A",
    ];
    match v.trim().parse::<usize>() {
        Ok(i) => CellValue::Str(PALETTE.get(i).unwrap_or(&"#000000").to_string()),
        Err(_) => CellValue::Str(v.to_string()),
    }
}

fn is_color(name: &str) -> bool {
    matches!(
        name,
        "LineColor"
            | "FillForegnd"
            | "FillBkgnd"
            | "Char.Color"
            | "ShdwForegnd"
            | "TextBkgnd"
            | "GlowColor"
            | "BevelDepthColor"
            | "BevelContourColor"
            | "GradientStopColor"
    )
}

/// A `<Cell>` → our cell.
fn cell_of(name: &str, c: &Element) -> Option<Cell> {
    let v = c.attr("V").unwrap_or("");
    let f = c.attr("F");
    if f == Some("Inh") {
        return None;
    }
    let value = if is_color(name) {
        color_value(v)
    } else if let Some(n) = num(v) {
        CellValue::Num(n)
    } else if v.is_empty() && c.attr("U") == Some("STR") || !v.is_empty() {
        CellValue::Str(v.to_string())
    } else {
        CellValue::Num(0.0)
    };
    let mut cell = Cell::value(value);
    if let Some(f) = f.filter(|f| !f.is_empty() && *f != "No Formula") {
        match visiocraft_cells::compile(f) {
            Ok(_) => cell.formula = Some(f.trim_start_matches('=').to_string()),
            Err(_) => {
                cell.formula = Some(f.to_string());
                cell.unsupported = true;
            }
        }
    }
    Some(cell)
}

fn n_is_index(n: &str) -> bool {
    !n.is_empty() && n.len() < 4 && n.chars().all(|c| c.is_ascii_digit())
}

/// `SETF(GetRef(Prop.X),"""text""")` or `SETF(GetRef(Prop.X),"Width*2")` → (cell, formula).
fn parse_setf(f: &str) -> Option<(String, String)> {
    let inner = f.trim().strip_prefix("SETF(")?.strip_suffix(')')?;
    let (target, value) = inner.split_once(',')?;
    let cell = target.trim().strip_prefix("GetRef(")?.strip_suffix(')')?.trim().to_string();
    let v = value.trim().strip_prefix('"')?.strip_suffix('"')?.replace("\"\"", "\"");
    // A quoted string inside the formula is a text value; anything else is a formula.
    let formula = match v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        Some(text) => text.to_string(),
        None => format!("={v}"),
    };
    Some((cell, formula))
}

/// The SETF formula for an action that sets `cell` to `formula` (`=…` formula or text).
fn setf(cell: &str, formula: &str) -> String {
    let inner = match formula.strip_prefix('=') {
        Some(f) => f.to_string(),
        None => format!("\"{}\"", formula),
    };
    format!("SETF(GetRef({cell}),\"{}\")", inner.replace('"', "\"\""))
}

/// Section names we model; others are kept as raw XML.
fn modelled_section(n: &str) -> bool {
    matches!(n, "Geometry" | "Connection" | "Property" | "User" | "Character" | "Paragraph" | "Control" | "Actions" | "FillGradient" | "LineGradient")
}

/// Reads a shape element's cells, sections and text into `sh` (overlaying what it has).
fn read_shape_content(e: &Element, sh: &mut Shape) {
    let mut preserved = String::new();
    for c in e.elements() {
        match c.local() {
            "Cell" => {
                if let Some(n) = c.attr("N")
                    && let Some(cell) = cell_of(n, c)
                {
                    sh.cells.insert(n.to_string(), cell);
                }
            }
            "Section" => {
                let n = c.attr("N").unwrap_or("");
                if !modelled_section(n) {
                    preserved.push_str(&c.to_xml());
                    continue;
                }
                read_section(n, c, sh, &mut preserved);
            }
            "Text" => sh.text = Some(c.text().replace("\r\n", "\n").replace(['\r', '\u{2028}'], "\n")),
            "Shapes" => {}
            _ => preserved.push_str(&c.to_xml()),
        }
    }
    if !preserved.is_empty() {
        let mut p = sh.preserved_xml.take().unwrap_or_default();
        p.push_str(&preserved);
        sh.preserved_xml = Some(p);
    }
}

/// The Actions section (menu, check mark, `SETF` actions).
fn read_actions(sec: &Element, sh: &mut Shape) {
    for (i, r) in sec.children_named("Row").enumerate().take(256) {
        let n = r.attr("IX").and_then(|v| v.parse::<usize>().ok()).unwrap_or(i) + 1;
        for c in r.children_named("Cell") {
            match c.attr("N") {
                Some(f @ ("Menu" | "Checked" | "Disabled")) => {
                    let name = format!("Actions.{n}.{f}");
                    if let Some(cell) = cell_of(&name, c) {
                        sh.cells.insert(name, cell);
                    }
                }
                Some("Action") => match c.attr("F").and_then(parse_setf) {
                    Some((cell, formula)) => {
                        sh.cells.insert(format!("Actions.{n}.SetCell"), Cell::value(cell.as_str()));
                        sh.cells.insert(format!("Actions.{n}.Formula"), Cell::value(formula.as_str()));
                    }
                    None => {
                        if let Some(cell) = cell_of("Action", c) {
                            sh.cells.insert(format!("Actions.{n}.Action"), cell);
                        }
                    }
                },
                _ => {}
            }
        }
    }
}

/// Property and User rows.
fn read_rows(n: &str, sec: &Element, sh: &mut Shape) {
    let prefix = if n == "Property" { names::PROP_PREFIX } else { names::USER_PREFIX };
    for r in sec.children_named("Row") {
        let Some(rn) = r.attr("N") else { continue };
        if let Some(c) = r.children_named("Cell").find(|c| c.attr("N") == Some("Value"))
            && let Some(cell) = cell_of("Value", c)
        {
            // VisioCraft command actions travel as User.vcAct{n}{Cmd|Params}.
            if let Some((n, f)) = rn.strip_prefix("vcAct").and_then(|x| x.find(|ch: char| !ch.is_ascii_digit()).map(|i| x.split_at(i)))
                && n_is_index(n)
                && matches!(f, "Cmd" | "Params")
            {
                sh.cells.insert(format!("Actions.{n}.{f}"), cell);
                continue;
            }
            sh.cells.insert(format!("{prefix}{rn}"), cell);
        }
        if let Some(l) = r.children_named("Cell").find(|c| c.attr("N") == Some("Label")).and_then(|c| c.attr("V")) {
            sh.cells.insert(format!("{prefix}{rn}.Label"), Cell::value(l));
        }
    }
}

fn read_section(n: &str, sec: &Element, sh: &mut Shape, preserved: &mut String) {
    match n {
        "Geometry" => {
            let s = sec.attr("IX").and_then(|i| i.parse::<usize>().ok()).unwrap_or(0) + 1;
            let mut gs = GeomSection::default();
            for c in sec.children_named("Cell") {
                match (c.attr("N"), c.attr("V")) {
                    (Some("NoFill"), Some(v)) => gs.no_fill = v == "1",
                    (Some("NoLine"), Some(v)) => gs.no_line = v == "1",
                    _ => {}
                }
            }
            let mut rows: Vec<(usize, RowKind, &Element)> = Vec::new();
            for r in sec.children_named("Row") {
                let ix = r.attr("IX").and_then(|i| i.parse::<usize>().ok()).unwrap_or(rows.len() + 1);
                match r.attr("T").and_then(RowKind::from_name) {
                    Some(k) => rows.push((ix, k, r)),
                    None => {
                        // A row kind we can't draw (NURBSTo, PolylineTo, SplineStart…): keep the
                        // section verbatim and draw what we can.
                        preserved.push_str(&r.to_xml());
                    }
                }
            }
            rows.sort_by_key(|r| r.0);
            for (i, (_, kind, r)) in rows.iter().enumerate() {
                gs.rows.push(*kind);
                for c in r.children_named("Cell") {
                    if let Some(p) = c.attr("N")
                        && let Some(cell) = cell_of(p, c)
                    {
                        sh.cells.insert(geom_cell(s, p, i + 1), cell);
                    }
                }
            }
            let geo = sh.geometry.get_or_insert_with(Vec::new);
            while geo.len() < s {
                geo.push(GeomSection::default());
            }
            if let Some(slot) = geo.get_mut(s - 1) {
                *slot = gs;
            }
        }
        "Connection" | "Control" => {
            let prefix = if n == "Connection" { names::CONNECTION_PREFIX } else { names::CONTROL_PREFIX };
            let mut count = 0;
            for (i, r) in sec.children_named("Row").enumerate().take(512) {
                let ix = r.attr("IX").and_then(|v| v.parse::<usize>().ok()).unwrap_or(i);
                count = count.max(ix + 1);
                for c in r.children_named("Cell") {
                    if let Some(p @ ("X" | "Y")) = c.attr("N")
                        && let Some(cell) = cell_of(p, c)
                    {
                        sh.cells.insert(format!("{prefix}{p}{}", ix + 1), cell);
                    }
                }
            }
            if n == "Connection" {
                sh.connections = Some(count);
            } else {
                sh.controls = Some(count);
            }
        }
        "FillGradient" | "LineGradient" => {
            for (i, r) in sec.children_named("Row").enumerate().take(10) {
                for c in r.children_named("Cell") {
                    if let Some(p) = c.attr("N")
                        && let Some(cell) = cell_of(p, c)
                    {
                        sh.cells.insert(format!("{n}.{p}{}", i + 1), cell);
                    }
                }
            }
        }
        "Actions" => read_actions(sec, sh),
        "Property" | "User" => read_rows(n, sec, sh),
        "Character" | "Paragraph" => {
            let prefix = if n == "Character" { "Char." } else { "Para." };
            let rows: Vec<&Element> = sec.children_named("Row").collect();
            if rows.len() > 1 {
                // Rich text runs we flatten: keep the whole section to write it back.
                preserved.push_str(&sec.to_xml());
            }
            if let Some(r) = rows.first() {
                for c in r.children_named("Cell") {
                    if let Some(p) = c.attr("N") {
                        let name = format!("{prefix}{p}");
                        if let Some(cell) = cell_of(&name, c) {
                            sh.cells.insert(name, cell);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// The role a master's name suggests (for validation and diagrams as code).
fn role_from_name(n: &str) -> &'static str {
    let n = n.to_ascii_lowercase();
    if n.contains("decision") {
        "decision"
    } else if n.contains("start") || n.contains("end") || n.contains("terminator") {
        "terminator"
    } else if n.contains("connector") || n.contains("flow") && n.contains("sequence") {
        "edge"
    } else if n.contains("process") {
        "process"
    } else if n.contains("data") {
        "data"
    } else if n.contains("document") {
        "document"
    } else {
        ""
    }
}

struct Masters {
    /// master id → (NameU, its shapes by id, top shape id).
    by_id: HashMap<String, (String, HashMap<String, Element>, Option<String>)>,
    /// master id → our built-in master it was written from (matched by UniqueID).
    ours: HashMap<String, String>,
}

fn read_masters(pkg: &Package) -> Masters {
    let mut by_id = HashMap::new();
    let mut ours = HashMap::new();
    let builtin: HashMap<String, String> = visiocraft_doc::stencils::all().into_iter().map(|m| (format!("{{{}}}", guid(&m.id, 1)), m.id)).collect();
    let path = "visio/masters/masters.xml";
    let Ok(x) = pkg.xml(path) else { return Masters { by_id, ours } };
    let rels = pkg.rels(path);
    for m in x.children_named("Master") {
        let id = m.attr("ID").unwrap_or("").to_string();
        let name = m.attr("NameU").or(m.attr("Name")).unwrap_or("").to_string();
        if let Some(b) = m.attr("UniqueID").and_then(|u| builtin.get(u)) {
            ours.insert(id.clone(), b.clone());
        }
        let Some(rid) = m.child("Rel").and_then(|r| r.attr("r:id").or(r.attr("id"))) else { continue };
        let Some((_, target)) = rels.get(rid) else { continue };
        let Ok(mc) = pkg.xml(target) else { continue };
        let mut shapes = HashMap::new();
        let mut top = None;
        if let Some(ss) = mc.child("Shapes") {
            let mut stack: Vec<&Element> = ss.children_named("Shape").collect();
            if let Some(first) = stack.first() {
                top = first.attr("ID").map(String::from);
            }
            while let Some(s) = stack.pop() {
                if let Some(sid) = s.attr("ID") {
                    shapes.insert(sid.to_string(), s.clone());
                }
                if let Some(kids) = s.child("Shapes") {
                    stack.extend(kids.children_named("Shape"));
                }
            }
        }
        by_id.insert(id, (name, shapes, top));
    }
    Masters { by_id, ours }
}

struct Ctx<'a> {
    masters: &'a Masters,
    ids: HashMap<String, ShapeId>,
    next: u64,
    count: usize,
}

/// Reads a `<Shape>` (and its children) into the page.
fn read_shape(e: &Element, parent: Option<ShapeId>, inherited_master: Option<&str>, ctx: &mut Ctx, page: &mut Page) -> Result<(), FormatError> {
    ctx.count += 1;
    if ctx.count > 2_000_000 {
        return Err(FormatError::TooLarge);
    }
    let vid = e.attr("ID").unwrap_or("").to_string();
    // Keep Visio's id when free on this page, so `Sheet.N!` formulas stay valid.
    let id = match vid.parse::<u64>().ok().filter(|n| *n > 0 && !page.shapes.contains_key(&ShapeId(*n))) {
        Some(n) => ShapeId(n),
        None => {
            while page.shapes.contains_key(&ShapeId(ctx.next)) {
                ctx.next += 1;
            }
            ShapeId(ctx.next)
        }
    };
    ctx.next = ctx.next.max(id.0 + 1);
    ctx.ids.insert(vid, id);
    let mut sh = Shape::new(id, ShapeKind::Shape);
    sh.parent = parent;
    sh.name = e.attr("NameU").or(e.attr("Name")).unwrap_or("").to_string();
    for (k, v) in &e.attrs {
        if !matches!(k.as_str(), "ID" | "Type" | "NameU" | "Name") {
            sh.preserved_attrs.push((k.clone(), v.clone()));
        }
    }
    let master_id = e.attr("Master").or(inherited_master);
    // One of our own masters: keep the link (the instance stores only its overrides).
    let own = master_id.filter(|_| parent.is_none() || e.attr("Master").is_some()).and_then(|m| ctx.masters.ours.get(m)).cloned();
    if let Some(b) = &own {
        sh.master = Some(b.clone());
        sh.preserved_attrs.retain(|(k, _)| k != "Master" && !matches!(k.as_str(), "LineStyle" | "FillStyle" | "TextStyle"));
    }
    // Otherwise materialize the master first: its cells, sections and text, then the instance's.
    let mut role = "";
    if own.is_none()
        && let Some(mid) = master_id
        && let Some((mname, mshapes, top)) = ctx.masters.by_id.get(mid)
    {
        let msid = e.attr("MasterShape").map(String::from).or(top.clone());
        if let Some(ms) = msid.and_then(|x| mshapes.get(&x)) {
            read_shape_content(ms, &mut sh);
            if ms.attr("Type") == Some("Group")
                && e.child("Shapes").is_none()
                && let Some(kids) = ms.child("Shapes")
            {
                for k in kids.children_named("Shape") {
                    read_shape(k, Some(id), Some(mid), ctx, page)?;
                }
            }
        }
        role = role_from_name(mname);
        sh.cells.insert("User.vsdxMaster".into(), Cell::value(mname.as_str()));
    }
    read_shape_content(e, &mut sh);
    restore_extras(&mut sh);
    if !role.is_empty() {
        sh.cells.insert("User.role".into(), Cell::value(role));
    }
    if let Some(m) = own.as_ref().and_then(|b| visiocraft_doc::stencils::all().into_iter().find(|x| &x.id == b)) {
        sh.kind = m.shape.kind;
        sh.container = m.shape.container;
    }
    let vc_kind = sh.cells.get("User.vcKind").map(|c| c.value.text());
    sh.kind = match e.attr("Type") {
        _ if vc_kind.is_some() => serde_json::from_value(serde_json::Value::String(vc_kind.clone().unwrap_or_default())).unwrap_or(sh.kind),
        _ if own.is_some() => sh.kind,
        Some("Group") => ShapeKind::Group,
        Some("Foreign") => ShapeKind::Image,
        _ if sh.cells.contains_key(names::BEGIN_X) && sh.cells.contains_key(names::END_X) => ShapeKind::Connector,
        _ => ShapeKind::Shape,
    };
    if sh.kind == ShapeKind::Connector {
        to_page_geometry(&mut sh);
    }
    page.add(sh);
    if let Some(kids) = e.child("Shapes") {
        for k in kids.children_named("Shape") {
            read_shape(k, Some(id), master_id, ctx, page)?;
        }
    }
    Ok(())
}

/// VisioCraft extras kept in `User.vc*` cells (board data, container, layers, link).
fn restore_extras(sh: &mut Shape) {
    let take = |sh: &mut Shape, n: &str| sh.cells.remove(n).map(|c| c.value.text());
    if let Some(b) = take(sh, "User.vcBoard") {
        sh.board = serde_json::from_str(&b).ok();
    }
    if let Some(c) = take(sh, "User.vcContainer") {
        sh.container = serde_json::from_value(serde_json::Value::String(c)).ok();
    }
    if let Some(m) = take(sh, "User.vcMember") {
        sh.member_of = m.parse::<u64>().ok().map(ShapeId);
    }
    if let Some(l) = take(sh, "User.vcLayers") {
        sh.layers = l.split(';').filter_map(|x| x.parse().ok()).collect();
    }
    if let Some(l) = take(sh, "User.vcLink") {
        sh.link = Some(l);
    }
    if let Some(img) = take(sh, "User.vcImage") {
        sh.image = Some(img);
    }
}

/// VisioCraft extras as `User.vc*` cells.
fn extras_cells(sh: &Shape) -> Vec<(String, Cell)> {
    let mut v = Vec::new();
    if !matches!(sh.kind, ShapeKind::Shape | ShapeKind::Group | ShapeKind::Connector) {
        let k = serde_json::to_value(sh.kind).ok().and_then(|x| x.as_str().map(String::from)).unwrap_or_default();
        v.push(("User.vcKind".into(), Cell::value(k)));
    }
    if let Some(b) = &sh.board {
        v.push(("User.vcBoard".into(), Cell::value(serde_json::to_string(b).unwrap_or_default())));
    }
    if let Some(c) = sh.container {
        let k = serde_json::to_value(c).ok().and_then(|x| x.as_str().map(String::from)).unwrap_or_default();
        v.push(("User.vcContainer".into(), Cell::value(k)));
    }
    if let Some(m) = sh.member_of {
        v.push(("User.vcMember".into(), Cell::value(m.0.to_string())));
    }
    if !sh.layers.is_empty() {
        v.push(("User.vcLayers".into(), Cell::value(sh.layers.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(";"))));
    }
    if let Some(l) = &sh.link {
        v.push(("User.vcLink".into(), Cell::value(l.as_str())));
    }
    if let Some(i) = &sh.image {
        v.push(("User.vcImage".into(), Cell::value(i.as_str())));
    }
    v
}

/// Visio 1-D shapes draw in their own local space; ours draw in page space (identity transform).
fn to_page_geometry(sh: &mut Shape) {
    let v = |n: &str| sh.cells.get(n).map(|c| c.value.num()).unwrap_or(0.0);
    let (px, py, lx, ly, a) = (v(names::PIN_X), v(names::PIN_Y), v(names::LOC_PIN_X), v(names::LOC_PIN_Y), v(names::ANGLE));
    let (w, h) = (v(names::WIDTH), v(names::HEIGHT));
    let t = visiocraft_doc::kurbo::Affine::translate((px, py))
        * visiocraft_doc::kurbo::Affine::rotate(a)
        * visiocraft_doc::kurbo::Affine::translate((-lx, -ly));
    let Some(geo) = sh.geometry.clone() else { return };
    let mut updates: Vec<(String, f64)> = Vec::new();
    for (si, sec) in geo.iter().enumerate() {
        for (ri, kind) in sec.rows.iter().enumerate() {
            let (s, r) = (si + 1, ri + 1);
            let get = |p: &str| sh.cells.get(&geom_cell(s, p, r)).map(|c| c.value.num()).unwrap_or(0.0);
            let rel = matches!(kind, RowKind::RelMoveTo | RowKind::RelLineTo | RowKind::RelCubBezTo);
            let scale = |x: f64, y: f64| if rel { (x * w, y * h) } else { (x, y) };
            let mut pairs = vec![("X", "Y")];
            if matches!(kind, RowKind::EllipticalArcTo | RowKind::RelCubBezTo | RowKind::Ellipse) {
                pairs.push(("A", "B"));
            }
            if matches!(kind, RowKind::RelCubBezTo | RowKind::Ellipse) {
                pairs.push(("C", "D"));
            }
            for (xn, yn) in pairs {
                let (x, y) = scale(get(xn), get(yn));
                let q = t * visiocraft_doc::kurbo::Point::new(x, y);
                updates.push((geom_cell(s, xn, r), q.x));
                updates.push((geom_cell(s, yn, r), q.y));
            }
        }
    }
    for (k, v) in updates {
        sh.cells.insert(k, Cell::value(v));
    }
    // Relative rows are now absolute page points.
    let mut geo = geo;
    for sec in geo.iter_mut() {
        for k in sec.rows.iter_mut() {
            *k = match *k {
                RowKind::RelMoveTo => RowKind::MoveTo,
                RowKind::RelLineTo => RowKind::LineTo,
                // RelCubBezTo with W=H=1 is absolute.
                other => other,
            };
        }
    }
    sh.geometry = Some(geo);
    sh.cells.insert(names::WIDTH.into(), Cell::value(1.0));
    sh.cells.insert(names::HEIGHT.into(), Cell::value(1.0));
}

fn read_page(pkg: &Package, part: &str, page: &mut Page, ctx: &mut Ctx) -> Result<(), FormatError> {
    let x = pkg.xml(part)?;
    if let Some(shapes) = x.child("Shapes") {
        for s in shapes.children_named("Shape") {
            read_shape(s, None, None, ctx, page)?;
        }
    }
    // Glue.
    if let Some(connects) = x.child("Connects") {
        for c in connects.children_named("Connect") {
            let (Some(from), Some(to)) = (c.attr("FromSheet").and_then(|f| ctx.ids.get(f)), c.attr("ToSheet").and_then(|t| ctx.ids.get(t))) else {
                continue;
            };
            let point =
                c.attr("ToCell").and_then(|tc| tc.strip_prefix("Connections.X")).and_then(|n| n.parse::<usize>().ok()).map(|n| n.saturating_sub(1));
            let glue = Some(Glue { shape: *to, point });
            if let Some(s) = page.shape_mut(*from) {
                match c.attr("FromCell") {
                    Some("BeginX") => s.begin_glue = glue,
                    Some("EndX") => s.end_glue = glue,
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

/// Reads a VSDX package.
pub fn read(bytes: &[u8]) -> Result<Document, FormatError> {
    let pkg = Package::open(bytes)?;
    let mut doc = Document::new();
    doc.pages.clear();
    let masters = read_masters(&pkg);
    let pages_path = "visio/pages/pages.xml";
    let pages = pkg.xml(pages_path)?;
    let rels = pkg.rels(pages_path);
    let mut ctx = Ctx { masters: &masters, ids: HashMap::new(), next: 1, count: 0 };
    let mut vsdx_page_ids: HashMap<String, u32> = HashMap::new();
    let mut back: Vec<(u32, String)> = Vec::new();
    for (i, p) in pages.children_named("Page").enumerate() {
        let id = i as u32 + 1;
        let name = p.attr("Name").or(p.attr("NameU")).unwrap_or("Página").to_string();
        let mut page = Page::new(id, &name);
        page.background = p.attr("Background") == Some("1");
        if let Some(bp) = p.attr("BackPage") {
            back.push((id, bp.to_string()));
        }
        vsdx_page_ids.insert(p.attr("ID").unwrap_or("").to_string(), id);
        if let Some(ps) = p.child("PageSheet") {
            for c in ps.children_named("Cell") {
                match (c.attr("N"), c.attr("V").and_then(num)) {
                    (Some("PageWidth"), Some(v)) => page.width = v.max(0.1),
                    (Some("PageHeight"), Some(v)) => page.height = v.max(0.1),
                    (Some("PageScale"), Some(v)) if v > 0.0 => page.scale.page = v,
                    (Some("DrawingScale"), Some(v)) if v > 0.0 => page.scale.drawing = v,
                    (Some("AvoidPageBreaks"), Some(v)) => page.avoid_breaks = v != 0.0,
                    _ => {}
                }
            }
            page.infinite = ps
                .children_named("Section")
                .filter(|x| x.attr("N") == Some("User"))
                .flat_map(|x| x.children_named("Row"))
                .any(|r| r.attr("N") == Some("vcInfinite") && r.children_named("Cell").any(|c| c.attr("V") == Some("1")));
            page.preserved_xml = Some(ps.to_xml());
        }
        let Some(rid) = p.child("Rel").and_then(|r| r.attr("r:id").or(r.attr("id"))) else { continue };
        let Some((_, part)) = rels.get(rid) else { continue };
        ctx.ids.clear();
        read_page(&pkg, part, &mut page, &mut ctx)?;
        doc.preserved_parts.push((format!("@page:{id}"), part.trim_start_matches("visio/pages/").to_string()));
        doc.pages.push(page);
    }
    for (id, bp) in back {
        let target = vsdx_page_ids.get(&bp).copied();
        if let Some(p) = doc.page_mut(id) {
            p.background_page = target;
        }
    }
    if doc.pages.is_empty() {
        doc.pages.push(Page::new(1, "Página-1"));
    }
    doc.next_id = ctx.next;
    // Everything we don't regenerate is kept byte for byte.
    for (path, data) in &pkg.parts {
        if !regenerated(path) {
            doc.preserved_parts.push((path.clone(), b64(data)));
        }
    }
    // Original content types, for the preserved parts.
    if let Some(ct) = pkg.parts.get("[Content_Types].xml") {
        doc.preserved_parts.push(("@content-types".into(), b64(ct)));
    }
    doc.meta.title = pkg.xml("docProps/core.xml").ok().and_then(|x| x.child("title").map(|t| t.text())).unwrap_or_default();
    doc.theme = theme_of(&doc);
    Ok(doc)
}

/// The theme of a drawing of ours. The format has no place for it, but each shape that follows
/// it carries the colours it had: without this they would change to those of the default theme.
fn theme_of(doc: &Document) -> visiocraft_doc::Theme {
    use visiocraft_doc::names;
    let seen = |cell: &str, key: &str| {
        let formula = format!("THEMEVAL(\"{key}\")");
        let mut shapes = doc.pages.iter().flat_map(|p| p.shapes.values());
        shapes.find_map(|s| s.cells.get(cell).filter(|c| c.formula.as_deref() == Some(formula.as_str())).map(|c| c.value.text()))
    };
    let (fill, line, text) = (seen(names::FILL_FOREGND, "fill"), seen(names::LINE_COLOR, "line"), seen(names::CHAR_COLOR, "text"));
    if fill.is_none() && line.is_none() && text.is_none() {
        return Default::default();
    }
    let same = |a: &Option<String>, b: &str| a.as_ref().is_none_or(|a| a.eq_ignore_ascii_case(b));
    let all = visiocraft_doc::themes().into_iter().flat_map(|t| (0..4).map(move |n| t.variant(n)));
    all.into_iter().find(|t| same(&fill, &t.fill) && same(&line, &t.line) && same(&text, &t.text)).unwrap_or_else(|| {
        let base = visiocraft_doc::Theme::default();
        visiocraft_doc::Theme {
            name: "Archivo".into(),
            fill: fill.unwrap_or(base.fill),
            line: line.unwrap_or(base.line),
            text: text.unwrap_or(base.text),
            ..Default::default()
        }
    })
}

// ---------------------------------------------------------------------------------------------
// Writing

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 1e12).round() / 1e12;
    if r == r.trunc() && r.abs() < 1e15 { format!("{}", r as i64) } else { format!("{r}") }
}

fn value_attr(v: &CellValue) -> String {
    match v {
        CellValue::Num(n) => fmt_num(*n),
        CellValue::Bool(b) => if *b { "1" } else { "0" }.into(),
        CellValue::Str(s) => s.clone(),
        CellValue::Error(_) => "0".into(),
    }
}

/// `<Cell N V [F] [U]/>`: the value is the computed one when there is a formula.
fn cell_xml(out: &mut String, n: &str, cell: &Cell, computed: Option<&CellValue>) {
    let v = computed.filter(|_| cell.formula.is_some() && !cell.unsupported).unwrap_or(&cell.value);
    out.push_str(&format!("<Cell N=\"{}\" V=\"{}\"", escape(n), escape(&value_attr(v))));
    if matches!(v, CellValue::Str(_)) && !is_color(n) {
        out.push_str(" U=\"STR\"");
    }
    if let Some(f) = &cell.formula {
        out.push_str(&format!(" F=\"{}\"", escape(f)));
    }
    out.push_str("/>");
}

type Cells = Vec<(String, Cell, Option<CellValue>)>;
type Points<'a> = BTreeMap<usize, Vec<(&'a str, Cell, Option<CellValue>)>>;

/// A shape's cells sorted into the sections they are written in.
#[derive(Default)]
struct Buckets<'a> {
    chars: Cells,
    paras: Cells,
    props: BTreeMap<String, Cells>,
    users: BTreeMap<String, (Cell, Option<CellValue>)>,
    conns: Points<'a>,
    ctrls: Points<'a>,
    stops: BTreeMap<(&'static str, usize), Cells>,
    geo: BTreeMap<(usize, usize), Cells>,
    actions: BTreeMap<usize, BTreeMap<String, Cell>>,
}

/// Sorts cells into sections; singleton cells are written right away.
fn bucket_cells<'a>(sh: &Shape, out: &mut String) -> Buckets<'a> {
    let comp = |n: &str| sh.computed.get(n);
    let mut b = Buckets::default();
    for (n, c) in sh.cells.iter() {
        let computed = comp(n).cloned();
        if let Some(rest) = n.strip_prefix("Char.") {
            b.chars.push((rest.to_string(), c.clone(), computed));
        } else if let Some(rest) = n.strip_prefix("Para.") {
            b.paras.push((rest.to_string(), c.clone(), computed));
        } else if let Some(rest) = n.strip_prefix(names::PROP_PREFIX) {
            match rest.strip_suffix(".Label") {
                Some(row) => b.props.entry(row.to_string()).or_default().push(("Label".into(), c.clone(), None)),
                None => b.props.entry(rest.to_string()).or_default().push(("Value".into(), c.clone(), computed)),
            }
        } else if let Some(rest) = n.strip_prefix(names::USER_PREFIX) {
            if rest != "role" && rest != "vsdxMaster" {
                b.users.insert(rest.to_string(), (c.clone(), computed));
            }
        } else if let Some(rest) = n.strip_prefix("Actions.") {
            if let Some((i, f)) = rest.split_once('.')
                && let Ok(i) = i.parse::<usize>()
            {
                b.actions.entry(i).or_default().insert(f.to_string(), c.clone());
            }
        } else if let Some(rest) = n.strip_prefix(names::CONNECTION_PREFIX) {
            let (p, i) = rest.split_at(1);
            if let Ok(i) = i.parse::<usize>() {
                b.conns.entry(i).or_default().push((if p == "X" { "X" } else { "Y" }, c.clone(), computed));
            }
        } else if let Some(rest) = n.strip_prefix(names::CONTROL_PREFIX) {
            let (p, i) = rest.split_at(1);
            if let Ok(i) = i.parse::<usize>() {
                b.ctrls.entry(i).or_default().push((if p == "X" { "X" } else { "Y" }, c.clone(), computed));
            }
        } else if let Some((sec, rest)) = ["FillGradient", "LineGradient"].into_iter().find_map(|p| Some((p, n.strip_prefix(p)?.strip_prefix('.')?)))
        {
            let name = rest.trim_end_matches(|c: char| c.is_ascii_digit());
            if let Some(Ok(i)) = rest.get(name.len()..).map(str::parse::<usize>) {
                b.stops.entry((sec, i)).or_default().push((name.to_string(), c.clone(), computed));
            }
        } else if let Some(rest) = n.strip_prefix("Geometry") {
            // Geometry{s}.{P}{r}
            if let Some((s, pr)) = rest.split_once('.') {
                let split = pr.find(|ch: char| ch.is_ascii_digit()).unwrap_or(pr.len());
                let (p, r) = pr.split_at(split);
                if let (Ok(s), Ok(r)) = (s.parse::<usize>(), r.parse::<usize>()) {
                    b.geo.entry((s, r)).or_default().push((p.to_string(), c.clone(), computed));
                }
            }
        } else if !n.contains('.') {
            cell_xml(out, n, c, computed.as_ref());
        }
    }
    b
}

/// Groups a shape's cells into singleton cells and sections.
fn shape_cells_xml(sh: &Shape, out: &mut String) {
    let Buckets { chars, paras, props, mut users, conns, ctrls, stops, geo, actions } = bucket_cells(sh, out);
    // Command actions (VisioCraft's own) ride in User rows; Visio sees a harmless no-op action.
    for (i, a) in &actions {
        for f in ["Cmd", "Params"] {
            if let Some(c) = a.get(f) {
                users.insert(format!("vcAct{i}{f}"), (c.clone(), None));
            }
        }
    }
    let row = |out: &mut String, cells: &[(String, Cell, Option<CellValue>)]| {
        for (p, c, v) in cells {
            cell_xml(out, p, c, v.as_ref());
        }
    };
    let preserved = sh.preserved_xml.as_deref().unwrap_or("");
    if !chars.is_empty() && !preserved.contains("N=\"Character\"") {
        out.push_str("<Section N=\"Character\"><Row IX=\"0\">");
        row(out, &chars);
        out.push_str("</Row></Section>");
    }
    if !paras.is_empty() && !preserved.contains("N=\"Paragraph\"") {
        out.push_str("<Section N=\"Paragraph\"><Row IX=\"0\">");
        row(out, &paras);
        out.push_str("</Row></Section>");
    }
    for sec in ["FillGradient", "LineGradient"] {
        let rows: Vec<_> = stops.iter().filter(|(k, _)| k.0 == sec).collect();
        if rows.is_empty() || preserved.contains(&format!("N=\"{sec}\"")) {
            continue;
        }
        out.push_str(&format!("<Section N=\"{sec}\">"));
        for (k, cells) in rows {
            out.push_str(&format!("<Row IX=\"{}\">", k.1.saturating_sub(1)));
            row(out, cells);
            out.push_str("</Row>");
        }
        out.push_str("</Section>");
    }
    if !props.is_empty() {
        out.push_str("<Section N=\"Property\">");
        for (rn, cells) in &props {
            out.push_str(&format!("<Row N=\"{}\">", escape(rn)));
            row(out, cells);
            out.push_str("</Row>");
        }
        out.push_str("</Section>");
    }
    if !users.is_empty() {
        out.push_str("<Section N=\"User\">");
        for (rn, (c, v)) in &users {
            out.push_str(&format!("<Row N=\"{}\">", escape(rn)));
            cell_xml(out, "Value", c, v.as_ref());
            out.push_str("</Row>");
        }
        out.push_str("</Section>");
    }
    if !actions.is_empty() && !preserved.contains("N=\"Actions\"") {
        out.push_str("<Section N=\"Actions\">");
        for (i, a) in &actions {
            out.push_str(&format!("<Row IX=\"{}\">", i.saturating_sub(1)));
            for f in ["Menu", "Checked", "Disabled"] {
                if let Some(c) = a.get(f) {
                    cell_xml(out, f, c, None);
                }
            }
            let text = |k: &str| a.get(k).map(|c| c.value.text()).unwrap_or_default();
            if let Some(cell) = a.get("SetCell").map(|c| c.value.text()).filter(|c| !c.is_empty()) {
                out.push_str(&format!("<Cell N=\"Action\" V=\"0\" F=\"{}\"/>", escape(&setf(&cell, &text("Formula")))));
            } else if let Some(c) = a.get("Action") {
                cell_xml(out, "Action", c, None);
            } else {
                out.push_str("<Cell N=\"Action\" V=\"0\"/>");
            }
            out.push_str("</Row>");
        }
        out.push_str("</Section>");
    }
    for (sec, rows, t) in [("Connection", &conns, "Connection"), ("Control", &ctrls, "")] {
        if rows.is_empty() {
            continue;
        }
        out.push_str(&format!("<Section N=\"{sec}\">"));
        for (i, cells) in rows.iter() {
            if t.is_empty() {
                out.push_str(&format!("<Row IX=\"{}\">", i.saturating_sub(1)));
            } else {
                out.push_str(&format!("<Row T=\"{t}\" IX=\"{}\">", i.saturating_sub(1)));
            }
            for (p, c, v) in cells {
                cell_xml(out, p, c, v.as_ref());
            }
            out.push_str("</Row>");
        }
        out.push_str("</Section>");
    }
    if let Some(sections) = &sh.geometry {
        for (si, sec) in sections.iter().enumerate() {
            let s = si + 1;
            out.push_str(&format!("<Section N=\"Geometry\" IX=\"{si}\">"));
            if sec.no_fill {
                out.push_str("<Cell N=\"NoFill\" V=\"1\"/>");
            }
            if sec.no_line {
                out.push_str("<Cell N=\"NoLine\" V=\"1\"/>");
            }
            for (ri, kind) in sec.rows.iter().enumerate() {
                let r = ri + 1;
                out.push_str(&format!("<Row T=\"{}\" IX=\"{r}\">", kind.name()));
                if let Some(cells) = geo.get(&(s, r)) {
                    row(out, cells);
                }
                out.push_str("</Row>");
            }
            out.push_str("</Section>");
        }
    }
}

/// A 1-D shape in Visio's terms: Width = length, Angle along begin → end, local geometry.
fn one_d_for_vsdx(doc: &Document, sh: &Shape) -> Shape {
    let mut s = sh.clone();
    let n = |c: &str| doc.num(sh, c);
    let (bx, by, ex, ey) = (n(names::BEGIN_X), n(names::BEGIN_Y), n(names::END_X), n(names::END_Y));
    let len = (ex - bx).hypot(ey - by);
    let angle = (ey - by).atan2(ex - bx);
    let (px, py) = ((bx + ex) / 2.0, (by + ey) / 2.0);
    let inv = (visiocraft_doc::kurbo::Affine::translate((px, py))
        * visiocraft_doc::kurbo::Affine::rotate(angle)
        * visiocraft_doc::kurbo::Affine::translate((-len / 2.0, 0.0)))
    .inverse();
    for (k, v) in [
        (names::WIDTH, len),
        (names::HEIGHT, 0.0),
        (names::PIN_X, px),
        (names::PIN_Y, py),
        (names::LOC_PIN_X, len / 2.0),
        (names::LOC_PIN_Y, 0.0),
        (names::ANGLE, angle),
    ] {
        s.cells.insert(k.to_string(), Cell::value(v));
    }
    s.cells.insert("ObjType".into(), Cell::value(2.0));
    for (si, sec) in sh.geometry.clone().unwrap_or_default().iter().enumerate() {
        for (ri, kind) in sec.rows.iter().enumerate() {
            let (si, ri) = (si + 1, ri + 1);
            let g = |p: &str| doc.num(sh, &geom_cell(si, p, ri));
            let pairs: &[(&str, &str)] = match kind {
                RowKind::RelCubBezTo => &[("X", "Y"), ("A", "B"), ("C", "D")],
                RowKind::EllipticalArcTo => &[("X", "Y"), ("A", "B")],
                _ => &[("X", "Y")],
            };
            for (xn, yn) in pairs {
                let q = inv * visiocraft_doc::kurbo::Point::new(g(xn), g(yn));
                s.cells.insert(geom_cell(si, xn, ri), Cell::value(q.x));
                s.cells.insert(geom_cell(si, yn, ri), Cell::value(q.y));
            }
        }
    }
    if let Some(geo) = s.geometry.as_mut() {
        for sec in geo.iter_mut() {
            for k in sec.rows.iter_mut() {
                if *k == RowKind::RelCubBezTo {
                    // Visio's RelCubBezTo is relative to Width/Height: write it as absolute
                    // (Width is the length, Height 0 — so emit a LineTo-free cubic as ArcTo-less
                    // approximation: keep RelCubBezTo only when Height > 0).
                    *k = RowKind::LineTo;
                }
            }
        }
    }
    s.computed.clear();
    s
}

fn shape_xml(doc: &Document, page: &Page, sh: &Shape, masters: &HashMap<String, usize>, out: &mut String, depth: usize) {
    if depth > 64 {
        return;
    }
    let one_d = sh.kind.is_one_d();
    let owned;
    let s = if one_d {
        owned = one_d_for_vsdx(doc, sh);
        &owned
    } else {
        sh
    };
    let t = match sh.kind {
        ShapeKind::Group => "Group",
        ShapeKind::Image => "Foreign",
        _ => "Shape",
    };
    out.push_str(&format!("<Shape ID=\"{}\" Type=\"{t}\"", sh.id.0));
    if !sh.name.is_empty() {
        out.push_str(&format!(" NameU=\"{0}\" Name=\"{0}\"", escape(&sh.name)));
    }
    let mut has_master = false;
    if let Some(m) = sh.master.as_ref().and_then(|m| masters.get(m)) {
        out.push_str(&format!(" Master=\"{m}\""));
        has_master = true;
    }
    for (k, v) in &sh.preserved_attrs {
        if has_master && k == "Master" || k == "MasterShape" && has_master {
            continue;
        }
        out.push_str(&format!(" {}=\"{}\"", escape(k), escape(v)));
    }
    if !sh.preserved_attrs.iter().any(|(k, _)| k == "LineStyle") {
        out.push_str(" LineStyle=\"0\" FillStyle=\"0\" TextStyle=\"0\"");
    }
    out.push('>');
    // Formula results for the shape's own formulas come from `computed`.
    let mut s2 = s.clone();
    if !one_d {
        s2.computed = sh.computed.clone();
    }
    for (k, c) in extras_cells(sh) {
        s2.cells.insert(k, c);
    }
    shape_cells_xml(&s2, out);
    if let Some(p) = &sh.preserved_xml {
        out.push_str(p);
    }
    if let Some(t) = &sh.text {
        out.push_str(&format!("<Text>{}</Text>", escape_text(t)));
    }
    if !sh.children.is_empty() {
        out.push_str("<Shapes>");
        for c in &sh.children {
            if let Some(cs) = page.shape(*c) {
                shape_xml(doc, page, cs, masters, out, depth + 1);
            }
        }
        out.push_str("</Shapes>");
    }
    out.push_str("</Shape>");
}

fn page_xml(doc: &Document, page: &Page, masters: &HashMap<String, usize>) -> String {
    let mut out =
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<PageContents xmlns=\"{NS}\" xmlns:r=\"{NS_R}\" xml:space=\"preserve\"><Shapes>");
    for id in page.z.iter() {
        if let Some(s) = page.shape(*id) {
            shape_xml(doc, page, s, masters, &mut out, 0);
        }
    }
    out.push_str("</Shapes>");
    let mut connects = String::new();
    for (id, s) in page.shapes.iter() {
        for (cell, g) in [("BeginX", s.begin_glue), ("EndX", s.end_glue)] {
            if let Some(g) = g {
                let to_cell = match g.point {
                    Some(i) => format!("Connections.X{}", i + 1),
                    None => "PinX".into(),
                };
                let (from_part, to_part) = (if cell == "BeginX" { 9 } else { 12 }, if g.point.is_some() { 100 + g.point.unwrap_or(0) } else { 3 });
                connects.push_str(&format!("<Connect FromSheet=\"{}\" FromCell=\"{cell}\" FromPart=\"{from_part}\" ToSheet=\"{}\" ToCell=\"{to_cell}\" ToPart=\"{to_part}\"/>", id.0, g.shape.0));
            }
        }
    }
    if !connects.is_empty() {
        out.push_str("<Connects>");
        out.push_str(&connects);
        out.push_str("</Connects>");
    }
    out.push_str("</PageContents>");
    out
}

/// A master's shape with its formula results (evaluated on a scratch instance).
fn master_xml(m: &Master, vid: usize) -> String {
    let mut d = Document::new();
    let mut inst = Shape::new(ShapeId(1), m.shape.kind);
    inst.master = Some(m.id.clone());
    d.pages[0].add(inst);
    let mut r = visiocraft_cells::Recalc::new();
    r.full(&mut d, 1);
    let computed = d.pages[0].shape(ShapeId(1)).map(|s| s.computed.clone()).unwrap_or_default();
    let mut shape = m.shape.clone();
    shape.id = ShapeId(5);
    shape.computed = computed;
    let mut out =
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<MasterContents xmlns=\"{NS}\" xmlns:r=\"{NS_R}\" xml:space=\"preserve\"><Shapes>");
    let t = if m.shape.kind == ShapeKind::Group { "Group" } else { "Shape" };
    out.push_str(&format!("<Shape ID=\"5\" Type=\"{t}\" LineStyle=\"0\" FillStyle=\"0\" TextStyle=\"0\">"));
    // Masters carry every cell they define plus the defaults instances inherit.
    for (n, v) in visiocraft_doc::DEFAULTS {
        if !shape.cells.contains_key(*n) && !n.contains('.') {
            shape.cells.insert(n.to_string(), visiocraft_doc::parse_literal(v));
        }
    }
    let mut s2 = shape.clone();
    for (n, c) in shape.cells.iter() {
        if c.formula.is_some() && !s2.computed.contains_key(n) {
            let v = visiocraft_cells::evaluate(
                &d,
                &d.pages[0],
                d.pages[0].shape(ShapeId(1)).unwrap_or(&shape),
                &format!("={}", c.formula.clone().unwrap_or_default()),
            )
            .unwrap_or_default();
            s2.computed.insert(n.clone(), v);
        }
    }
    shape_cells_xml(&s2, &mut out);
    if let Some(t) = &m.shape.text {
        out.push_str(&format!("<Text>{}</Text>", escape_text(t)));
    }
    out.push_str("</Shape></Shapes></MasterContents>");
    let _ = vid;
    out
}

fn rels_xml(rels: &[(String, &str, String)]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\" standalone=\"yes\"?>\r\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (id, t, target) in rels {
        out.push_str(&format!("<Relationship Id=\"{id}\" Type=\"{t}\" Target=\"{}\"/>", escape(target)));
    }
    out.push_str("</Relationships>");
    out
}

const DOCUMENT_XML: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<VisioDocument xmlns=\"http://schemas.microsoft.com/office/visio/2012/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xml:space=\"preserve\"><DocumentSettings TopPage=\"0\" DefaultTextStyle=\"0\" DefaultLineStyle=\"0\" DefaultFillStyle=\"0\" DefaultGuideStyle=\"0\"><GlueSettings>9</GlueSettings><SnapSettings>65847</SnapSettings><SnapExtensions>34</SnapExtensions><DynamicGridEnabled>0</DynamicGridEnabled><ProtectStyles>0</ProtectStyles><ProtectShapes>0</ProtectShapes><ProtectMasters>0</ProtectMasters><ProtectBkgnds>0</ProtectBkgnds></DocumentSettings><Colors><ColorEntry IX=\"0\" RGB=\"#000000\"/><ColorEntry IX=\"1\" RGB=\"#FFFFFF\"/></Colors><FaceNames><FaceName NameU=\"Ubuntu\" CharSets=\"0\"/></FaceNames><StyleSheets><StyleSheet ID=\"0\" NameU=\"No Style\" Name=\"Sin estilo\"><Cell N=\"EnableLineProps\" V=\"1\"/><Cell N=\"EnableFillProps\" V=\"1\"/><Cell N=\"EnableTextProps\" V=\"1\"/><Cell N=\"LineWeight\" V=\"0.01\"/><Cell N=\"LineColor\" V=\"#2F5D8A\"/><Cell N=\"LinePattern\" V=\"1\"/><Cell N=\"FillForegnd\" V=\"#FFFFFF\"/><Cell N=\"FillPattern\" V=\"1\"/><Cell N=\"VerticalAlign\" V=\"1\"/><Section N=\"Character\"><Row IX=\"0\"><Cell N=\"Font\" V=\"Ubuntu\"/><Cell N=\"Color\" V=\"#1B1F24\"/><Cell N=\"Size\" V=\"0.1527777777777778\" U=\"PT\"/></Row></Section><Section N=\"Paragraph\"><Row IX=\"0\"><Cell N=\"HorzAlign\" V=\"1\"/></Row></Section></StyleSheet></StyleSheets><DocumentSheet NameU=\"TheDoc\" Name=\"TheDoc\" LineStyle=\"0\" FillStyle=\"0\" TextStyle=\"0\"/></VisioDocument>";

/// Writes a VSDX package.
pub fn write(doc: &Document) -> Result<Vec<u8>, FormatError> {
    let preserved: BTreeMap<String, String> = doc.preserved_parts.iter().cloned().collect();
    let mut parts: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut overrides: Vec<(String, String)> = Vec::new();
    // Preserved parts, unchanged.
    for (path, data) in &preserved {
        if !path.starts_with('@') {
            parts.insert(path.clone(), unb64(data));
        }
    }
    if !parts.contains_key("visio/document.xml") {
        parts.insert("visio/document.xml".into(), DOCUMENT_XML.as_bytes().to_vec());
        parts.insert(
            "visio/_rels/document.xml.rels".into(),
            rels_xml(&[("rId1".into(), REL_PAGES, "pages/pages.xml".into()), ("rId2".into(), REL_MASTERS, "masters/masters.xml".into())])
                .into_bytes(),
        );
        parts.insert("_rels/.rels".into(), rels_xml(&[("rId1".into(), REL_DOC, "visio/document.xml".into())]).into_bytes());
        overrides.push(("/visio/document.xml".into(), "application/vnd.ms-visio.drawing.main+xml".into()));
    }
    // Masters used by the drawing (ours, by id).
    let used: std::collections::BTreeSet<String> = doc.pages.iter().flat_map(|p| p.shapes.values().filter_map(|s| s.master.clone())).collect();
    let mut master_ids: HashMap<String, usize> = HashMap::new();
    let mut masters_xml = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Masters xmlns=\"{NS}\" xmlns:r=\"{NS_R}\" xml:space=\"preserve\">");
    let mut master_rels = Vec::new();
    for (i, mid) in used.iter().enumerate() {
        let Some(m) = doc.masters.get(mid) else { continue };
        let vid = i + 2;
        master_ids.insert(mid.clone(), vid);
        let file = format!("master{}.xml", i + 1);
        masters_xml.push_str(&format!(
            "<Master ID=\"{vid}\" NameU=\"{}\" Name=\"{}\" Prompt=\"\" IconSize=\"1\" AlignName=\"2\" MatchByName=\"0\" IconUpdate=\"1\" UniqueID=\"{{{}}}\" BaseID=\"{{{}}}\" PatternFlags=\"0\" Hidden=\"0\" MasterType=\"2\"><PageSheet LineStyle=\"0\" FillStyle=\"0\" TextStyle=\"0\"/><Rel r:id=\"rId{}\"/></Master>",
            escape(&m.name),
            escape(if m.name_es.is_empty() { &m.name } else { &m.name_es }),
            guid(&m.id, 1),
            guid(&m.id, 2),
            i + 1
        ));
        master_rels.push((format!("rId{}", i + 1), REL_MASTER, file.clone()));
        parts.insert(format!("visio/masters/{file}"), master_xml(m, vid).into_bytes());
        overrides.push((format!("/visio/masters/{file}"), "application/vnd.ms-visio.master+xml".into()));
    }
    masters_xml.push_str("</Masters>");
    parts.insert("visio/masters/masters.xml".into(), masters_xml.into_bytes());
    parts.insert("visio/masters/_rels/masters.xml.rels".into(), rels_xml(&master_rels).into_bytes());
    overrides.push(("/visio/masters/masters.xml".into(), "application/vnd.ms-visio.masters+xml".into()));
    // Pages.
    let mut pages_xml = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Pages xmlns=\"{NS}\" xmlns:r=\"{NS_R}\" xml:space=\"preserve\">");
    let mut page_rels = Vec::new();
    for (i, p) in doc.pages.iter().enumerate() {
        let file = preserved.get(&format!("@page:{}", p.id)).cloned().unwrap_or_else(|| format!("page{}.xml", i + 1));
        let mut attrs = format!("ID=\"{}\" NameU=\"{1}\" Name=\"{1}\"", p.id, escape(&p.name));
        if p.background {
            attrs.push_str(" Background=\"1\"");
        }
        if let Some(b) = p.background_page {
            attrs.push_str(&format!(" BackPage=\"{b}\""));
        }
        pages_xml.push_str(&format!("<Page {attrs}>"));
        // The page sheet: ours for size and scale, the rest preserved.
        let mut sheet = String::from("<PageSheet LineStyle=\"0\" FillStyle=\"0\" TextStyle=\"0\">");
        sheet.push_str(&format!(
            "<Cell N=\"PageWidth\" V=\"{}\"/><Cell N=\"PageHeight\" V=\"{}\"/><Cell N=\"PageScale\" V=\"{}\" U=\"IN\"/><Cell N=\"DrawingScale\" V=\"{}\" U=\"IN\"/>",
            fmt_num(p.width),
            fmt_num(p.height),
            fmt_num(p.scale.page),
            fmt_num(p.scale.drawing)
        ));
        if p.avoid_breaks {
            sheet.push_str("<Cell N=\"AvoidPageBreaks\" V=\"1\"/>");
        }
        if p.infinite {
            sheet.push_str("<Section N=\"User\"><Row N=\"vcInfinite\"><Cell N=\"Value\" V=\"1\"/></Row></Section>");
        }
        if let Some(ps) = p.preserved_xml.as_deref().and_then(|x| parse(x).ok()) {
            for c in ps.children.iter() {
                if let Node::Element(e) = c {
                    if e.local() == "Cell"
                        && matches!(e.attr("N"), Some("PageWidth" | "PageHeight" | "PageScale" | "DrawingScale" | "AvoidPageBreaks"))
                    {
                        continue;
                    }
                    if e.local() == "Section" && e.attr("N") == Some("User") && e.children_named("Row").any(|r| r.attr("N") == Some("vcInfinite")) {
                        continue;
                    }
                    sheet.push_str(&e.to_xml());
                }
            }
        }
        sheet.push_str("</PageSheet>");
        pages_xml.push_str(&sheet);
        pages_xml.push_str(&format!("<Rel r:id=\"rId{}\"/></Page>", i + 1));
        page_rels.push((format!("rId{}", i + 1), REL_PAGE, file.clone()));
        parts.insert(format!("visio/pages/{file}"), page_xml(doc, p, &master_ids).into_bytes());
        overrides.push((format!("/visio/pages/{file}"), "application/vnd.ms-visio.page+xml".into()));
    }
    pages_xml.push_str("</Pages>");
    parts.insert("visio/pages/pages.xml".into(), pages_xml.into_bytes());
    parts.insert("visio/pages/_rels/pages.xml.rels".into(), rels_xml(&page_rels).into_bytes());
    overrides.push(("/visio/pages/pages.xml".into(), "application/vnd.ms-visio.pages+xml".into()));
    // Content types: the original ones for preserved parts, ours for the rest.
    let mut defaults: BTreeMap<String, String> = BTreeMap::new();
    defaults.insert("rels".into(), "application/vnd.openxmlformats-package.relationships+xml".into());
    defaults.insert("xml".into(), "application/xml".into());
    if let Some(ct) = preserved.get("@content-types").map(|d| unb64(d)).and_then(|b| parse(&String::from_utf8_lossy(&b)).ok()) {
        for d in ct.children_named("Default") {
            if let (Some(e), Some(t)) = (d.attr("Extension"), d.attr("ContentType")) {
                defaults.insert(e.to_ascii_lowercase(), t.to_string());
            }
        }
        for o in ct.children_named("Override") {
            if let (Some(p), Some(t)) = (o.attr("PartName"), o.attr("ContentType")) {
                let path = p.trim_start_matches('/');
                if parts.contains_key(path) && !regenerated(path) && !overrides.iter().any(|(x, _)| x == p) {
                    overrides.push((p.to_string(), t.to_string()));
                }
            }
        }
    }
    let mut ct =
        String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">");
    for (e, t) in &defaults {
        ct.push_str(&format!("<Default Extension=\"{}\" ContentType=\"{}\"/>", escape(e), escape(t)));
    }
    for (p, t) in &overrides {
        ct.push_str(&format!("<Override PartName=\"{}\" ContentType=\"{}\"/>", escape(p), escape(t)));
    }
    ct.push_str("</Types>");
    parts.insert("[Content_Types].xml".into(), ct.into_bytes());
    // Zip: content types first.
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let order: Vec<&String> = std::iter::once("[Content_Types].xml")
            .filter_map(|k| parts.get_key_value(k).map(|(k, _)| k))
            .chain(parts.keys().filter(|k| *k != "[Content_Types].xml"))
            .collect();
        for k in order {
            z.start_file(k.as_str(), opts).map_err(|e| bad(e.to_string()))?;
            z.write_all(parts.get(k).map(Vec::as_slice).unwrap_or(&[])).map_err(|e| bad(e.to_string()))?;
        }
        z.finish().map_err(|e| bad(e.to_string()))?;
    }
    Ok(buf.into_inner())
}

/// A stable GUID-shaped id from a string.
fn guid(s: &str, salt: u64) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ salt;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    let h2 = h.rotate_left(29).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    format!("{:08X}-{:04X}-{:04X}-{:04X}-{:012X}", h >> 32, (h >> 16) & 0xFFFF, h & 0xFFFF, h2 >> 48, h2 & 0xFFFF_FFFF_FFFF)
}
