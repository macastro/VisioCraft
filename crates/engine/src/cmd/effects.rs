//! Effects of the Format Shape pane: gradients, reflection, soft edges, bevels and 3-D rotation.
//! Sizes come in points, angles in degrees and transparency from 0 to 1; what is left out stays
//! as it was.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::{Cell, ShapeId};

use super::format::color;
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session};

pub(crate) type Cells = Vec<(String, Option<Cell>)>;

/// A finite number within limits, or an error.
pub(crate) fn within(v: f64, lo: f64, hi: f64) -> Result<f64, CmdError> {
    if v.is_finite() { Ok(v.clamp(lo, hi)) } else { Err(CmdError::Params("the numbers must be finite".into())) }
}

/// Collects the cells to write: each `set` skips what was not given.
#[derive(Default)]
pub(crate) struct Sheet(pub Cells);

impl Sheet {
    pub fn num(&mut self, name: &str, v: Option<f64>, scale: f64, lo: f64, hi: f64) -> Result<(), CmdError> {
        if let Some(v) = v {
            self.0.push((name.into(), Some(Cell::value(within(v, lo, hi)? / scale))));
        }
        Ok(())
    }
    /// Points, kept in inches.
    pub fn points(&mut self, name: &str, v: Option<f64>, most: f64) -> Result<(), CmdError> {
        self.num(name, v, 72.0, 0.0, most)
    }
    /// Degrees, kept in radians.
    pub fn degrees(&mut self, name: &str, v: Option<f64>) -> Result<(), CmdError> {
        if let Some(v) = v {
            self.0.push((name.into(), Some(Cell::value((within(v, -36_000.0, 36_000.0)? % 360.0).to_radians()))));
        }
        Ok(())
    }
    pub fn kind(&mut self, name: &str, v: Option<u32>, most: u32) {
        if let Some(v) = v {
            self.0.push((name.into(), Some(Cell::value(f64::from(v.min(most))))));
        }
    }
    pub fn color(&mut self, name: &str, v: &Option<String>) -> Result<(), CmdError> {
        if let Some(c) = v {
            let c = color(c)?;
            // `none`: back to the shape's own colour.
            self.0.push((name.into(), (c != "none").then(|| Cell::value(c.as_str()))));
        }
        Ok(())
    }
    pub fn clear(&mut self, names: &[&str]) {
        self.0.extend(names.iter().map(|n| (n.to_string(), None)));
    }
    pub fn write(self, s: &mut Session, ids: &[ShapeId]) -> Result<(), CmdError> {
        for id in ids {
            // Cells that are not there need no removal.
            let has = |n: &str| s.shape(*id).is_some_and(|x| x.cells.contains_key(n));
            let cells: Cells = self.0.iter().filter(|(n, c)| c.is_some() || has(n)).cloned().collect();
            if !cells.is_empty() {
                s.apply(Op::SetCells { page: s.page, id: *id, cells })?;
            }
        }
        Ok(())
    }
}

#[derive(Deserialize, JsonSchema, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    /// From this colour…
    pub from: String,
    /// … to this one.
    pub to: String,
    /// `linear` (default), `radial` or `rectangular`.
    #[serde(default)]
    pub shape: Option<String>,
    /// Direction in degrees, counter-clockwise from the right (linear only).
    #[serde(default)]
    pub angle: Option<f64>,
}

