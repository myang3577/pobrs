//! GGG markup in the item text of the game and of its web APIs.

/// Converts GGG markup (`<tag>{text}` and `[a|b]`) to plain text (`escapeGGGString`).
#[must_use]
pub fn escape_ggg_string(text: &str) -> String {
    let unwrapped = unwrap_tag_braces(text);
    unwrap_brackets(&unwrapped)
}

/// `<[^>]+>{([^}]+)}` to `$1`.
fn unwrap_tag_braces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        if let Some((inner, consumed)) = tag_brace_span(tail) {
            out.push_str(inner);
            rest = &tail[consumed..];
        } else {
            out.push('<');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Matches `<x>{y}` at the start of `tail`. Returns `y` and the matched byte length.
fn tag_brace_span(tail: &str) -> Option<(&str, usize)> {
    let close = tail.find('>')?;
    if close < 2 {
        return None;
    }
    let after = &tail[close + 1..];
    let body = after.strip_prefix('{')?;
    let end = body.find('}')?;
    if end == 0 {
        return None;
    }
    Some((&body[..end], close + 1 + 1 + end + 1))
}

/// `[x]` to `x` and `[a|b]` to `b`.
fn unwrap_brackets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        let replaced = tail.find(']').and_then(|end| {
            let inner = &tail[..end];
            let value = match inner.split_once('|') {
                None => inner,
                Some((first, second)) if !first.is_empty() && !second.contains('|') => second,
                Some(_) => return None,
            };
            (!value.is_empty()).then_some((value, end + 1))
        });
        if let Some((value, consumed)) = replaced {
            out.push_str(value);
            rest = &tail[consumed..];
        } else {
            out.push('[');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::escape_ggg_string;

    #[test]
    fn removes_tags_and_keeps_the_shown_text_of_links() {
        assert_eq!(
            escape_ggg_string("<enchanted>{Corrupted} [Spirit] and [Critical|Critical Hit]"),
            "Corrupted Spirit and Critical Hit"
        );
        assert_eq!(escape_ggg_string("[a|b|c] <x> {y}"), "[a|b|c] <x> {y}");
    }
}
