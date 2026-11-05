//! A small, bounded XML DOM over quick-xml: enough to read VSDX/VDX/SVG/draw.io parts and to
//! write unknown elements back verbatim. Hostile input is bounded (depth, node count).

use quick_xml::events::Event;

use crate::FormatError;

pub const MAX_DEPTH: usize = 256;
pub const MAX_NODES: usize = 5_000_000;

/// An element: name (with prefix), attributes in order, children and text.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
}

impl Element {
    pub fn new(name: &str) -> Element {
        Element { name: name.to_string(), attrs: Vec::new(), children: Vec::new() }
    }
    /// The local name (without prefix).
    pub fn local(&self) -> &str {
        self.name.rsplit(':').next().unwrap_or(&self.name)
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name || k.rsplit(':').next() == Some(name)).map(|(_, v)| v.as_str())
    }
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| if let Node::Element(e) = n { Some(e) } else { None })
    }
    pub fn child(&self, local: &str) -> Option<&Element> {
        self.elements().find(|e| e.local() == local)
    }
    pub fn children_named<'a>(&'a self, local: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.elements().filter(move |e| e.local() == local)
    }
    /// All text inside, concatenated.
    pub fn text(&self) -> String {
        let mut s = String::new();
        for c in &self.children {
            match c {
                Node::Text(t) => s.push_str(t),
                Node::Element(e) => s.push_str(&e.text()),
            }
        }
        s
    }
    /// Text directly inside (not in child elements).
    pub fn own_text(&self) -> String {
        self.children.iter().filter_map(|n| if let Node::Text(t) = n { Some(t.as_str()) } else { None }).collect()
    }
    pub fn with_attr(mut self, k: &str, v: impl Into<String>) -> Element {
        self.attrs.push((k.to_string(), v.into()));
        self
    }
    pub fn push(&mut self, e: Element) {
        self.children.push(Node::Element(e));
    }
    /// Appends text (merged with a text node right before it).
    pub fn push_text(&mut self, t: &str) {
        if let Some(Node::Text(last)) = self.children.last_mut() {
            last.push_str(t);
        } else {
            self.children.push(Node::Text(t.to_string()));
        }
    }
    /// Serializes the element.
    pub fn to_xml(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }
    fn write(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (k, v) in &self.attrs {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            out.push_str(&escape(v));
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for c in &self.children {
            match c {
                Node::Text(t) => out.push_str(&escape_text(t)),
                Node::Element(e) => e.write(out),
            }
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Parses a document; returns its root element.
pub fn parse(src: &str) -> Result<Element, FormatError> {
    let mut reader = quick_xml::Reader::from_str(src);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<Element> = vec![Element::new("#document")];
    let mut nodes = 0usize;
    let bad = |e: String| FormatError::Invalid(format!("XML: {e}"));
    loop {
        let ev = reader.read_event().map_err(|e| bad(e.to_string()))?;
        nodes += 1;
        if nodes > MAX_NODES {
            return Err(FormatError::TooLarge);
        }
        match ev {
            Event::Start(s) | Event::Empty(s) if stack.len() > MAX_DEPTH => {
                let _ = s;
                return Err(bad("too deeply nested".into()));
            }
            Event::Start(s) => {
                stack.push(start(&s)?);
            }
            Event::Empty(s) => {
                let e = start(&s)?;
                if let Some(top) = stack.last_mut() {
                    top.push(e);
                }
            }
            Event::End(_) => {
                let Some(done) = stack.pop() else { return Err(bad("unbalanced".into())) };
                match stack.last_mut() {
                    Some(top) => top.push(done),
                    None => return Err(bad("unbalanced".into())),
                }
            }
            Event::Text(t) => {
                let s = t.into_inner().to_string();
                if let Some(top) = stack.last_mut() {
                    top.push_text(&s);
                }
            }
            Event::CData(t) => {
                if let Some(top) = stack.last_mut() {
                    top.push_text(&t.into_inner());
                }
            }
            Event::GeneralRef(r) => {
                // Entity references: the five predefined ones and character references.
                let name = r.into_inner().to_string();
                let s = match name.as_str() {
                    "amp" => "&".to_string(),
                    "lt" => "<".to_string(),
                    "gt" => ">".to_string(),
                    "quot" => "\"".to_string(),
                    "apos" => "'".to_string(),
                    n => n
                        .strip_prefix("#x")
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                        .or_else(|| n.strip_prefix('#').and_then(|d| d.parse().ok()))
                        .and_then(char::from_u32)
                        .map(String::from)
                        .unwrap_or_default(),
                };
                if let Some(top) = stack.last_mut() {
                    top.push_text(&s);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let doc = stack.pop().ok_or_else(|| bad("empty".into()))?;
    if !stack.is_empty() {
        return Err(bad("unclosed elements".into()));
    }
    doc.elements().next().cloned().ok_or_else(|| bad("no root element".into()))
}

fn start(s: &quick_xml::events::BytesStart) -> Result<Element, FormatError> {
    let qname = s.name();
    let name: &str = qname.as_ref();
    let mut e = Element::new(name);
    for a in s.attributes().with_checks(false).flatten() {
        let key: &str = a.key.as_ref();
        let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|v| v.to_string()).unwrap_or_default();
        e.attrs.push((key.to_string(), v));
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_limits() {
        let x = r#"<a x="1 &amp; 2"><b>hi &lt;there&gt; &#233;</b><c/></a>"#;
        let e = parse(x).unwrap();
        assert_eq!(e.attr("x"), Some("1 & 2"));
        assert_eq!(e.child("b").unwrap().text(), "hi <there> é");
        assert_eq!(parse(&e.to_xml()).unwrap(), e);
        let deep = "<a>".repeat(400) + &"</a>".repeat(400);
        assert!(parse(&deep).is_err());
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("").is_err());
    }
}
