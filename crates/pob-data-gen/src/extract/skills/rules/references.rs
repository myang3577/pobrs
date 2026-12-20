//! Checks global names before the generated Lua can turn a typo into a nil value.

use std::collections::BTreeSet;
use std::path::Path;

use super::GlobalTables;

pub(in crate::extract::skills) fn validate_references(
    path: &Path,
    generated: &str,
    globals: &GlobalTables,
    skill_ids: &mut BTreeSet<String>,
) -> Result<(), String> {
    let mut tokens = Tokens(generated);
    let mut skill = "<before first skill>";
    while let Some(reference) = tokens.next() {
        if reference == "skills"
            && let Some(id) = skill_definition(Tokens(tokens.0))
        {
            skill = id;
            if !skill_ids.insert(id.to_owned()) {
                return Err(format!("{}: duplicate skill id {id:?}", path.display()));
            }
        }
        if !matches!(reference, "SkillType" | "ModFlag" | "KeywordFlag") {
            continue;
        }
        let member = match tokens.next() {
            Some(".") => tokens.next(),
            Some("[") => {
                let name = tokens.next().and_then(unquote);
                name.filter(|_| tokens.next() == Some("]"))
            }
            _ => None,
        };
        if member.is_some_and(|name| globals.contains(reference, name)) {
            continue;
        }
        let problem = member.map_or_else(
            || format!("expected a named member of {reference}"),
            |name| format!("unknown {reference}.{name}"),
        );
        return Err(format!("{}: skill {skill}: {problem}", path.display()));
    }
    Ok(())
}

fn skill_definition(mut tokens: Tokens<'_>) -> Option<&str> {
    if tokens.next()? != "[" {
        return None;
    }
    let id = unquote(tokens.next()?)?;
    (tokens.next()? == "]" && tokens.next()? == "=" && tokens.next()? == "{").then_some(id)
}

fn unquote(token: &str) -> Option<&str> {
    let quote = token.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    token.strip_prefix(quote)?.strip_suffix(quote)
}

struct Tokens<'a>(&'a str);

impl<'a> Tokens<'a> {
    fn next(&mut self) -> Option<&'a str> {
        let mut text = self.0.trim_start();
        while let Some(comment) = text.strip_prefix("--") {
            text = match long_bracket_len(comment) {
                Some(len) => &comment[len..],
                None => comment.split_once('\n').map_or("", |(_, rest)| rest),
            };
            text = text.trim_start();
        }
        let first = text.chars().next()?;
        let len = match first {
            '\'' | '"' => quoted_len(text, first),
            '[' => long_bracket_len(text).unwrap_or(1),
            ch if ch.is_ascii_alphanumeric() || ch == '_' => text
                .bytes()
                .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                .count(),
            _ => first.len_utf8(),
        };
        let (token, rest) = text.split_at(len);
        self.0 = rest;
        Some(token)
    }
}

fn quoted_len(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (index, ch) in text.char_indices().skip(1) {
        if ch == quote && !escaped {
            return index + 1;
        }
        escaped = ch == '\\' && !escaped;
    }
    text.len()
}

fn long_bracket_len(text: &str) -> Option<usize> {
    let start = text.strip_prefix('[')?;
    let equals = start.bytes().take_while(|byte| *byte == b'=').count();
    let body = start[equals..].strip_prefix('[')?;
    let close = format!("]{}]", &start[..equals]);
    Some(
        body.find(&close)
            .map_or(text.len(), |index| equals + 2 + index + close.len()),
    )
}
