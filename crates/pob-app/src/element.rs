//! Minimal XML element builder with escaping.

use std::fmt::{Display, Write};

use pob_core::build_xml::{Unmodelled, XmlContent, XmlElement};

/// An XML element with attributes, text, and child elements.
pub(crate) struct Element {
    name: String,
    attrs: Vec<(String, String, bool)>,
    content: Vec<Content>,
}

enum Content {
    Element(Element),
    Text(String),
}

impl Element {
    pub(crate) fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attrs: Vec::new(),
            content: Vec::new(),
        }
    }

    /// Adds an attribute.
    pub(crate) fn attr(mut self, key: &str, value: impl Display) -> Self {
        self.attrs.push((key.to_owned(), value.to_string(), false));
        self
    }

    /// Adds an attribute that keeps line breaks and tabs raw. Upstream `PoB` drops `&#10;`, and
    /// the pobrs reader preserves raw line breaks for these attributes. Use it only for attributes
    /// that the reader reads this way.
    pub(crate) fn attr_raw_newlines(mut self, key: &str, value: impl Display) -> Self {
        self.attrs.push((key.to_owned(), value.to_string(), true));
        self
    }

    /// Adds an attribute when the value is present.
    pub(crate) fn attr_opt<T: Display>(self, key: &str, value: Option<&T>) -> Self {
        match value {
            Some(value) => self.attr(key, value),
            None => self,
        }
    }

    pub(crate) fn text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        if !text.is_empty() {
            self.content.push(Content::Text(text));
        }
        self
    }

    pub(crate) fn child(mut self, child: Self) -> Self {
        self.content.push(Content::Element(child));
        self
    }

    pub(crate) fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.content
            .extend(children.into_iter().map(Content::Element));
        self
    }

    /// Adds the attributes and child elements that the model does not read.
    pub(crate) fn unmodelled(mut self, data: &Unmodelled) -> Self {
        for (key, value) in &data.attributes {
            self = self.attr_raw_newlines(key, value);
        }
        self.children(data.children.iter().map(Self::from))
    }

    /// Adds the unmodelled data in part `key` of the parent of this element.
    pub(crate) fn unmodelled_part(self, parent: &Unmodelled, key: &str) -> Self {
        match parent.parts.get(key) {
            Some(data) => self.unmodelled(data),
            None => self,
        }
    }

    /// Returns whether the element has no attributes and no content.
    pub(crate) const fn is_empty(&self) -> bool {
        self.attrs.is_empty() && self.content.is_empty()
    }

    /// Renders the element. Elements with text have no added whitespace, because it would
    /// change the text.
    pub(crate) fn render(&self) -> String {
        let mut out = String::new();
        self.write_to(&mut out, 0);
        out
    }

    fn write_to(&self, out: &mut String, depth: usize) {
        let indent = "  ".repeat(depth);
        let _ = write!(out, "{indent}<{}", self.name);
        for (key, value, raw_newlines) in &self.attrs {
            let value = escape(value, Attr::from_raw_newlines(*raw_newlines));
            let _ = write!(out, " {key}=\"{value}\"");
        }
        if self.content.is_empty() {
            out.push_str("/>");
            return;
        }
        let has_text = self
            .content
            .iter()
            .any(|content| matches!(content, Content::Text(_)));
        out.push('>');
        for content in &self.content {
            match content {
                Content::Text(text) => out.push_str(&escape(text, Attr::Text)),
                Content::Element(child) if has_text => out.push_str(&child.render()),
                Content::Element(child) => {
                    out.push('\n');
                    child.write_to(out, depth + 1);
                }
            }
        }
        if !has_text {
            let _ = write!(out, "\n{indent}");
        }
        let _ = write!(out, "</{}>", self.name);
    }
}

impl From<&XmlElement> for Element {
    fn from(xml: &XmlElement) -> Self {
        let mut element = Self::new(&xml.name);
        for (key, value) in &xml.attributes {
            element = element.attr_raw_newlines(key, value);
        }
        for content in &xml.content {
            element = match content {
                XmlContent::Element(child) => element.child(Self::from(child)),
                XmlContent::Text(text) => element.text(text),
            };
        }
        element
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Attr {
    Text,
    Normal,
    RawNewlines,
}

impl Attr {
    const fn from_raw_newlines(raw: bool) -> Self {
        if raw { Self::RawNewlines } else { Self::Normal }
    }
}

/// Escapes text for XML. Characters that XML 1.0 forbids are dropped. Line breaks and tabs in
/// attributes use character references, because the parser normalizes them otherwise. Raw-newline
/// attributes keep them as is.
fn escape(value: &str, mode: Attr) -> String {
    let attribute = mode != Attr::Text;
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\n' | '\t' if mode == Attr::RawNewlines => out.push(c),
            '\n' | '\t' if attribute => {
                let _ = write!(out, "&#{};", u32::from(c));
            }
            '\n' | '\t' => out.push(c),
            c if c < ' ' => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_attributes_and_text() {
        let xml = Element::new("A")
            .attr("k", "a\"<&>\nb")
            .child(Element::new("B").text("x<y\r\n&\u{1}"))
            .render();
        assert_eq!(
            xml,
            "<A k=\"a&quot;&lt;&amp;&gt;&#10;b\">\n  <B>x&lt;y&#13;\n&amp;</B>\n</A>"
        );
    }

    #[test]
    fn raw_newline_attributes_keep_line_breaks() {
        let xml = Element::new("A").attr_raw_newlines("k", "a\nb\tc").render();
        assert_eq!(xml, "<A k=\"a\nb\tc\"/>");
    }

    #[test]
    fn renders_empty_element_self_closing() {
        assert_eq!(Element::new("A").attr("n", 1).render(), "<A n=\"1\"/>");
    }
}
