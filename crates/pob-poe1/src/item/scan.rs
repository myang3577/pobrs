//! Small scanners for the Lua patterns that `ItemTools.lua` and `Item.lua` use on mod text.

/// Returns the end of a number matching `%-?%d+%.?%d*` that starts at byte `i`.
pub(super) fn scan_number(s: &str, i: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut j = i;
    if bytes.get(j) == Some(&b'-') {
        j += 1;
    }
    let digits_start = j;
    while bytes.get(j).is_some_and(u8::is_ascii_digit) {
        j += 1;
    }
    if j == digits_start {
        return None;
    }
    if bytes.get(j) == Some(&b'.') {
        j += 1;
        while bytes.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
    }
    Some(j)
}

/// A `(min-max)` token with its optional leading `+` sign.
pub(super) struct RangeToken<'a> {
    /// Byte index just after the closing parenthesis.
    pub(super) end: usize,
    /// Leading sign text: `"+"` or empty.
    pub(super) plus: &'a str,
    /// Minimum text.
    pub(super) min: &'a str,
    /// Maximum text.
    pub(super) max: &'a str,
}

/// Matches `(%+?)%((%-?%d+%.?%d*)%-(%-?%d+%.?%d*)%)` at byte `i`.
pub(super) fn scan_range_token(s: &str, i: usize) -> Option<RangeToken<'_>> {
    let bytes = s.as_bytes();
    let (plus_len, open) = match bytes.get(i)? {
        b'+' => (1, i + 1),
        b'(' => (0, i),
        _ => return None,
    };
    if bytes.get(open) != Some(&b'(') {
        return None;
    }
    let min_start = open + 1;
    let min_end = scan_number(s, min_start)?;
    if bytes.get(min_end) != Some(&b'-') {
        return None;
    }
    let max_start = min_end + 1;
    let max_end = scan_number(s, max_start)?;
    if bytes.get(max_end) != Some(&b')') {
        return None;
    }
    Some(RangeToken {
        end: max_end + 1,
        plus: &s[i..i + plus_len],
        min: &s[min_start..min_end],
        max: &s[max_start..max_end],
    })
}

/// Replaces every `(min-max)` token with the result of `f`. `f` receives the token and the
/// zero-based index of the token.
pub(super) fn replace_ranges(
    s: &str,
    mut f: impl FnMut(&RangeToken<'_>, usize) -> String,
) -> String {
    let mut index = 0;
    rewrite_with(
        s,
        |b| matches!(b, b'+' | b'('),
        |s, i, out| {
            let token = scan_range_token(s, i)?;
            out.push_str(&f(&token, index));
            index += 1;
            Some(token.end)
        },
    )
}

/// A `value(min-max)` token (`(%-?%d+%.?%d*)%((%-?%d+%.?%d*%-%-?%d+%.?%d*)%)`).
pub(super) struct ValueRangeToken<'a> {
    /// Byte index of the first character of the value.
    pub(super) start: usize,
    /// Byte index just after the closing parenthesis.
    pub(super) end: usize,
    /// Rolled value text.
    pub(super) value: &'a str,
    /// Minimum text.
    pub(super) min: &'a str,
    /// Maximum text.
    pub(super) max: &'a str,
}

/// Matches a `value(min-max)` token at byte `i`.
pub(super) fn scan_value_range(s: &str, i: usize) -> Option<ValueRangeToken<'_>> {
    let bytes = s.as_bytes();
    let value_end = scan_number(s, i)?;
    if bytes.get(value_end) != Some(&b'(') {
        return None;
    }
    let min_end = scan_number(s, value_end + 1)?;
    if bytes.get(min_end) != Some(&b'-') {
        return None;
    }
    let max_end = scan_number(s, min_end + 1)?;
    if bytes.get(max_end) != Some(&b')') {
        return None;
    }
    Some(ValueRangeToken {
        start: i,
        end: max_end + 1,
        value: &s[i..value_end],
        min: &s[value_end + 1..min_end],
        max: &s[min_end + 1..max_end],
    })
}

/// Finds all `value(min-max)` tokens in order (`gmatch` semantics).
pub(super) fn find_value_ranges(s: &str) -> Vec<ValueRangeToken<'_>> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while let Some(offset) = s.as_bytes()[i..].iter().position(|&b| starts_number(b)) {
        i += offset;
        if let Some(token) = scan_value_range(s, i) {
            i = token.end;
            tokens.push(token);
        } else {
            i += 1;
        }
    }
    tokens
}

/// Returns true for the bytes that can start a number (see [`scan_number`]).
pub(super) fn starts_number(b: u8) -> bool {
    b == b'-' || b.is_ascii_digit()
}

/// Returns true when the text holds a `(min-max)` pair (`%((%-?%d+%.?%d*)%-(%-?%d+%.?%d*)%)`).
pub(super) fn has_range_pair(s: &str) -> bool {
    s.char_indices()
        .any(|(i, c)| c == '(' && scan_range_token(s, i).is_some())
}

/// Formats a number like Lua's `tostring` (`%.14g`) for ordinary magnitudes.
pub(super) fn lua_tostring(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if !value.is_finite() {
        return value.to_string();
    }
    // `exponent` is small, so the cast cannot truncate.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "exponent of a finite f64 is small"
    )]
    let exponent = value.abs().log10().floor() as i32;
    let decimals = usize::try_from((13 - exponent).clamp(0, 30)).unwrap_or(0);
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// Rounds half up to `dec` decimals (`round`).
pub(super) fn round(value: f64, dec: i32) -> f64 {
    let factor = 10_f64.powi(dec);
    (value * factor + 0.5).floor() / factor
}

/// Copies the character at byte `i` to `out` and moves `i` past it.
pub(super) fn push_next_char(s: &str, i: &mut usize, out: &mut String) {
    if let Some(c) = s[*i..].chars().next() {
        out.push(c);
        *i += c.len_utf8();
    }
}

/// Rebuilds `s`. At each byte that `starts` accepts, `f` may write replacement text to the output
/// and return the index to continue from. All other text is copied. `starts` must accept only
/// ASCII bytes, and `f` must not write when it returns `None`.
pub(super) fn rewrite_with(
    s: &str,
    starts: impl Fn(u8) -> bool,
    mut f: impl FnMut(&str, usize, &mut String) -> Option<usize>,
) -> String {
    let mut out = String::with_capacity(s.len());
    let mut copied = 0;
    let mut i = 0;
    while let Some(offset) = s.as_bytes()[i..].iter().position(|&b| starts(b)) {
        i += offset;
        // `f` can trim the output, so the text before the match must be there first.
        out.push_str(&s[copied..i]);
        copied = i;
        match f(s, i, &mut out) {
            Some(next) => {
                copied = next;
                i = next;
            }
            None => i += 1,
        }
    }
    out.push_str(&s[copied..]);
    out
}
