//! Attribute text with the raw line breaks and tabs that `PoB` writes.

use roxmltree::{Attribute, Node};

/// Reads an attribute and keeps the raw line breaks and tabs that `PoB`'s Lua XML writer emits.
///
/// XML 1.0 §3.3.3 changes them to spaces, which breaks multi-line text such as legacy
/// `customMods` and quest strings.
#[must_use]
pub fn attribute_text(node: Node<'_, '_>, attr: Attribute<'_, '_>) -> String {
    let raw = node
        .document()
        .input_text()
        .get(attr.range_value())
        .unwrap_or_default();
    if !raw.contains(['\n', '\r', '\t']) {
        return attr.value().to_owned();
    }
    unescape(raw)
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else if ch == '&' {
            decode_entity(&mut chars, &mut out);
        } else {
            out.push(ch);
        }
    }
    out
}

fn decode_entity(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, out: &mut String) {
    let mut ent = String::new();
    let mut closed = false;
    for next in chars.by_ref() {
        if next == ';' {
            closed = true;
            break;
        }
        ent.push(next);
    }
    if !closed {
        out.push('&');
        out.push_str(&ent);
        return;
    }
    let decoded = match ent.as_str() {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        s => decode_char_ref(s),
    };
    if let Some(ch) = decoded {
        out.push(ch);
    } else {
        out.push('&');
        out.push_str(&ent);
        out.push(';');
    }
}

fn decode_char_ref(ent: &str) -> Option<char> {
    let rest = ent.strip_prefix('#')?;
    let code = if let Some(hex) = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        rest.parse::<u32>().ok()?
    };
    char::from_u32(code)
}
