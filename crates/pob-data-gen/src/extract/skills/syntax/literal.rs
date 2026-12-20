//! String and number literals of the Lua template subset.

use super::table::Value;

pub(super) fn number(text: &str) -> Result<Value, String> {
    let value = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        let number =
            u64::from_str_radix(hex, 16).map_err(|err| format!("invalid number {text}: {err}"))?;
        number.to_string().parse::<f64>()
    } else {
        text.parse()
    }
    .map_err(|err| format!("invalid number {text}: {err}"))?;
    if !value.is_finite() {
        return Err(format!("non-finite number {text}"));
    }
    Ok(Value::Number(value))
}

pub(super) fn string(text: &str) -> Result<Value, String> {
    if let Some(bracket) = text.strip_prefix('[') {
        let (equals, text) = bracket.split_once('[').ok_or("invalid long string")?;
        let body = &text[..text.len() - equals.len() - 2];
        return Ok(body.strip_prefix('\n').unwrap_or(body).into());
    }
    let mut bytes = text.as_bytes()[1..text.len() - 1]
        .iter()
        .copied()
        .peekable();
    let mut out = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        let escape = bytes.next().ok_or("incomplete string escape")?;
        let decoded = match escape {
            b'a' => 7,
            b'b' => 8,
            b'f' => 12,
            b'n' | b'\n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'v' => 11,
            b'\\' | b'\'' | b'"' => escape,
            b'0'..=b'9' => {
                let mut number = u16::from(escape - b'0');
                for _ in 0..2 {
                    let Some(digit) = bytes.next_if(u8::is_ascii_digit) else {
                        break;
                    };
                    number = number * 10 + u16::from(digit - b'0');
                }
                u8::try_from(number).map_err(|err| format!("invalid byte escape: {err}"))?
            }
            _ => {
                return Err(format!(
                    "unsupported string escape \\{}",
                    char::from(escape)
                ));
            }
        };
        out.push(decoded);
    }
    String::from_utf8(out)
        .map(Value::from)
        .map_err(|err| err.to_string())
}

pub(super) fn is_string(text: &str) -> bool {
    text.starts_with(['"', '\'']) || text.starts_with('[') && text.len() > 1
}