/// The cells of a gradient for `Fill` or `Line`.
pub(crate) fn gradient(sheet: &mut Sheet, kind: &str, g: &Gradient) -> Result<(), CmdError> {
    let dir = match g.shape.as_deref().unwrap_or("linear") {
        "linear" => 0.0,
        "radial" => 3.0,
        "rectangular" => 10.0,
        _ => return Err(CmdError::Params("shape: linear, radial or rectangular".into())),
    };
    let (from, to) = (color(&g.from)?, color(&g.to)?);
    if from == "none" || to == "none" {
        return Err(CmdError::Params("a gradient needs two colours".into()));
    }
    sheet.0.push((format!("{kind}GradientEnabled"), Some(Cell::value(true))));
    sheet.0.push((format!("{kind}GradientDir"), Some(Cell::value(dir))));
    sheet.degrees(&format!("{kind}GradientAngle"), Some(g.angle.unwrap_or(0.0)))?;
    for (i, (c, at)) in [(from, 0.0), (to, 1.0)].iter().enumerate() {
        let n = i + 1;
        sheet.0.push((format!("{kind}Gradient.GradientStopColor{n}"), Some(Cell::value(c.as_str()))));
        sheet.0.push((format!("{kind}Gradient.GradientStopColorTrans{n}"), Some(Cell::value(0.0))));
        sheet.0.push((format!("{kind}Gradient.GradientStopPosition{n}"), Some(Cell::value(*at))));
    }
    // A drawing from elsewhere may have more stops.
    for n in 3..=10 {
        for c in ["GradientStopColor", "GradientStopColorTrans", "GradientStopPosition"] {
            sheet.0.push((format!("{kind}Gradient.{c}{n}"), None));
        }
    }
    Ok(())
}

