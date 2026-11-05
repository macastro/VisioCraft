//! Layers: add, assign, visibility, lock, print.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::Layer;

use super::ok;
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddParams {
    pub name: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssignParams {
    /// Layer index or name.
    pub layer: serde_json::Value,
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Remove from the layer instead.
    #[serde(default)]
    pub remove: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetParams {
    pub layer: serde_json::Value,
    #[serde(default)]
    pub visible: Option<bool>,
    #[serde(default)]
    pub locked: Option<bool>,
    #[serde(default)]
    pub print: Option<bool>,
    #[serde(default)]
    pub color: Option<String>,
}

fn index(s: &Session, v: &serde_json::Value) -> Result<usize, CmdError> {
    let page = s.page().ok_or_else(|| CmdError::Failed("no page".into()))?;
    let i = match v {
        serde_json::Value::Number(n) => n.as_u64().map(|x| x as usize),
        serde_json::Value::String(n) => page.layers.iter().position(|l| l.name.eq_ignore_ascii_case(n)),
        _ => None,
    };
    i.filter(|i| *i < page.layers.len()).ok_or_else(|| CmdError::Params(format!("no layer {v}")))
}

pub fn register(r: &mut Registry) {
    r.add(m("layer.add", "New layer", "Nueva capa", "Home", "Editing"), |s, p: AddParams| {
        let Some(mut page) = s.page().cloned() else { return fail("no page") };
        if p.name.trim().is_empty() || page.layers.len() >= 1000 {
            return Err(CmdError::Params("bad layer name".into()));
        }
        page.layers.push(Layer::new(p.name.trim()));
        let i = page.layers.len() - 1;
        s.apply(Op::SetPage { page: Box::new(page) })?;
        Ok(json!({"index": i}))
    });
    r.add(m("layer.assign", "Assign to layer", "Asignar a capa", "Home", "Editing"), |s, p: AssignParams| {
        let li = index(s, &p.layer)? as u32;
        for id in s.targets(&p.ids) {
            let Some(mut sh) = s.shape(id).cloned() else { continue };
            if p.remove {
                sh.layers.retain(|l| *l != li);
            } else if !sh.layers.contains(&li) {
                sh.layers.push(li);
            }
            sh.computed.clear();
            s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })?;
        }
        ok()
    });
    r.add(m("layer.set", "Layer properties", "Propiedades de capa", "Home", "Editing"), |s, p: SetParams| {
        let li = index(s, &p.layer)?;
        let Some(mut page) = s.page().cloned() else { return fail("no page") };
        if let Some(l) = page.layers.get_mut(li) {
            if let Some(v) = p.visible {
                l.visible = v;
            }
            if let Some(v) = p.locked {
                l.locked = v;
            }
            if let Some(v) = p.print {
                l.print = v;
            }
            if let Some(c) = &p.color {
                l.color = Some(crate::cmd::format::color(c)?);
            }
        }
        s.apply(Op::SetPage { page: Box::new(page) })?;
        ok()
    });
}
