//! Character classes and sets of Lua string patterns.

/// Matches `byte` with the class letter after `%`. Any other character is a literal.
#[must_use]
pub const fn in_class(byte: u8, class: u8) -> bool {
    let matched = match class.to_ascii_lowercase() {
        b'a' => byte.is_ascii_alphabetic(),
        b'd' => byte.is_ascii_digit(),
        b'l' => byte.is_ascii_lowercase(),
        b's' => byte.is_ascii_whitespace(),
        b'u' => byte.is_ascii_uppercase(),
        b'w' => byte.is_ascii_alphanumeric(),
        b'p' => byte.is_ascii_punctuation(),
        _ => return class == byte,
    };
    matched != class.is_ascii_uppercase()
}

/// Matches `byte` with the members of a set, without its brackets.
#[must_use]
pub fn in_set(byte: u8, set: &[u8]) -> bool {
    let (negated, mut members) = match set {
        [b'^', rest @ ..] => (true, rest),
        _ => (false, set),
    };
    let mut found = false;
    while let Some((&first, rest)) = members.split_first() {
        (found, members) = match (first, rest) {
            (b'%', [class, rest @ ..]) => (found || in_class(byte, *class), rest),
            (low, [b'-', high, rest @ ..]) => (found || (low..=*high).contains(&byte), rest),
            _ => (found || first == byte, rest),
        };
    }
    found != negated
}
