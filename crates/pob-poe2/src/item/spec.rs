//! `Name: value` spec lines of item text.

/// Splits a spec line into name and value (`parseItemSpec` upstream).
///
/// The name holds letters, spaces, and parentheses. `Requires Level 5` splits as
/// `("Requires Level", "5")`.
#[must_use]
pub fn parse_spec(line: &str) -> Option<(&str, &str)> {
    if let Some((name, value)) = line.split_once(':')
        && !value.trim().is_empty()
        && ["Has Alt Variant", "Alt Variant", "Selected Alt Variant"]
            .iter()
            .any(|prefix| {
                name.strip_prefix(prefix)
                    .is_some_and(|suffix| matches!(suffix, "" | " 2" | " 3" | " 4" | " 5"))
            })
    {
        return Some((name, value.trim()));
    }
    let is_name_char = |c: char| c.is_ascii_alphabetic() || matches!(c, ' ' | '(' | ')');
    if let Some((name, value)) = line.split_once(": ")
        && !name.is_empty()
        && name.chars().all(|c| is_name_char(c) || c == ':')
        && !name.trim_end_matches(':').contains(':')
        && !value.is_empty()
    {
        // `Class:: Witch` is a legacy spelling of `Requires Class`.
        let name = name.trim_end_matches(':');
        return Some((
            if name == "Class" {
                "Requires Class"
            } else {
                name
            },
            value,
        ));
    }
    let rest = line.strip_prefix("Requires ")?;
    let (word, value) = rest.split_once(' ')?;
    (!word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic()) && !value.is_empty())
        .then(|| line.split_at("Requires ".len() + word.len()))
        .map(|(name, value)| (name, value.trim_start()))
}

/// Parses the leading number of a value, such as `+20% (augmented)` (`specToNumber` upstream).
#[must_use]
pub fn spec_number(value: &str) -> Option<f64> {
    let value = value.trim_start_matches('+');
    let end = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(value.len());
    value.get(..end)?.parse().ok()
}

/// Parses every `min-max` pair of a damage value such as `10-20 (augmented), 5-9`.
#[must_use]
pub fn spec_damage_pairs(value: &str) -> Vec<(f64, f64)> {
    value
        .split(',')
        .filter_map(|part| {
            let (min, rest) = part.trim().split_once('-')?;
            Some((spec_number(min)?, spec_number(rest)?))
        })
        .collect()
}
