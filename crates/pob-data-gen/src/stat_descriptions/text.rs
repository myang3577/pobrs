//! The placeholders of a description text (`StatDescriber.lua`, the `gsub` calls).

use pob_core::breakdown::lua_format;

use super::{NumberFormat, StatValue};

/// `string.format("%" .. fmt, value)`, with a `+` for `signed`.
pub(super) fn format_value(value: &StatValue, signed: bool) -> String {
    let (text, number) = match value {
        StatValue::Text(text) => return text.clone(),
        StatValue::Number(number, NumberFormat::Integer) => (lua_format::d(*number), *number),
        StatValue::Number(number, NumberFormat::General) => (lua_format::g(*number), *number),
        StatValue::Number(number, NumberFormat::TwoPlaces) => (lua_format::f(*number, 2), *number),
    };
    if signed && !text.starts_with('-') && !number.is_nan() {
        format!("+{text}")
    } else {
        text
    }
}

/// The placeholder at the start of `rest`, and its length: `{N}`, `{}`, `{:d}`, `{:+d}`,
/// `{N:d}`, `{N:+d}`, or `{N:-d}`. `{:+d}` has no sign, as upstream.
pub(super) fn placeholder(rest: &str) -> Option<(usize, bool, usize)> {
    let end = rest.find('}')?;
    let inner = &rest[1..end];
    let (index, spec) = inner.split_once(':').unwrap_or((inner, ""));
    let index = match index {
        "" => 0,
        digit if digit.len() == 1 => digit.parse().ok()?,
        _ => return None,
    };
    let explicit = !inner.starts_with(':') && !inner.is_empty();
    let signed = match spec {
        "" if !inner.contains(':') => false,
        "d" | "-d" => false,
        "+d" => explicit,
        _ => return None,
    };
    Some((index, signed, end + 1))
}

/// The text with its placeholders filled, then `%%` as `%`.
fn fill(template: &str, values: &[StatValue]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find(['{', '%']) {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        if rest.starts_with("%%") {
            out.push('%');
            rest = &rest[2..];
            continue;
        }
        if rest.starts_with('%') {
            out.push('%');
            rest = &rest[1..];
            continue;
        }
        if let Some((index, signed, len)) = placeholder(rest) {
            let value = values.get(index);
            out.push_str(&value.map_or_else(String::new, |v| format_value(v, signed)));
            rest = &rest[len..];
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The lines of a filled text. Upstream splits on the two characters `\n`, not on a line break.
pub(super) fn lines(template: &str, values: &[StatValue]) -> Vec<String> {
    fill(template, values)
        .split("\\n")
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}
