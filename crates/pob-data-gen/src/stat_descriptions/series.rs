//! Varying stat descriptions across gem levels: one column title with `#` for the changing
//! numbers, and one formatted cell per level.

use std::collections::BTreeMap;

use pob_format::localize_number;

use super::{
    DescribeOptions, Found, StatDescription, StatDescriptionVariant, StatDescriptions, StatValue,
    matched_variant, text, transformed_values,
};

/// One varying stat description across a sequence of levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatSeries {
    /// Column title from the description template with varying values replaced by `#`.
    pub header: String,
    /// Formatted value at each level, or `None` when the description does not apply.
    pub values: Vec<Option<String>>,
}

/// A piece of a description template line.
#[derive(Debug, Clone)]
enum Token {
    Literal(String),
    Single {
        index: usize,
        signed: bool,
        percent: bool,
    },
    Range {
        low: usize,
        high: usize,
        percent: bool,
    },
}

impl StatDescriptions {
    /// Describes the stats that change across `levels` in `scope`, in the same display order as
    /// [`Self::describe`]. Stats whose description is the same at every level are omitted.
    pub fn describe_series(
        &self,
        levels: &[BTreeMap<String, f64>],
        scope: &str,
        options: DescribeOptions,
        transform: impl Fn(&str, &mut StatValue),
    ) -> Vec<StatSeries> {
        let list = self.scope_list(scope);
        let mut found: BTreeMap<&str, Found<'_>> = BTreeMap::new();
        for stats in levels {
            Self::collect_found(&list, stats, &mut found);
        }
        Self::sort_found(found)
            .into_iter()
            .flat_map(|found| describe_one_series(found.description, levels, options, &transform))
            .collect()
    }
}

/// Per-level evaluation of one description against `levels`.
struct LevelEval<'a> {
    numbers: Vec<f64>,
    variant: &'a StatDescriptionVariant,
    rendered: Vec<String>,
}

/// Evaluates `description` across `levels` and emits one [`StatSeries`] per varying clause.
fn describe_one_series(
    description: &StatDescription,
    levels: &[BTreeMap<String, f64>],
    options: DescribeOptions,
    transform: &impl Fn(&str, &mut StatValue),
) -> Vec<StatSeries> {
    let evals: Vec<Option<LevelEval<'_>>> = levels
        .iter()
        .map(|stats| eval_level(description, stats, options, transform))
        .collect();
    let first_rendered = evals.first().map(|eval| eval.as_ref().map(|e| &e.rendered));
    let is_constant = evals
        .iter()
        .all(|eval| eval.as_ref().map(|e| &e.rendered) == first_rendered.flatten());
    if is_constant {
        return Vec::new();
    }
    let Some(canonical) = pick_canonical(&evals) else {
        return Vec::new();
    };
    let canonical_values: Vec<Option<Vec<StatValue>>> = evals
        .iter()
        .map(|eval| {
            eval.as_ref()
                .map(|e| transformed_values(canonical, &e.numbers, transform))
        })
        .collect();
    build_series(&canonical.text, &canonical_values, &evals)
}

fn eval_level<'a>(
    description: &'a StatDescription,
    stats: &BTreeMap<String, f64>,
    options: DescribeOptions,
    transform: &impl Fn(&str, &mut StatValue),
) -> Option<LevelEval<'a>> {
    let any_active = description
        .stats
        .iter()
        .any(|name| stats.get(name).is_some_and(|value| *value != 0.0));
    if !any_active {
        return None;
    }
    let numbers: Vec<f64> = description
        .stats
        .iter()
        .map(|name| stats.get(name).copied().unwrap_or(0.0))
        .collect();
    let variant = matched_variant(description, &numbers, options)?;
    let values = transformed_values(variant, &numbers, transform);
    let rendered = text::lines(&variant.text, &values);
    Some(LevelEval {
        numbers,
        variant,
        rendered,
    })
}

