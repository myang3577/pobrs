//! JSON text in the format of the `dkjson` encoder of upstream with `indent = true`: sorted
//! object keys, each key on its own line, and arrays on one line.

use std::fmt::Write as _;

use serde_json::Value;

/// Code points that `dkjson` escapes in addition to the control characters (`quotestring`).
fn needs_unicode_escape(c: char) -> bool {
    matches!(
        u32::from(c),
        0x00..=0x1F
            | 0x7F..=0x9F
            | 0xAD
            | 0x600..=0x604
            | 0x70F
            | 0x17B4..=0x17B5
            | 0x200C..=0x200F
            | 0x2028..=0x202F
            | 0x2060..=0x206F
            | 0xFEFF
            | 0xFFF0..=0xFFFF
    )
}

fn push_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if needs_unicode_escape(c) => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_value(out: &mut String, value: &Value, level: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Number(number) => out.push_str(&number.to_string()),
        Value::String(text) => push_string(out, text),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                push_value(out, item, level + 1);
            }
            out.push(']');
        }
        // An empty table is an array in Lua.
        Value::Object(map) if map.is_empty() => out.push_str("[]"),
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push('\n');
                out.push_str(&"  ".repeat(level + 1));
                push_string(out, key);
                out.push(':');
                push_value(out, item, level + 1);
            }
            out.push('\n');
            out.push_str(&"  ".repeat(level));
            out.push('}');
        }
    }
}

/// The text of `value`.
pub(super) fn to_text(mut value: Value) -> String {
    value.sort_all_objects();
    let mut out = String::new();
    push_value(&mut out, &value, 0);
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::to_text;

    /// The expected texts are those of `dkjson.encode(value, { indent = true })`.
    #[test]
    fn writes_the_format_of_upstream() {
        let value = json!({"name": "A \"b\"\n\u{7f}\u{2028}é", "list": [{"y": 0, "x": "s"}, "t"],
            "empty": []});
        assert_eq!(
            to_text(value),
            "{\n  \"empty\":[],\n  \"list\":[{\n      \"x\":\"s\",\n      \"y\":0\n    },\"t\"],\
             \n  \"name\":\"A \\\"b\\\"\\n\\u007f\\u2028é\"\n}"
        );
    }
}
