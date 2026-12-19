//! Text helpers that mirror the Lua string utilities used by `Item.lua`.

/// Parses the leading signed number of a spec value (`specToNumber`).
///
/// `"+12% (augmented)"` gives `12.0`. Returns `None` when no number leads the text.
pub(super) fn spec_to_number(text: &str) -> Option<f64> {
    let end = text
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '+' || c == '-'))))
        .map_or(text.len(), |(i, _)| i);
    text[..end].parse().ok()
}

/// Same as [`spec_to_number`] but truncates to an unsigned integer.
pub(super) fn spec_to_u32(text: &str) -> Option<u32> {
    let value = spec_to_number(text)?;
    if value.is_finite() && value >= 0.0 && value <= f64::from(u32::MAX) {
        // Truncation is intended: item specs hold whole numbers.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "range checked above"
        )]
        return Some(value as u32);
    }
    None
}

/// Cleans pasted item text (`sanitiseText`). Text with plain ASCII is returned unchanged.
pub(super) fn sanitize_text(text: &str) -> String {
    if text.is_ascii() && !text.contains('<') {
        return text.to_owned();
    }
    let stripped = strip_balanced_angle(text);
    let mut out = String::with_capacity(stripped.len());
    for c in stripped.chars() {
        match c {
            '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{96}' | '\u{97}' => out.push('-'),
            '\u{200B}' => {}
            '\u{E4}' => out.push('a'),
            '\u{F6}' => out.push('o'),
            c if c.is_ascii() => out.push(c),
            c => out.extend(std::iter::repeat_n('?', c.len_utf8())),
        }
    }
    out
}

/// Removes `<...>` groups, including nested ones (`%b<>`).
fn strip_balanced_angle(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0_u32;
    let mut pending = String::new();
    for c in text.chars() {
        match c {
            '<' => {
                depth += 1;
                pending.push(c);
            }
            '>' if depth > 0 => {
                depth -= 1;
                pending.push(c);
                if depth == 0 {
                    pending.clear();
                }
            }
            c if depth > 0 => pending.push(c),
            c => out.push(c),
        }
    }
    // An unbalanced `<` is kept literally, as Lua's `%b<>` fails to match it.
    out.push_str(&pending);
    out
}

/// Converts GGG markup (`<tag>{text}` and `[a|b]`) to plain text (`escapeGGGString`).
pub(super) fn escape_ggg_string(text: &str) -> String {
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

/// Splits raw text into trimmed non-blank lines (`%s*([^\n]*%S)`).
/// Index in `raw` (`str::lines`) of each line that [`non_blank_lines`] keeps.
pub(super) fn line_numbers(raw: &str) -> Vec<usize> {
    raw.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            (!non_blank_lines(&sanitize_text(line)).is_empty()).then_some(index)
        })
        .collect()
}

pub(super) fn non_blank_lines(raw: &str) -> Vec<String> {
    raw.split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(escape_ggg_string)
        .collect()
}
