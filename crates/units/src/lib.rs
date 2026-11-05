//! VisioCraft units (L0).
//!
//! Internally every length is in **inches** (the shape sheet's internal unit) and every angle in
//! **radians**. This crate converts to and from the units people type (`25 mm`, `1.5in`, `12pt`,
//! `3'`, `90 deg`), formats values for a locale (decimal comma for `es`), and models the
//! **drawing scale** (page units vs. real-world drawing units, e.g. `1:100` or `1/4" = 1'`).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde::{Deserialize, Serialize};

/// A length or angle unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    In,
    Ft,
    Mm,
    Cm,
    M,
    Pt,
    Px,
    Deg,
    Rad,
}

impl Unit {
    /// Every unit, lengths first.
    pub const ALL: [Unit; 9] = [Unit::In, Unit::Ft, Unit::Mm, Unit::Cm, Unit::M, Unit::Pt, Unit::Px, Unit::Deg, Unit::Rad];

    /// Inches (lengths) or radians (angles) per one of this unit.
    pub fn factor(self) -> f64 {
        match self {
            Unit::In => 1.0,
            Unit::Ft => 12.0,
            Unit::Mm => 1.0 / 25.4,
            Unit::Cm => 1.0 / 2.54,
            Unit::M => 1000.0 / 25.4,
            Unit::Pt => 1.0 / 72.0,
            Unit::Px => 1.0 / 96.0,
            Unit::Deg => std::f64::consts::PI / 180.0,
            Unit::Rad => 1.0,
        }
    }

    pub fn is_angle(self) -> bool {
        matches!(self, Unit::Deg | Unit::Rad)
    }

    /// The suffix written after a number.
    pub fn suffix(self) -> &'static str {
        match self {
            Unit::In => "in",
            Unit::Ft => "ft",
            Unit::Mm => "mm",
            Unit::Cm => "cm",
            Unit::M => "m",
            Unit::Pt => "pt",
            Unit::Px => "px",
            Unit::Deg => "deg",
            Unit::Rad => "rad",
        }
    }

    /// Parses a unit suffix (case-insensitive, with the usual aliases).
    pub fn from_suffix(s: &str) -> Option<Unit> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "in" | "inch" | "inches" | "\"" | "pulg" => Unit::In,
            "ft" | "feet" | "foot" | "'" | "pie" | "pies" => Unit::Ft,
            "mm" => Unit::Mm,
            "cm" => Unit::Cm,
            "m" => Unit::M,
            "pt" => Unit::Pt,
            "px" => Unit::Px,
            "deg" | "°" | "grados" => Unit::Deg,
            "rad" => Unit::Rad,
            _ => return None,
        })
    }

    /// Converts `v` in this unit to internal units (inches or radians).
    pub fn to_internal(self, v: f64) -> f64 {
        v * self.factor()
    }

    /// Converts `v` in internal units to this unit.
    pub fn from_internal(self, v: f64) -> f64 {
        v / self.factor()
    }
}

/// Errors from parsing a measurement.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum UnitError {
    #[error("empty measurement")]
    Empty,
    #[error("not a number: {0}")]
    NotANumber(String),
    #[error("unknown unit: {0}")]
    UnknownUnit(String),
    #[error("value out of range")]
    OutOfRange,
}

/// Largest magnitude a parsed length may have (internal units): one mile of paper is enough.
pub const MAX_ABS: f64 = 1.0e7;

/// A locale for number formatting: which decimal separator to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    En,
    Es,
}

impl Locale {
    pub fn from_tag(tag: &str) -> Locale {
        if tag.to_ascii_lowercase().starts_with("es") { Locale::Es } else { Locale::En }
    }
    pub fn decimal(self) -> char {
        match self {
            Locale::En => '.',
            Locale::Es => ',',
        }
    }
}

/// A number with a unit, e.g. `2.5 cm`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    pub value: f64,
    pub unit: Unit,
}

impl Measure {
    pub fn new(value: f64, unit: Unit) -> Measure {
        Measure { value, unit }
    }
    /// The value in internal units.
    pub fn internal(self) -> f64 {
        self.unit.to_internal(self.value)
    }
}

/// Parses `"2.5cm"`, `"2,5 cm"`, `"1.5"` (in `default` unit), `"3'"`, `"-90deg"`.
/// Both `.` and `,` are accepted as the decimal separator.
pub fn parse(s: &str, default: Unit) -> Result<Measure, UnitError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(UnitError::Empty);
    }
    // Split at the first char that can't be part of a number.
    let split = s
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || *c == ',' || ((*c == '-' || *c == '+') && *i == 0) || *c == 'e' && *i > 0))
        .map_or(s.len(), |(i, _)| i);
    let (num, unit) = s.split_at(split);
    let num = num.trim().replace(',', ".");
    let value: f64 = num.parse().map_err(|_| UnitError::NotANumber(num.clone()))?;
    if !value.is_finite() {
        return Err(UnitError::OutOfRange);
    }
    let unit =
        if unit.trim().is_empty() { default } else { Unit::from_suffix(unit).ok_or_else(|| UnitError::UnknownUnit(unit.trim().to_string()))? };
    if unit.to_internal(value).abs() > MAX_ABS {
        return Err(UnitError::OutOfRange);
    }
    Ok(Measure { value, unit })
}

