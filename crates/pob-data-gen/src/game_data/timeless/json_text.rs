//! JSON text in the layout that `oxfmt` gives the committed sources in `data-src/` (print width
//! 100), so that a new export passes `task lint` without `task format`.
//!
//! The layout follows the JSON printer of Prettier, which `oxfmt` matches. An object breaks onto
//! one line per key. An array stays on one line when it fits, except that an array of two or
//! more arrays of two or more items always breaks. An array of numbers that does not fit fills
//! each line.

use serde_json::Value;

/// The `printWidth` of `.oxfmtrc.jsonc`.
const PRINT_WIDTH: usize = 100;
const INDENT: usize = 2;

/// `value` as JSON text with a final newline. Write the keys in the order that the file must
/// have: the text keeps the order of each object.
pub(crate) fn json_text(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, 0, 0);
    out.push('\n');
    out
}

/// Writes `value` at the current column, with `depth` levels of indentation for its broken
/// lines, and `tail` characters (a comma) after it on the same line.
fn write_value(out: &mut String, value: &Value, depth: usize, tail: usize) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            write_lines(
                out,
                ['{', '}'],
                map.iter(),
                depth,
                |out, (key, item), tail| {
                    out.push_str(&scalar(&Value::String(key.clone())));
                    out.push_str(": ");
                    write_value(out, item, depth + 1, tail);
                },
            );
        }
        Value::Array(items) if !items.is_empty() => write_array(out, items, depth, tail),
        _ => out.push_str(&scalar(value)),
    }
}

fn write_array(out: &mut String, items: &[Value], depth: usize, tail: usize) {
    if !must_break(items) {
        let flat = flat_text(items);
        if column(out) + width(&flat) + tail <= PRINT_WIDTH {
            out.push_str(&flat);
            return;
        }
        if items.len() > 1 && items.iter().all(Value::is_number) {
            write_filled(out, items, depth);
            return;
        }
    }
    write_lines(out, ['[', ']'], items.iter(), depth, |out, item, tail| {
        write_value(out, item, depth + 1, tail);
    });
}

/// Writes each of `entries` on its own line between `brackets`. `write_entry` gets the number of
/// characters after the entry on its line.
fn write_lines<T>(
    out: &mut String,
    [open, close]: [char; 2],
    entries: impl ExactSizeIterator<Item = T>,
    depth: usize,
    mut write_entry: impl FnMut(&mut String, T, usize),
) {
    out.push(open);
    let last = entries.len().saturating_sub(1);
    for (position, entry) in entries.enumerate() {
        new_line(out, depth + 1);
        write_entry(out, entry, usize::from(position != last));
        if position != last {
            out.push(',');
        }
    }
    new_line(out, depth);
    out.push(close);
}

/// Writes the numbers of `items` with as many on each line as fit.
fn write_filled(out: &mut String, items: &[Value], depth: usize) {
    out.push('[');
    new_line(out, depth + 1);
    let last = items.len() - 1;
    for (position, item) in items.iter().enumerate() {
        let mut text = scalar(item);
        if position != last {
            text.push(',');
        }
        if position > 0 {
            if column(out) + 1 + width(&text) <= PRINT_WIDTH {
                out.push(' ');
            } else {
                new_line(out, depth + 1);
            }
        }
        out.push_str(&text);
    }
    new_line(out, depth);
    out.push(']');
}

/// Whether `items` cannot stay on one line, whatever the width.
fn must_break(items: &[Value]) -> bool {
    let nested_pairs = items.len() > 1
        && items
            .iter()
            .all(|item| item.as_array().is_some_and(|inner| inner.len() > 1));
    nested_pairs || items.iter().any(breaks)
}

fn breaks(value: &Value) -> bool {
    match value {
        Value::Object(map) => !map.is_empty(),
        Value::Array(items) => must_break(items),
        _ => false,
    }
}

