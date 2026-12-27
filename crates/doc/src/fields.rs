//! Fields: marks in a shape's text that show a live value when drawn (`&[page]`, `&[pages]`,
//! `&[pageName]`, `&[title]`, `&[author]`, `&[width]`, `&[height]`, `&[data:Name]`). While the
//! text is edited the mark itself shows.

use std::borrow::Cow;

use visiocraft_geom::kurbo::Rect;

use crate::{Document, Page, Shape, shape_bounds};

/// The fields without parameters, with their English and Spanish names.
pub const FIELDS: &[(&str, &str, &str)] = &[
    ("page", "Page number", "Número de página"),
    ("pages", "Number of pages", "Número de páginas"),
    ("pageName", "Page name", "Nombre de la página"),
    ("title", "Drawing title", "Título del dibujo"),
    ("author", "Author", "Autor"),
    ("width", "Shape width", "Ancho de la forma"),
    ("height", "Shape height", "Alto de la forma"),
];

/// The value of one field, if there is such a field.
fn value(doc: &Document, page: &Page, shape: &Shape, name: &str) -> Option<String> {
    let mm = |v: f64| format!("{:.1} mm", if v.is_finite() { v * 25.4 } else { 0.0 });
    Some(match name {
        "page" => doc.pages.iter().filter(|p| !p.background).position(|p| p.id == page.id).map_or(1, |i| i + 1).to_string(),
        "pages" => doc.pages.iter().filter(|p| !p.background).count().to_string(),
        "pageName" => page.name.clone(),
        "title" => doc.meta.title.clone(),
        "author" => doc.meta.author.clone(),
        "width" => mm(doc.num(shape, "Width")),
        "height" => mm(doc.num(shape, "Height")),
        _ => {
            let field = name.strip_prefix("data:")?;
            doc.value(shape, &format!("Prop.{field}")).text()
        }
    })
}

/// The text with its fields replaced by their values.
pub fn expand<'a>(doc: &Document, page: &Page, shape: &Shape, text: &'a str) -> Cow<'a, str> {
    if !text.contains("&[") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("&[") {
        let (before, mark) = rest.split_at(i);
        out.push_str(before);
        let found = mark.find(']').and_then(|end| Some((end, value(doc, page, shape, mark.get(2..end)?)?)));
        match found {
            Some((end, v)) => {
                out.push_str(&v);
                rest = mark.get(end + 1..).unwrap_or("");
            }
            None => {
                out.push_str("&[");
                rest = mark.get(2..).unwrap_or("");
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// The label of a data graphic placed next to its shape, in page coordinates.
pub fn graphic_label_rect(doc: &Document, page: &Page, s: &Shape) -> Option<Rect> {
    let text = doc.value(s, "User.dataGraphic").text();
    if text.trim().is_empty() {
        return None;
    }
    let n = text.lines().take(12).count().max(1) as f64;
    let longest = text.lines().take(12).map(|l| l.chars().count().min(80)).max().unwrap_or(1) as f64;
    let (w, h) = (longest * 0.066 + 0.12, n * 0.14 + 0.06);
    let b = shape_bounds(doc, page, s);
    let gap = 0.06;
    let (x, y) = match doc.value(s, "User.dataGraphicPos").text().as_str() {
        "right" => (b.x1 + gap, b.center().y - h / 2.0),
        "left" => (b.x0 - gap - w, b.center().y - h / 2.0),
        "above" => (b.center().x - w / 2.0, b.y1 + gap),
        "below" => {
            // Under the shape's own name, for those that have it below the drawing.
            let name = if doc.cell(s, "TxtPinY").is_some() && doc.num(s, "TxtPinY") < 0.0 && !doc.text(s).trim().is_empty() {
                doc.text(s).lines().take(4).count() as f64 * doc.num(s, crate::names::CHAR_SIZE).clamp(0.01, 1.0) * 1.3 + 0.03
            } else {
                0.0
            };
            (b.center().x - w / 2.0, b.y0 - gap - name - h)
        }
        _ => return None,
    };
    Some(Rect::new(x, y, x + w, y + h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ShapeId, ShapeKind};

    #[test]
    fn fields_show_their_value_and_other_marks_stay() {
        let mut doc = Document::new();
        doc.pages.push(Page::new(2, "Red"));
        let mut s = Shape::new(ShapeId(1), ShapeKind::Shape);
        s.set("Prop.Costo", 12.0);
        let page = &doc.pages[1];
        let show = |t: &str| expand(&doc, page, &s, t).into_owned();
        assert_eq!(show("Hoja &[page] de &[pages]: &[pageName]"), "Hoja 2 de 2: Red");
        assert_eq!(show("&[data:Costo] $"), "12 $");
        assert_eq!(show("&[nada] &[ &[page"), "&[nada] &[ &[page");
        assert!(matches!(expand(&doc, page, &s, "sin campos"), Cow::Borrowed(_)));
    }
}
