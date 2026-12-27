//! Text: bullets, indents, case, rotation, the text block, fields, symbols, screen tips; the
//! synonyms and the shape report of the Review tab.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::kurbo::Rect;
use visiocraft_doc::{Cell, ShapeId, fields, names};

use super::ok;
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BulletParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Omitted: the opposite of what the first shape has.
    #[serde(default)]
    pub on: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IndentParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Steps of a tenth of an inch: 1 more, -1 less.
    pub by: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CaseParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `sentence`, `lower`, `upper`, `title` or `toggle`.
    pub mode: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TurnParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Degrees to add (default 90).
    #[serde(default)]
    pub degrees: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BlockParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// Centre of the text block from the shape's lower left corner, and its size (inches).
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    /// Rotation in degrees.
    #[serde(default)]
    pub angle: Option<f64>,
    /// Back to the shape's own area.
    #[serde(default)]
    pub reset: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// `page`, `pages`, `pageName`, `title`, `author`, `width`, `height` or `data:Name`.
    pub field: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SymbolParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// The character (or a short text) to add.
    pub symbol: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TipParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// Empty removes it.
    pub text: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SynonymParams {
    pub word: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportParams {
    /// Every page (default: only this one).
    #[serde(default)]
    pub all_pages: bool,
    /// Also put the table on the page.
    #[serde(default)]
    pub insert: bool,
}

fn one(s: &Session, id: Option<u64>) -> Result<ShapeId, CmdError> {
    let id = id.map(ShapeId).or_else(|| s.selection.first().copied()).ok_or_else(|| CmdError::Params("select a shape".into()))?;
    if s.shape(id).is_none() {
        return fail(format!("no shape {id}"));
    }
    Ok(id)
}

fn change_case(t: &str, mode: &str) -> Option<String> {
    let title = |t: &str, every: bool| {
        let mut out = String::with_capacity(t.len());
        let mut up = true;
        for c in t.to_lowercase().chars() {
            if up && c.is_alphabetic() {
                out.extend(c.to_uppercase());
                up = false;
            } else {
                out.push(c);
            }
            if matches!(c, '.' | '!' | '?' | '\n') || every && !(c.is_alphanumeric() || c == '\'') {
                up = true;
            }
        }
        out
    };
    Some(match mode {
        "lower" => t.to_lowercase(),
        "upper" => t.to_uppercase(),
        "sentence" => title(t, false),
        "title" => title(t, true),
        "toggle" => {
            t.chars().flat_map(|c| if c.is_uppercase() { c.to_lowercase().collect::<Vec<_>>() } else { c.to_uppercase().collect() }).collect()
        }
        _ => return None,
    })
}

/// The case of the words, not of the fields among them.
fn change_words(t: &str, mode: &str) -> Option<String> {
    let mut out = String::new();
    for (i, part) in t.split("&[").enumerate() {
        match part.split_once(']').filter(|_| i > 0) {
            Some((mark, rest)) => {
                out.push_str("&[");
                out.push_str(mark);
                out.push(']');
                out.push_str(&change_case(rest, mode)?);
            }
            None => {
                if i > 0 {
                    out.push_str("&[");
                }
                out.push_str(&change_case(part, mode)?);
            }
        }
    }
    Some(out)
}

/// Adds text to the end of a shape's, or in a new text box when no shape is chosen.
fn add_text(s: &mut Session, id: Option<u64>, add: &str) -> Result<Value, CmdError> {
    let to = id.map(ShapeId).or_else(|| s.selection.first().copied()).filter(|i| s.shape(*i).is_some());
    let Some(to) = to else {
        if id.is_some() {
            return fail("no such shape");
        }
        return s.run("insert.text", &json!({"text": add}));
    };
    let old = s.shape(to).map(|x| s.doc.text(x).to_string()).unwrap_or_default();
    if old.len() > 100_000 {
        return fail("the text is too long");
    }
    s.apply(Op::SetText { page: s.page, id: to, text: Some(format!("{old}{add}")) })?;
    Ok(json!({"id": to.0}))
}

/// Words that can stand for each other in diagrams of processes, systems and organizations
/// (written for this project).
const SYNONYMS: &[&str] = &[
    "iniciar comenzar empezar arrancar abrir",
    "inicio comienzo principio arranque apertura",
    "terminar finalizar concluir acabar cerrar",
    "fin final término conclusión cierre",
    "revisar comprobar verificar examinar inspeccionar",
    "revisión comprobación verificación control inspección",
    "aprobar aceptar autorizar validar",
    "aprobación aceptación autorización visto\u{a0}bueno",
    "rechazar denegar descartar desestimar",
    "enviar mandar remitir despachar",
    "envío remisión despacho entrega",
    "recibir obtener recoger aceptar",
    "pedido orden solicitud encargo",
    "solicitar pedir requerir demandar",
    "cliente comprador usuario consumidor",
    "proveedor suministrador abastecedor",
    "equipo grupo área departamento",
    "jefe responsable encargado director",
    "tarea actividad trabajo labor",
    "proceso procedimiento flujo operación",
    "error fallo falla incidencia defecto",
    "corregir arreglar reparar enmendar",
    "crear generar elaborar producir",
    "eliminar borrar quitar suprimir",
    "guardar almacenar conservar archivar",
    "almacén bodega depósito",
    "servidor equipo host nodo",
    "red malla infraestructura",
    "datos información registros",
    "informe reporte resumen",
    "documento archivo escrito",
    "factura recibo comprobante",
    "pago abono desembolso",
    "costo coste gasto importe",
    "rápido veloz ágil",
    "importante relevante esencial clave",
    "cambiar modificar editar ajustar",
    "analizar estudiar evaluar examinar",
    "calcular computar estimar",
    "notificar avisar informar comunicar",
    "asignar designar repartir",
    "etapa fase paso",
    "objetivo meta propósito",
    "riesgo peligro amenaza",
    "start begin open launch",
    "end finish close complete",
    "check review verify inspect",
    "approve accept authorize",
    "reject decline deny",
    "send dispatch submit deliver",
    "receive get collect",
    "order request purchase",
    "customer client buyer user",
    "supplier vendor provider",
    "team group department unit",
    "task activity job step",
    "process procedure workflow operation",
    "error fault failure defect",
    "fix repair correct mend",
    "create generate produce build",
    "delete remove erase",
    "save store keep archive",
    "data information records",
    "report summary statement",
    "cost expense price amount",
    "fast quick rapid",
    "important key essential",
    "change modify edit adjust",
    "analyze study evaluate assess",
    "notify inform alert tell",
    "stage phase step",
    "goal objective target aim",
    "risk hazard threat",
];

fn plural_of(w: &str, english: bool) -> String {
    let end = |cut: &str, add: &str| w.strip_suffix(cut).map(|x| format!("{x}{add}"));
    if english {
        return end("y", "ies").unwrap_or_else(|| format!("{w}s"));
    }
    if w.ends_with(['a', 'e', 'i', 'o', 'u', 'á', 'é']) {
        return format!("{w}s");
    }
    end("ión", "iones").or_else(|| end("z", "ces")).unwrap_or_else(|| format!("{w}es"))
}

/// The words that can replace `word`, in its own case.
pub fn synonyms(word: &str) -> Vec<String> {
    let w = word.trim().to_lowercase();
    // The plural is looked up by its singular and answered in plural.
    let singular = w.strip_suffix('s').filter(|x| x.chars().count() > 3).map(str::to_string);
    let mut out: Vec<String> = Vec::new();
    let mut english = false;
    for group in SYNONYMS {
        english |= group.starts_with("start ");
        let words: Vec<&str> = group.split(' ').collect();
        let plural = !words.contains(&w.as_str()) && singular.as_deref().is_some_and(|x| words.contains(&x));
        if !plural && !words.contains(&w.as_str()) {
            continue;
        }
        for x in words.iter().filter(|x| **x != w && Some(**x) != singular.as_deref()) {
            let mut x = x.replace('\u{a0}', " ");
            if plural && !x.contains(' ') {
                x = plural_of(&x, english);
            }
            if word.chars().next().is_some_and(char::is_uppercase) {
                let mut c = x.chars();
                x = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
            }
            if !out.contains(&x) {
                out.push(x);
            }
        }
    }
    out
}

fn report(s: &mut Session, p: &ReportParams) -> Result<Value, CmdError> {
    use std::collections::BTreeMap;
    let mut rows: BTreeMap<String, (usize, f64, f64)> = BTreeMap::new();
    for pg in s.doc.pages.iter().filter(|x| p.all_pages || x.id == s.page) {
        for sh in pg.shapes.values() {
            let name = match s.doc.master_of(sh) {
                Some(m) if s.view.language == "en" => m.name.clone(),
                Some(m) => m.name_es.clone(),
                None => sh.name.split('.').next().filter(|n| !n.is_empty()).unwrap_or("Forma").to_string(),
            };
            let e = rows.entry(name).or_default();
            e.0 += 1;
            if sh.kind.is_one_d() {
                // A line has a length.
                let along = |a, b| s.doc.num(sh, b) - s.doc.num(sh, a);
                e.1 += along(names::BEGIN_X, names::END_X).hypot(along(names::BEGIN_Y, names::END_Y)) * 25.4;
            } else {
                e.1 += s.doc.num(sh, names::WIDTH).abs() * 25.4;
                e.2 += s.doc.num(sh, names::HEIGHT).abs() * 25.4;
            }
        }
    }
    if rows.is_empty() {
        return fail("the page is empty");
    }
    let mut list: Vec<(String, usize, f64, f64)> = rows.into_iter().map(|(n, (c, w, h))| (n, c, w / c as f64, h / c as f64)).collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let total: usize = list.iter().map(|r| r.1).sum();
    let mut csv = String::from("forma,cantidad,ancho_medio_mm,alto_medio_mm\n");
    for (n, c, w, h) in &list {
        csv.push_str(&format!("\"{}\",{c},{w:.1},{h:.1}\n", n.replace('"', "\"\"")));
    }
    let mut table = None;
    if p.insert {
        let (pw, ph) = s.page().map(|p| (p.width, p.height)).unwrap_or((11.0, 8.5));
        let shown: Vec<(String, String)> = std::iter::once(("Forma".to_string(), "Cantidad".to_string()))
            .chain(list.iter().take(30).map(|r| (r.0.clone(), r.1.to_string())))
            .chain(std::iter::once(("Total".to_string(), total.to_string())))
            .collect();
        let mut ids = Vec::new();
        let last = shown.len() - 1;
        for (i, (a, b)) in shown.iter().enumerate() {
            let y = ph - 0.6 - i as f64 * 0.26;
            for (text, x0, x1) in [(a, pw - 3.3, pw - 1.3), (b, pw - 1.3, pw - 0.5)] {
                let id = super::draw::place(s, "basic.rectangle", Rect::new(x0, y - 0.13, x1, y + 0.13), text)?;
                s.set_cell(id, names::CHAR_SIZE, Cell::value(9.0 / 72.0))?;
                s.set_cell(id, names::CHAR_STYLE, Cell::value(if i == 0 || i == last { 1.0 } else { 0.0 }))?;
                ids.push(id);
            }
        }
        table = Some(super::draw::grouped(s, &ids)?.0);
    }
    let rows: Vec<Value> = list
        .iter()
        .map(|(n, c, w, h)| json!({"shape": n, "count": c, "width": (w * 10.0).round() / 10.0, "height": (h * 10.0).round() / 10.0}))
        .collect();
    Ok(json!({"rows": rows, "total": total, "csv": csv, "table": table}))
}

pub fn register(r: &mut Registry) {
    r.add(m("text.bullets", "Bullets", "Viñetas", "Home", "Paragraph"), |s, p: BulletParams| {
        let ids = s.targets(&p.ids);
        let on = p.on.unwrap_or_else(|| ids.first().is_some_and(|i| s.num(*i, "Para.Bullet") <= 0.0));
        for id in ids {
            s.set_cell(id, "Para.Bullet", Cell::value(if on { 1.0 } else { 0.0 }))?;
            if on && s.num(id, names::PARA_HORZ_ALIGN).round() == 1.0 {
                // Centred bullets do not line up.
                s.set_cell(id, names::PARA_HORZ_ALIGN, Cell::value(0.0))?;
            }
        }
        Ok(json!({"on": on}))
    });
    r.add(m("text.indent", "Indent", "Sangría", "Home", "Paragraph"), |s, p: IndentParams| {
        let by = if p.by.is_finite() { p.by.clamp(-100.0, 100.0) * 0.1 } else { 0.0 };
        for id in s.targets(&p.ids) {
            let v = (s.num(id, "Para.IndLeft") + by).clamp(0.0, 10.0);
            s.set_cell(id, "Para.IndLeft", Cell::value(v))?;
        }
        ok()
    });
    r.add(m("text.case", "Change Case", "Cambiar mayúsculas y minúsculas", "Home", "Font"), |s, p: CaseParams| {
        let mut changed = 0;
        for id in s.targets(&p.ids) {
            let Some(old) = s.shape(id).map(|x| s.doc.text(x).to_string()) else { continue };
            let Some(new) = change_words(&old, &p.mode) else {
                return Err(CmdError::Params(format!("mode must be sentence, lower, upper, title or toggle, not `{}`", p.mode)));
            };
            if new != old {
                s.apply(Op::SetText { page: s.page, id, text: Some(new) })?;
                changed += 1;
            }
        }
        Ok(json!({"changed": changed}))
    });
    r.add(m("text.rotate", "Rotate Text", "Girar texto", "Home", "Paragraph"), |s, p: TurnParams| {
        let by = p.degrees.filter(|d| d.is_finite()).unwrap_or(90.0).to_radians();
        for id in s.targets(&p.ids) {
            let a = (s.num(id, names::TXT_ANGLE) + by).rem_euclid(std::f64::consts::TAU);
            let a = if a < 1e-9 || std::f64::consts::TAU - a < 1e-9 { 0.0 } else { a };
            s.set_cell(id, names::TXT_ANGLE, Cell::value(a))?;
        }
        ok()
    });
    r.add(
        m("text.block", "Text Block", "Bloque de texto", "Home", "Tools").doc("Moves, resizes or rotates a shape's text apart from the shape."),
        |s, p: BlockParams| {
            let id = one(s, p.id)?;
            const CELLS: [&str; 4] = ["TxtPinX", "TxtPinY", "TxtWidth", "TxtHeight"];
            if p.reset {
                let cells = CELLS.iter().chain([&names::TXT_ANGLE]).map(|c| (c.to_string(), None)).collect();
                s.apply(Op::SetCells { page: s.page, id, cells })?;
                return ok();
            }
            let (w, h) = (s.num(id, names::WIDTH).abs(), s.num(id, names::HEIGHT).abs());
            let own = s.shape(id).is_some_and(|x| s.doc.cell(x, "TxtWidth").is_some());
            let now = if own { CELLS.map(|c| s.num(id, c)) } else { [w / 2.0, h / 2.0, w, h] };
            let mut cells = Vec::new();
            for (i, (name, v)) in CELLS.iter().zip([p.x, p.y, p.width, p.height]).enumerate() {
                let v = v.filter(|v| v.is_finite()).unwrap_or(now.get(i).copied().unwrap_or(1.0));
                let v = if i < 2 { v.clamp(-1e4, 1e4) } else { v.abs().clamp(0.05, 1e4) };
                cells.push((name.to_string(), Some(Cell::value(v))));
            }
            if let Some(a) = p.angle.filter(|a| a.is_finite()) {
                cells.push((names::TXT_ANGLE.to_string(), Some(Cell::value(a.to_radians()))));
            }
            s.apply(Op::SetCells { page: s.page, id, cells })?;
            ok()
        },
    );
    r.add(
        m("insert.field", "Field", "Campo", "Insert", "Text")
            .doc("Adds to the text a value kept up to date: page number, page name, size, shape data…"),
        |s, p: FieldParams| {
            let known = fields::FIELDS.iter().any(|f| f.0 == p.field)
                || p.field.strip_prefix("data:").is_some_and(|n| !n.is_empty() && !n.contains([']', '\n']) && n.len() < 100);
            if !known {
                return Err(CmdError::Params(format!("there is no field `{}`", p.field)));
            }
            add_text(s, p.id, &format!("&[{}]", p.field))
        },
    );
    r.add(m("insert.symbol", "Symbol", "Símbolo", "Insert", "Text"), |s, p: SymbolParams| {
        let t: String = p.symbol.chars().filter(|c| !c.is_control()).take(8).collect();
        if t.trim().is_empty() {
            return Err(CmdError::Params("give a symbol".into()));
        }
        add_text(s, p.id, &t)
    });
    r.add(
        m("shape.screenTip", "ScreenTip", "Información en pantalla", "Insert", "Text").doc("The text shown when the pointer rests on the shape."),
        |s, p: TipParams| {
            let id = one(s, p.id)?;
            let text: String = p.text.trim().chars().take(1000).collect();
            let cell = (!text.is_empty()).then(|| Cell::value(text.as_str()));
            s.apply(Op::SetCell { page: s.page, id, name: "Comment".into(), cell })?;
            ok()
        },
    );
    r.add(
        m("review.synonyms", "Thesaurus", "Sinónimos", "Review", "Proofing").ro().doc("Words that can replace one, from VisioCraft's own list."),
        |_, p: SynonymParams| {
            let word: String = p.word.chars().take(60).collect();
            Ok(json!({"word": word, "synonyms": synonyms(&word)}))
        },
    );
    r.add(
        m("report.shapes", "Shape Reports", "Informes de formas", "Review", "Reports")
            .doc("Counts the shapes of the page or the drawing by kind, with their mean size."),
        |s, p: ReportParams| report(s, &p),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_and_synonyms() {
        assert_eq!(change_words("REVISAR el pedido. fin", "sentence").as_deref(), Some("Revisar el pedido. Fin"));
        assert_eq!(change_words("mapa DE red", "title").as_deref(), Some("Mapa De Red"));
        assert_eq!(change_words("Hoja &[pageName] ok", "upper").as_deref(), Some("HOJA &[pageName] OK"));
        assert_eq!(change_words("aB", "toggle").as_deref(), Some("Ab"));
        assert!(change_words("x", "nada").is_none());
        assert!(synonyms("Revisar").contains(&"Comprobar".to_string()));
        assert!(synonyms("tareas").contains(&"actividades".to_string()));
        assert!(synonyms("zzz").is_empty());
    }
}
