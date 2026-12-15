//! Parts of the modifier parser that are the same in both games.
//!
//! Each game has its own scan and tables. These parts hold no rules of one game.

pub mod forms;
pub mod lua_class;
pub mod modifiers;
pub mod tags;
pub mod words;

/// Removes `^7` and `^xRRGGBB` colour escapes (`StripEscapes`) and trims surrounding whitespace.
#[must_use]
pub fn strip_escapes(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(pos) = rest.find('^') {
        out.push_str(&rest[..pos]);
        let code = &rest[pos + 1..];
        let skip = match code.as_bytes() {
            [b'x', hex @ ..] if hex.len() >= 6 && hex[..6].iter().all(u8::is_ascii_hexdigit) => 7,
            [digit, ..] if digit.is_ascii_digit() => 1,
            _ => {
                out.push('^');
                0
            }
        };
        rest = &code[skip..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}
