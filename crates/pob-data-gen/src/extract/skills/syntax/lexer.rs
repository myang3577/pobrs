//! Tokenizes template statements and preserves the source line of each token.

#[derive(Clone, Copy)]
pub(super) struct Token<'a> {
    pub(super) text: &'a str,
    pub(super) line: usize,
}

pub(super) fn tokenize(text: &str, start_line: usize) -> Result<Vec<Token<'_>>, String> {
    let mut rest = text;
    let mut line = start_line;
    let mut tokens = Vec::new();
    while !rest.is_empty() {
        let trimmed = rest.trim_start();
        line += newline_count(&rest[..rest.len() - trimmed.len()]);
        rest = trimmed;
        if rest.is_empty() {
            break;
        }
        let (length, comment) = if let Some(body) = rest.strip_prefix("--") {
            (
                2 + long_bracket(body, line)?.unwrap_or_else(|| line_len(body)),
                true,
            )
        } else {
            let before = &text[..text.len() - rest.len()];
            let at_margin = before
                .rsplit('\n')
                .next()
                .is_some_and(|prefix| prefix.trim().is_empty());
            (token_len(rest, line, at_margin)?, false)
        };
        let (text, tail) = rest.split_at(length);
        if !comment {
            tokens.push(Token { text, line });
        }
        line += newline_count(text);
        rest = tail;
    }
    tokens.push(Token { text: "", line });
    Ok(tokens)
}

fn token_len(text: &str, line: usize, at_margin: bool) -> Result<usize, String> {
    let first = text.chars().next().ok_or("expected a token")?;
    match first {
        '\'' | '"' => {
            quoted_len(text, first).ok_or_else(|| format!("line {line}: unterminated string"))
        }
        '[' => Ok(long_bracket(text, line)?.unwrap_or(1)),
        '#' if at_margin && text.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) => {
            Ok(line_len(text))
        }
        ch if ch.is_ascii_alphabetic() || ch == '_' => Ok(text
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count()),
        ch if ch.is_ascii_digit()
            || ch == '.' && text.as_bytes().get(1).is_some_and(u8::is_ascii_digit) =>
        {
            Ok(number_len(text))
        }
        ch => Ok(ch.len_utf8()),
    }
}

fn number_len(text: &str) -> usize {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return 2 + hex.bytes().take_while(u8::is_ascii_hexdigit).count();
    }
    let mut end = text
        .bytes()
        .take_while(|byte| byte.is_ascii_digit() || *byte == b'.')
        .count();
    if matches!(text.as_bytes().get(end), Some(b'e' | b'E')) {
        end += 1;
        end += usize::from(matches!(text.as_bytes().get(end), Some(b'+' | b'-')));
        end += text[end..].bytes().take_while(u8::is_ascii_digit).count();
    }
    end
}

fn newline_count(text: &str) -> usize {
    text.bytes().filter(|&byte| byte == b'\n').count()
}

fn line_len(text: &str) -> usize {
    text.find('\n').unwrap_or(text.len())
}

fn quoted_len(text: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (index, ch) in text.char_indices().skip(1) {
        if ch == quote && !escaped {
            return Some(index + 1);
        }
        escaped = ch == '\\' && !escaped;
    }
    None
}

fn long_bracket(text: &str, line: usize) -> Result<Option<usize>, String> {
    let Some(start) = text.strip_prefix('[') else {
        return Ok(None);
    };
    let equals = start.bytes().take_while(|&byte| byte == b'=').count();
    let Some(body) = start[equals..].strip_prefix('[') else {
        return Ok(None);
    };
    let close = format!("]{}]", &start[..equals]);
    body.find(&close)
        .map(|index| Some(equals + 2 + index + close.len()))
        .ok_or_else(|| format!("line {line}: unterminated long bracket"))
}