/// Picks the variant whose template best represents all levels: most placeholders (so plural
/// templates beat literal singulars like "Fires 1 Projectile"), preferring non-negated variants
/// when a stat crosses zero (e.g. `more` over `less`), breaking ties by the highest active level.
fn pick_canonical<'a>(evals: &[Option<LevelEval<'a>>]) -> Option<&'a StatDescriptionVariant> {
    evals
        .iter()
        .enumerate()
        .filter_map(|(level, eval)| Some((level, eval.as_ref()?.variant)))
        .max_by_key(|(level, variant)| {
            let placeholders = count_placeholders(&variant.text);
            let negated = variant.transforms.iter().any(|t| t.name == "negate");
            (placeholders, !negated, *level)
        })
        .map(|(_, variant)| variant)
}

fn count_placeholders(template: &str) -> usize {
    let mut count = 0;
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        rest = &rest[start..];
        if let Some((_, _, len)) = text::placeholder(rest) {
            count += 1;
            rest = &rest[len..];
        } else {
            rest = &rest[1..];
        }
    }
    count
}

fn build_series(
    template: &str,
    values: &[Option<Vec<StatValue>>],
    evals: &[Option<LevelEval<'_>>],
) -> Vec<StatSeries> {
    let clauses = split_clauses(template);
    let parsed: Vec<Vec<Token>> = clauses.iter().map(|clause| parse_tokens(clause)).collect();
    let varying: Vec<bool> = parsed
        .iter()
        .map(|tokens| clause_varies(tokens, values))
        .collect();
    let varying_count = varying.iter().filter(|is| **is).count();
    let token_lists: Vec<Vec<Token>> = if varying_count >= 2 {
        parsed
            .into_iter()
            .zip(varying)
            .filter_map(|(tokens, is_var)| is_var.then_some(tokens))
            .collect()
    } else if varying_count == 1 {
        let joined = join_single_varying(clauses, &parsed, &varying);
        vec![parse_tokens(&joined)]
    } else {
        return fallback_text_series(evals);
    };
    token_lists
        .into_iter()
        .filter_map(|tokens| series_from_tokens(&tokens, values))
        .collect()
}

/// Splits `template` on line breaks, rejoining lines that continue the previous sentence.
fn split_clauses(template: &str) -> Vec<String> {
    let mut clauses: Vec<String> = Vec::new();
    for part in template.split("\\n") {
        for raw in part.split('\n') {
            if raw.trim().is_empty() {
                continue;
            }
            let is_continuation = raw.starts_with(char::is_whitespace)
                || raw.starts_with(|ch: char| ch.is_ascii_lowercase())
                || clauses.last().is_some_and(|prev| prev.ends_with(','));
            if is_continuation && let Some(prev) = clauses.last_mut() {
                prev.push(' ');
                prev.push_str(raw.trim());
            } else {
                clauses.push(raw.trim().to_owned());
            }
        }
    }
    clauses
}

/// Keeps the varying clause together with any placeholder-free wrapped text, dropping independent
/// lines that carry their own constant placeholders.
fn join_single_varying(clauses: Vec<String>, parsed: &[Vec<Token>], varying: &[bool]) -> String {
    let kept: Vec<String> = clauses
        .into_iter()
        .enumerate()
        .filter(|(index, _)| varying[*index] || !has_placeholder(&parsed[*index]))
        .map(|(_, clause)| clause)
        .collect();
    kept.join(" ")
}

fn has_placeholder(tokens: &[Token]) -> bool {
    tokens
        .iter()
        .any(|token| !matches!(token, Token::Literal(_)))
}

fn clause_varies(tokens: &[Token], values: &[Option<Vec<StatValue>>]) -> bool {
    tokens.iter().any(|token| match *token {
        Token::Literal(_) => false,
        Token::Single { index, .. } => index_varies(index, values),
        Token::Range { low, high, .. } => index_varies(low, values) || index_varies(high, values),
    })
}

fn index_varies(index: usize, values: &[Option<Vec<StatValue>>]) -> bool {
    let mut active = values
        .iter()
        .filter_map(|row| row.as_ref()?.get(index))
        .map(|value| format_localized(value, false));
    let Some(first) = active.next() else {
        return false;
    };
    active.any(|next| next != first)
}

fn index_crosses_zero(index: usize, values: &[Option<Vec<StatValue>>]) -> bool {
    let mut has_neg = false;
    let mut has_pos = false;
    for value in values.iter().filter_map(|row| row.as_ref()?.get(index)) {
        if let Some(number) = value.number() {
            if number < 0.0 {
                has_neg = true;
            } else if number > 0.0 {
                has_pos = true;
            }
        }
    }
    has_neg && has_pos
}

/// Consumes an immediately following literal percent marker (`%%` or `%`) from `rest`.
fn take_percent(rest: &str) -> (bool, &str) {
    if let Some(after) = rest.strip_prefix("%%") {
        (true, after)
    } else if let Some(after) = rest.strip_prefix('%') {
        (true, after)
    } else {
        (false, rest)
    }
}

fn parse_tokens(clause: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut literal = String::new();
    let mut rest = clause;
    while let Some(start) = rest.find(['{', '%']) {
        literal.push_str(&rest[..start]);
        rest = &rest[start..];
        if let Some(after) = strip_percent(rest) {
            literal.push('%');
            rest = after;
            continue;
        }
        if let Some((token, next_rest)) = take_placeholder_token(rest) {
            if !literal.is_empty() {
                tokens.push(Token::Literal(std::mem::take(&mut literal)));
            }
            tokens.push(token);
            rest = next_rest;
        } else {
            literal.push('{');
            rest = &rest[1..];
        }
    }
    literal.push_str(rest);
    if !literal.is_empty() {
        tokens.push(Token::Literal(literal));
    }
    tokens
}

fn strip_percent(rest: &str) -> Option<&str> {
    rest.strip_prefix("%%").or_else(|| rest.strip_prefix('%'))
}

fn take_placeholder_token(rest: &str) -> Option<(Token, &str)> {
    let (index, signed, len) = text::placeholder(rest)?;
    let after_first = &rest[len..];
    if let Some(range) = try_parse_range(index, signed, after_first) {
        return Some(range);
    }
    let (percent, next_rest) = take_percent(after_first);
    let token = Token::Single {
        index,
        signed,
        percent,
    };
    Some((token, next_rest))
}

/// Recognizes `{low} to {high}` (and `{low}% to {high}%`) as one range token.
fn try_parse_range(low: usize, signed: bool, after_first: &str) -> Option<(Token, &str)> {
    if signed {
        return None;
    }
    let (first_percent, after_percent) = take_percent(after_first);
    let after_to = after_percent.strip_prefix(" to ")?;
    let (high, high_signed, high_len) = text::placeholder(after_to)?;
    if high_signed || high == low {
        return None;
    }
    let (second_percent, rest) = take_percent(&after_to[high_len..]);
    if first_percent != second_percent {
        return None;
    }
    Some((
        Token::Range {
            low,
            high,
            percent: second_percent,
        },
        rest,
    ))
}

fn series_from_tokens(tokens: &[Token], values: &[Option<Vec<StatValue>>]) -> Option<StatSeries> {
    let mut header = String::new();
    let mut varying_tokens: Vec<&Token> = Vec::new();
    for token in tokens {
        if append_token_header(token, values, &mut header) {
            varying_tokens.push(token);
        }
    }
    let cells: Vec<Option<String>> = values
        .iter()
        .map(|row| format_row_cells(row.as_deref()?, &varying_tokens, values))
        .collect();
    let first = cells.first();
    if cells.iter().all(|cell| Some(cell) == first) {
        return None;
    }
    Some(StatSeries {
        header,
        values: cells,
    })
}

/// Appends the header text for `token` and returns `true` when the token varies across levels.
fn append_token_header(
    token: &Token,
    values: &[Option<Vec<StatValue>>],
    header: &mut String,
) -> bool {
    match *token {
        Token::Literal(ref text) => {
            header.push_str(text);
            false
        }
        Token::Single {
            index,
            signed,
            percent,
        } => append_single_header(index, signed, percent, values, header),
        Token::Range { low, high, percent } => {
            append_range_header(low, high, percent, values, header)
        }
    }
}

fn append_single_header(
    index: usize,
    signed: bool,
    percent: bool,
    values: &[Option<Vec<StatValue>>],
    header: &mut String,
) -> bool {
    let varies = index_varies(index, values);
    if varies {
        header.push_str(if signed { "+#" } else { "#" });
    } else if let Some(val) = first_value(index, values) {
        header.push_str(&format_localized(val, signed));
    } else {
        return false;
    }
    if percent {
        header.push('%');
    }
    varies
}

fn append_range_header(
    low: usize,
    high: usize,
    percent: bool,
    values: &[Option<Vec<StatValue>>],
    header: &mut String,
) -> bool {
    let varies = index_varies(low, values) || index_varies(high, values);
    if varies {
        header.push('#');
    } else if let (Some(a), Some(b)) = (first_value(low, values), first_value(high, values)) {
        header.push_str(&format_localized(a, false));
        header.push_str(" to ");
        header.push_str(&format_localized(b, false));
    } else {
        return false;
    }
    if percent {
        header.push('%');
    }
    varies
}

fn format_row_cells(
    row: &[StatValue],
    varying_tokens: &[&Token],
    all: &[Option<Vec<StatValue>>],
) -> Option<String> {
    let parts: Vec<String> = varying_tokens
        .iter()
        .filter_map(|token| format_cell_token(token, row, all))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" / "))
}