/// Takes a gradient away.
pub(crate) fn no_gradient(sheet: &mut Sheet, kind: &str) {
    for c in ["Enabled", "Dir", "Angle"] {
        sheet.0.push((format!("{kind}Gradient{c}"), None));
    }
    for n in 1..=10 {
        for c in ["GradientStopColor", "GradientStopColorTrans", "GradientStopPosition"] {
            sheet.0.push((format!("{kind}Gradient.{c}{n}"), None));
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReflectionParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// How much of the shape is reflected, 0–1 (0 removes the reflection).
    #[serde(default)]
    pub size: Option<f64>,
    /// 0–1.
    #[serde(default)]
    pub transparency: Option<f64>,
    /// Points.
    #[serde(default)]
    pub blur: Option<f64>,
    /// Gap between the shape and its reflection, in points.
    #[serde(default)]
    pub distance: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SoftParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Points over which the edge fades (0 removes it).
    pub size: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BevelParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Takes every 3-D format away before anything else.
    #[serde(default)]
    pub reset: bool,
    /// 0 none, 1 circle, 2 relaxed inset, 3 cross, 4 cool slant, 5 angle, 6 soft round, 7 convex,
    /// 8 slope, 9 divot, 10 riblet, 11 hard edge, 12 art deco.
    #[serde(default)]
    pub top: Option<u32>,
    /// Points.
    #[serde(default)]
    pub top_width: Option<f64>,
    #[serde(default)]
    pub top_height: Option<f64>,
    /// The bevel of the back, seen when the shape is turned round.
    #[serde(default)]
    pub bottom: Option<u32>,
    #[serde(default)]
    pub bottom_width: Option<f64>,
    #[serde(default)]
    pub bottom_height: Option<f64>,
    /// Colour of the sides; `none`: the fill's.
    #[serde(default)]
    pub depth_color: Option<String>,
    /// Points; seen when the shape is rotated in 3-D.
    #[serde(default)]
    pub depth: Option<f64>,
    #[serde(default)]
    pub contour_color: Option<String>,
    /// Points.
    #[serde(default)]
    pub contour: Option<f64>,
    /// 0 none, 1 matte, 2 warm matte, 3 plastic, 4 metal, 5 dark edge, 6 soft edge, 7 flat,
    /// 8 wireframe, 9 powder, 10 translucent powder, 11 clear.
    #[serde(default)]
    pub material: Option<u32>,
    /// 0 none, 1 three point, 2 balance, 3 soft, 4 harsh, 5 flood, 6 contrasting, 7 morning,
    /// 8 sunrise, 9 sunset, 10 chilly, 11 freezing, 12 flat, 13 two point, 14 glow, 15 bright room.
    #[serde(default)]
    pub lighting: Option<u32>,
    /// Degrees.
    #[serde(default)]
    pub lighting_angle: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RotateParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Takes the rotation away before anything else.
    #[serde(default)]
    pub reset: bool,
    /// Degrees: `x` turns it to a side, `y` tilts it and `z` spins it.
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub z: Option<f64>,
    /// Degrees of the view, 0–120.
    #[serde(default)]
    pub perspective: Option<f64>,
    /// `topLeft`, `topRight`, `bottomLeft` or `bottomRight`: the front stays and the depth goes
    /// to that corner, instead of the angles.
    #[serde(default)]
    pub oblique: Option<String>,
    /// The text stays facing the reader.
    #[serde(default)]
    pub keep_text_flat: Option<bool>,
    /// Points above the page.
    #[serde(default)]
    pub distance: Option<f64>,
}

const BEVEL: [&str; 13] = [
    "BevelTopType",
    "BevelTopWidth",
    "BevelTopHeight",
    "BevelBottomType",
    "BevelBottomWidth",
    "BevelBottomHeight",
    "BevelDepthColor",
    "BevelDepthSize",
    "BevelContourColor",
    "BevelContourSize",
    "BevelMaterialType",
    "BevelLightingType",
    "BevelLightingAngle",
];

const ROTATION: [&str; 7] =
    ["RotationXAngle", "RotationYAngle", "RotationZAngle", "RotationType", "Perspective", "KeepTextFlat", "DistanceFromGround"];

fn bevel(s: &mut Session, p: &BevelParams) -> Result<(), CmdError> {
    let ids = s.targets(&p.ids);
    let mut c = Sheet::default();
    if p.reset {
        c.clear(&BEVEL);
        c.write(s, &ids)?;
        c = Sheet::default();
    }
    for (side, kind, w, h) in [("Top", p.top, p.top_width, p.top_height), ("Bottom", p.bottom, p.bottom_width, p.bottom_height)] {
        c.kind(&format!("Bevel{side}Type"), kind, 12);
        c.points(&format!("Bevel{side}Width"), w, 144.0)?;
        c.points(&format!("Bevel{side}Height"), h, 144.0)?;
    }
    c.color("BevelDepthColor", &p.depth_color)?;
    c.points("BevelDepthSize", p.depth, 1000.0)?;
    c.color("BevelContourColor", &p.contour_color)?;
    c.points("BevelContourSize", p.contour, 100.0)?;
    c.kind("BevelMaterialType", p.material, 11);
    c.kind("BevelLightingType", p.lighting, 15);
    c.degrees("BevelLightingAngle", p.lighting_angle)?;
    c.write(s, &ids)?;
    // A bevel needs a size, and a size or a finish needs a bevel, to be seen.
    for id in ids {
        for (side, touched) in [
            ("Top", p.top.is_some() || p.top_width.or(p.top_height).is_some_and(|v| v > 0.0) || p.material.or(p.lighting).is_some_and(|v| v > 0)),
            ("Bottom", p.bottom.is_some() || p.bottom_width.or(p.bottom_height).is_some_and(|v| v > 0.0)),
        ] {
            let (kind, w, h) = (format!("Bevel{side}Type"), format!("Bevel{side}Width"), format!("Bevel{side}Height"));
            let given = if side == "Top" { p.top } else { p.bottom };
            if !touched || given == Some(0) {
                continue;
            }
            if s.num(id, &kind) <= 0.0 {
                if side == "Top" && given.is_none() && s.num(id, "BevelBottomType") > 0.0 && p.top_width.or(p.top_height).is_none() {
                    continue;
                }
                s.set_cell(id, &kind, Cell::value(1.0))?;
            }
            for (cell, asked) in
                [(w, if side == "Top" { p.top_width } else { p.bottom_width }), (h, if side == "Top" { p.top_height } else { p.bottom_height })]
            {
                if asked.is_none() && s.num(id, &cell) <= 0.0 {
                    s.set_cell(id, &cell, Cell::value(6.0 / 72.0))?;
                }
            }
        }
    }
    Ok(())
}

pub fn register(r: &mut Registry) {
    r.add(
        m("format.reflection", "Reflection", "Reflejo", "Home", "Shape Styles").doc("Reflects the shape below itself, fading out."),
        |s, p: ReflectionParams| {
            let ids = s.targets(&p.ids);
            let mut c = Sheet::default();
            if p.size == Some(0.0) {
                c.clear(&["ReflectionSize", "ReflectionTrans", "ReflectionBlur", "ReflectionDist"]);
            } else {
                c.num("ReflectionSize", p.size, 1.0, 0.0, 1.0)?;
                c.num("ReflectionTrans", p.transparency, 1.0, 0.0, 1.0)?;
                c.points("ReflectionBlur", p.blur, 100.0)?;
                c.points("ReflectionDist", p.distance, 200.0)?;
            }
            c.write(s, &ids)?;
            // The rest says nothing without a size.
            for id in ids {
                if p.size.is_none() && s.num(id, "ReflectionSize") <= 0.0 {
                    s.set_cell(id, "ReflectionSize", Cell::value(0.5))?;
                }
            }
            super::ok()
        },
    );
    r.add(m("format.softEdges", "Soft edges", "Bordes suaves", "Home", "Shape Styles").doc("Fades the edge of the shape."), |s, p: SoftParams| {
        let ids = s.targets(&p.ids);
        let size = within(p.size, 0.0, 100.0)?;
        let cell = (size > 0.0).then(|| Cell::value(size / 72.0));
        Sheet(vec![("SoftEdgesSize".into(), cell)]).write(s, &ids)?;
        super::ok()
    });
    r.add(
        m("format.bevel", "3-D format", "Formato 3D", "Home", "Shape Styles").doc("Bevels, depth, contour, material and lighting."),
        |s, p: BevelParams| {
            bevel(s, &p)?;
            super::ok()
        },
    );
    r.add(
        m("format.rotate3d", "3-D rotation", "Giro 3D", "Home", "Shape Styles").doc("Turns the shape in space, with or without perspective."),
        |s, p: RotateParams| {
            let ids = s.targets(&p.ids);
            let mut c = Sheet::default();
            if p.reset {
                c.clear(&ROTATION);
                c.write(s, &ids)?;
                c = Sheet::default();
            }
            if let Some(o) = &p.oblique {
                let kind = match o.as_str() {
                    "topLeft" => 3.0,
                    "topRight" => 4.0,
                    "bottomLeft" => 5.0,
                    "bottomRight" => 6.0,
                    _ => return Err(CmdError::Params("oblique must be topLeft, topRight, bottomLeft or bottomRight".into())),
                };
                c.clear(&["RotationXAngle", "RotationYAngle", "RotationZAngle", "Perspective"]);
                c.0.push(("RotationType".into(), Some(Cell::value(kind))));
                // Without sides there would be nothing to see.
                for id in &ids {
                    if s.num(*id, "BevelDepthSize") <= 0.0 {
                        s.set_cell(*id, "BevelDepthSize", Cell::value(0.25))?;
                    }
                }
            } else if p.x.or(p.y).or(p.z).or(p.perspective).is_some() {
                c.clear(&["RotationType"]);
            }
            c.degrees("RotationXAngle", p.x)?;
            c.degrees("RotationYAngle", p.y)?;
            c.degrees("RotationZAngle", p.z)?;
            if let Some(v) = p.perspective {
                let v = within(v, 0.0, 120.0)?;
                c.0.push(("Perspective".into(), Some(Cell::value(v.to_radians()))));
            }
            if let Some(v) = p.keep_text_flat {
                c.0.push(("KeepTextFlat".into(), Some(Cell::value(v))));
            }
            c.num("DistanceFromGround", p.distance, 72.0, -1000.0, 1000.0)?;
            c.write(s, &ids)?;
            Ok(json!({"shapes": ids.len()}))
        },
    );
}