/// Formats an internal value in `unit` with up to `decimals` decimals (trailing zeros trimmed) for
/// the locale, e.g. `format(1.0, Unit::Mm, 2, Locale::Es) == "25,4 mm"`.
pub fn format(internal: f64, unit: Unit, decimals: usize, locale: Locale) -> String {
    let v = unit.from_internal(if internal.is_finite() { internal } else { 0.0 });
    let mut s = format!("{v:.decimals$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into();
    }
    let s = s.replace('.', &locale.decimal().to_string());
    format!("{s} {}", unit.suffix())
}

/// A drawing scale: `page` length on paper represents `drawing` length in the world.
/// `1:100` is `page = 1 cm, drawing = 100 cm`; `1/4" = 1'` is `page = 0.25 in, drawing = 12 in`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawingScale {
    /// Paper length (internal units).
    pub page: f64,
    /// World length (internal units).
    pub drawing: f64,
    /// The unit drawing measurements are shown in.
    pub unit: Unit,
}

impl Default for DrawingScale {
    fn default() -> Self {
        DrawingScale { page: 1.0, drawing: 1.0, unit: Unit::In }
    }
}

impl DrawingScale {
    /// World units per paper unit (100 for 1:100). Never zero or non-finite.
    pub fn ratio(&self) -> f64 {
        let r = self.drawing / self.page;
        if r.is_finite() && r > 0.0 { r } else { 1.0 }
    }
    /// Converts a page length (internal) to the world length (internal).
    pub fn to_drawing(&self, page_len: f64) -> f64 {
        page_len * self.ratio()
    }
    /// Converts a world length (internal) to the page length (internal).
    pub fn to_page(&self, drawing_len: f64) -> f64 {
        drawing_len / self.ratio()
    }

    /// Parses `"1:100"` (metric, shown in m), or `"<page> = <drawing>"` such as `1/4" = 1'` or
    /// `1 cm = 2 m`.
    pub fn parse(s: &str) -> Result<DrawingScale, UnitError> {
        let s = s.trim();
        if let Some((a, b)) = s.split_once(':') {
            let a: f64 = a.trim().replace(',', ".").parse().map_err(|_| UnitError::NotANumber(a.into()))?;
            let b: f64 = b.trim().replace(',', ".").parse().map_err(|_| UnitError::NotANumber(b.into()))?;
            if !(a > 0.0 && b > 0.0 && a.is_finite() && b.is_finite()) {
                return Err(UnitError::OutOfRange);
            }
            return Ok(DrawingScale { page: a, drawing: b, unit: Unit::M });
        }
        let (a, b) = s.split_once('=').ok_or(UnitError::Empty)?;
        let page = parse_fraction(a, Unit::In)?;
        let drawing = parse_fraction(b, Unit::Ft)?;
        if !(page.internal() > 0.0 && drawing.internal() > 0.0) {
            return Err(UnitError::OutOfRange);
        }
        Ok(DrawingScale { page: page.internal(), drawing: drawing.internal(), unit: drawing.unit })
    }
}

/// Like [`parse`] but also accepts a simple fraction, `1/4"`.
pub fn parse_fraction(s: &str, default: Unit) -> Result<Measure, UnitError> {
    let s = s.trim();
    if let Some((n, rest)) = s.split_once('/') {
        let n: f64 = n.trim().parse().map_err(|_| UnitError::NotANumber(n.into()))?;
        let m = parse(rest, default)?;
        if m.value == 0.0 {
            return Err(UnitError::OutOfRange);
        }
        return Ok(Measure { value: n / m.value, unit: m.unit });
    }
    parse(s, default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_measurements() {
        assert!((parse("25.4mm", Unit::In).unwrap().internal() - 1.0).abs() < 1e-12);
        assert!((parse("2,54 cm", Unit::In).unwrap().internal() - 1.0).abs() < 1e-12);
        assert_eq!(parse("72pt", Unit::In).unwrap().internal(), 1.0);
        assert_eq!(parse("3", Unit::Ft).unwrap().internal(), 36.0);
        assert_eq!(parse("1'", Unit::In).unwrap().internal(), 12.0);
        assert!((parse("180 deg", Unit::Rad).unwrap().internal() - std::f64::consts::PI).abs() < 1e-12);
        assert!(parse("abc", Unit::In).is_err());
        assert!(parse("1 furlong", Unit::In).is_err());
        assert!(parse("1e300", Unit::In).is_err());
        assert!(parse("", Unit::In).is_err());
    }

    #[test]
    fn formats_for_locale() {
        assert_eq!(format(1.0, Unit::Mm, 2, Locale::Es), "25,4 mm");
        assert_eq!(format(1.0, Unit::In, 3, Locale::En), "1 in");
        assert_eq!(format(-0.0, Unit::In, 2, Locale::En), "0 in");
        assert_eq!(format(f64::NAN, Unit::In, 2, Locale::En), "0 in");
    }

    #[test]
    fn drawing_scales() {
        let s = DrawingScale::parse("1:100").unwrap();
        assert_eq!(s.ratio(), 100.0);
        let s = DrawingScale::parse("1/4\" = 1'").unwrap();
        assert_eq!(s.ratio(), 48.0);
        assert_eq!(s.to_drawing(0.25), 12.0);
        assert!(DrawingScale::parse("0:1").is_err());
        assert!(DrawingScale::parse("nonsense").is_err());
    }

    proptest::proptest! {
        #[test]
        fn parse_never_panics(s in ".{0,24}") {
            let _ = parse(&s, Unit::In);
            let _ = DrawingScale::parse(&s);
        }
        #[test]
        fn roundtrip(v in -1000.0f64..1000.0) {
            for u in Unit::ALL {
                let back = u.to_internal(u.from_internal(v));
                proptest::prop_assert!((back - v).abs() < 1e-9);
            }
        }
    }
}