fn format_cell_token(
    token: &Token,
    row: &[StatValue],
    all: &[Option<Vec<StatValue>>],
) -> Option<String> {
    match *token {
        Token::Literal(_) => None,
        Token::Single {
            index,
            signed,
            percent,
        } => {
            let val = row.get(index)?;
            let show_sign = signed || index_crosses_zero(index, all);
            let mut text = format_localized(val, show_sign);
            if percent {
                text.push('%');
            }
            Some(text)
        }
        Token::Range { low, high, percent } => {
            let a = format_localized(row.get(low)?, false);
            let b = format_localized(row.get(high)?, false);
            let unit = if percent { "%" } else { "" };
            Some(format!("{a}\u{2013}{b}{unit}"))
        }
    }
}

fn first_value(index: usize, values: &[Option<Vec<StatValue>>]) -> Option<&StatValue> {
    values.iter().find_map(|row| row.as_ref()?.get(index))
}

fn format_localized(value: &StatValue, signed: bool) -> String {
    match value {
        StatValue::Text(text) => text.clone(),
        StatValue::Number(..) => localize_number(&text::format_value(value, signed)),
    }
}

/// Handles a varying description whose canonical variant has no placeholders (for example, an
/// effect that only appears at higher levels).
fn fallback_text_series(evals: &[Option<LevelEval<'_>>]) -> Vec<StatSeries> {
    let texts: Vec<Option<String>> = evals
        .iter()
        .map(|eval| eval.as_ref().map(|e| e.rendered.join(" ")))
        .collect();
    let distinct: Vec<&str> =
        texts
            .iter()
            .filter_map(|text| text.as_deref())
            .fold(Vec::new(), |mut acc, text| {
                if !acc.contains(&text) {
                    acc.push(text);
                }
                acc
            });
    if distinct.len() == 1 && texts.iter().any(Option::is_none) {
        let header = distinct[0].to_owned();
        let values = texts
            .into_iter()
            .map(|text| text.map(|_| "Yes".to_owned()))
            .collect();
        vec![StatSeries { header, values }]
    } else if distinct.len() > 1 {
        vec![StatSeries {
            header: "Effect".to_owned(),
            values: texts,
        }]
    } else {
        Vec::new()
    }
}
