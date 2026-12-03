//! Minimal XML element builder with escaping.

use std::fmt::{Display, Write};

/// An XML element with attributes, text, and child elements.
pub(crate) struct Element {
    name: String,
    attrs: Vec<(&'static str, String, bool)>,
    text: String,
    children: Vec<Self>,
}

impl Element {
    pub(crate) fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attrs: Vec::new(),
            text: String::new(),
            children: Vec::new(),
        }
    }

    /// Adds an attribute.
    pub(crate) fn attr(mut self, key: &'static str, value: impl Display) -> Self {
        self.attrs.push((key, value.to_string(), false));
        self
    }

    /// Adds an attribute that keeps line breaks as raw `\n`. Upstream `PoB` drops `&#10;`, and
    /// the pobrs reader preserves raw line breaks for these attributes. Use it only for attributes
    /// that the reader reads this way.
    pub(crate) fn attr_raw_newlines(mut self, key: &'static str, value: impl Display) -> Self {
        self.attrs.push((key, value.to_string(), true));
        self
    }

    /// Adds an attribute when the value is present.
    pub(crate) fn attr_opt<T: Display>(self, key: &'static str, value: Option<&T>) -> Self {
        match value {
            Some(value) => self.attr(key, value),
            None => self,
        }
    }

    pub(crate) fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub(crate) fn child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    pub(crate) fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children.extend(children);
        self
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
        if self.text.is_empty() && self.children.is_empty() {
            out.push_str("/>");
        } else if self.text.is_empty() {
            out.push_str(">\n");
            for child in &self.children {
                child.write_to(out, depth + 1);
                out.push('\n');
            }
            let _ = write!(out, "{indent}</{}>", self.name);
        } else {
            let _ = write!(out, ">{}", escape(&self.text, Attr::Text));
            for child in &self.children {
                out.push_str(&child.render());
            }
            let _ = write!(out, "</{}>", self.name);
        }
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
/// attributes keep `\n` as is.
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
            '\n' if mode == Attr::RawNewlines => out.push(c),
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
        assert_eq!(xml, "<A k=\"a\nb&#9;c\"/>");
    }

    #[test]
    fn renders_empty_element_self_closing() {
        assert_eq!(Element::new("A").attr("n", 1).render(), "<A n=\"1\"/>");
    }
}