/// `items` on one line. Only for items without a broken object or array.
fn flat_text(items: &[Value]) -> String {
    let parts: Vec<String> = items
        .iter()
        .map(|item| match item {
            Value::Array(inner) if !inner.is_empty() => flat_text(inner),
            _ => scalar(item),
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

/// A string, number, boolean, null, or empty object or array.
fn scalar(value: &Value) -> String {
    match value {
        Value::Array(_) => "[]".to_owned(),
        Value::Object(_) => "{}".to_owned(),
        _ => value.to_string(),
    }
}

fn new_line(out: &mut String, depth: usize) {
    out.push('\n');
    out.extend(std::iter::repeat_n(' ', depth * INDENT));
}

fn width(text: &str) -> usize {
    text.chars().count()
}

/// The column after the last character of `out`.
fn column(out: &str) -> usize {
    width(out.rsplit('\n').next().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::{Value, json};

    use super::json_text;
    use crate::game_data::{LegionSource, TimelessIndex};
    use crate::rule_tables::encode_legion_source;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn data_src(path: &str) -> Result<String, std::io::Error> {
        fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../data-src")
                .join(path),
        )
    }

    #[test]
    fn the_committed_timeless_sources_keep_their_layout() -> TestResult {
        let text = data_src("poe1/timeless/timeless_index.json")?;
        let index: TimelessIndex = serde_json::from_str(&text)?;
        let mut value = serde_json::to_value(index)?;
        value.sort_all_objects();
        assert_eq!(json_text(&value), text);
        for game in ["poe1", "poe2"] {
            let text = data_src(&format!("{game}/timeless/legion.json"))?;
            let legion: LegionSource = serde_json::from_str(&text)?;
            let mut value = Value::Object(encode_legion_source(legion)?);
            value.sort_all_objects();
            assert!(json_text(&value) == text, "{game}");
        }
        Ok(())
    }

    #[test]
    fn objects_break_and_short_arrays_stay_on_one_line() {
        let value = json!({ "a": [1, "b", [2, 3]], "c": {}, "d": [], "e": [{ "f": 1 }] });
        let expected = "{\n  \"a\": [1, \"b\", [2, 3]],\n  \"c\": {},\n  \"d\": [],\n  \"e\": [\n    \
                        {\n      \"f\": 1\n    }\n  ]\n}\n";
        assert_eq!(json_text(&value), expected);
    }

    #[test]
    fn arrays_of_pairs_always_break() {
        let value = json!({ "pairs": [[0, 0], [1, 1]], "single": [[0, 0]], "short": [[1], [2]] });
        let expected = "{\n  \"pairs\": [\n    [0, 0],\n    [1, 1]\n  ],\n  \"short\": [[1], [2]],\n  \
                        \"single\": [[0, 0]]\n}\n";
        assert_eq!(json_text(&value), expected);
    }

    #[test]
    fn an_array_breaks_past_the_print_width_with_its_comma() {
        // `  "a": [` and `],` take 10 columns, so a string of 88 characters and its quotes fill
        // 100.
        let fits = "x".repeat(88);
        let breaks = "x".repeat(89);
        let value = json!({ "a": [fits], "b": [breaks], "c": 0 });
        let expected = format!(
            "{{\n  \"a\": [\"{fits}\"],\n  \"b\": [\n    \"{breaks}\"\n  ],\n  \"c\": 0\n}}\n"
        );
        assert_eq!(json_text(&value), expected);
    }

    #[test]
    fn long_number_arrays_fill_each_line() {
        let value = json!({ "b": (1..=35).collect::<Vec<u32>>() });
        let first: Vec<String> = (1..=26).map(|n| n.to_string()).collect();
        let second: Vec<String> = (27..=35).map(|n| n.to_string()).collect();
        let expected = format!(
            "{{\n  \"b\": [\n    {},\n    {}\n  ]\n}}\n",
            first.join(", "),
            second.join(", ")
        );
        assert_eq!(json_text(&value), expected);
    }
}
