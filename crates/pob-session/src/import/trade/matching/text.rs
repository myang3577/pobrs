//! The text of a mod line and of a trade stat, with `#` for each number.

/// A number of a text, or `None` for the `#` of a trade stat.
pub(super) type Number = Option<f64>;

/// `text` in lower case with `#` for each number and one space between words: the sign of a
/// number goes, and the numbers.
pub(in crate::import::trade) fn pattern(text: &str) -> (String, Vec<Number>) {
    let text = text.to_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut values = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            values.push(Some(read_number(&mut chars)));
            out.push('#');
            continue;
        }
        chars.next();
        match (c, chars.peek()) {
            ('+' | '-', Some('#')) => {}
            ('+' | '-', Some(next)) if next.is_ascii_digit() => {
                let number = read_number(&mut chars);
                values.push(Some(if c == '-' { -number } else { number }));
                out.push('#');
            }
            ('#', _) => {
                values.push(None);
                out.push('#');
            }
            _ if c.is_whitespace() => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            _ => out.push(c),
        }
    }
    (out.trim().to_owned(), values)
}

fn read_digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut digits = String::new();
    while let Some(&c) = chars.peek() {
        let decimal = c == '.' && !digits.contains('.');
        if c.is_ascii_digit() || decimal {
            digits.push(c);
            chars.next();
        } else {
            break;
        }
    }
    digits.trim_end_matches('.').to_owned()
}

fn read_number(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> f64 {
    read_digits(chars).parse().unwrap_or_default()
}

/// The value of a line with the numbers `values`: the middle of a `# to #` range, else the first
/// number that `stat`, the numbers of the trade stat, does not fix.
pub(super) fn line_value(pattern: &str, stat: &[Number], values: &[Number]) -> Option<f64> {
    let open = |index: usize| {
        let fixed = stat.get(index).copied().flatten();
        values
            .get(index)
            .copied()
            .flatten()
            .filter(|_| fixed.is_none())
    };
    if let Some(at) = pattern.find("# to #") {
        let index = pattern[..at].matches('#').count();
        if let (Some(low), Some(high)) = (open(index), open(index + 1)) {
            return Some(f64::midpoint(low, high));
        }
    }
    (0..values.len()).find_map(open)
}

/// Whether the numbers `values` of a line have each fixed number of the trade stat `stat`, such
/// as the 10 of `#% increased Damage per 10 Strength`.
pub(super) fn has_fixed_numbers(stat: &[Number], values: &[Number]) -> bool {
    stat.iter()
        .zip(values)
        .all(|(fixed, value)| match (fixed, value) {
            (Some(fixed), Some(value)) => fixed.total_cmp(value).is_eq(),
            _ => true,
        })
}

/// `text` of a trade stat without the note at its end that tells equal texts apart, such as
/// ` (Local)` or ` (Shields)`. The game does not write it.
pub(super) fn without_note(text: &str) -> &str {
    let note = text
        .strip_suffix(')')
        .and_then(|text| text.rsplit_once(" ("));
    match note {
        Some((text, note))
            if note.starts_with(|c: char| c.is_ascii_uppercase())
                && !note.contains(|c: char| c == '#' || c.is_ascii_digit()) =>
        {
            text
        }
        _ => text,
    }
}

/// The pattern that items have for the pattern `key` of a trade stat when they differ in a way that
/// the data of the game does not tell.
pub(super) fn item_pattern(key: &str) -> Option<String> {
    // An item of a build does not have the last word with its mod.
    if let Some(mod_text) = key.strip_suffix(" passage") {
        return Some(mod_text.to_owned());
    }
    // An item says that the skill is a skill.
    key.starts_with("grants level # ")
        .then(|| format!("{key} skill"))
}

#[cfg(test)]
mod tests {
    use super::{pattern, without_note};

    #[test]
    fn patterns_drop_signs_and_keep_values() {
        assert_eq!(
            pattern("+93 to maximum Life"),
            ("# to maximum life".to_owned(), vec![Some(93.0)])
        );
        assert_eq!(
            pattern("Adds 5 to 10.5 Physical Damage"),
            (
                "adds # to # physical damage".to_owned(),
                vec![Some(5.0), Some(10.5)]
            )
        );
        assert_eq!(
            pattern("+#% to Fire Resistance"),
            ("#% to fire resistance".to_owned(), vec![None])
        );
        assert_eq!(pattern("-5% to Cold Resistance").1, vec![Some(-5.0)]);
        assert_eq!(
            pattern(" Adds a Mirror \nto a Map").0,
            "adds a mirror to a map"
        );
    }

    #[test]
    fn notes_of_the_site_are_not_a_part_of_the_text() {
        for (text, expected) in [
            ("+# to Armour (Local)", "+# to Armour"),
            ("+#% Chance to Block (Shields)", "+#% Chance to Block"),
            (
                "#% increased Maps (Tier 14+)",
                "#% increased Maps (Tier 14+)",
            ),
            (
                "Steal a Modifier (# remaining)",
                "Steal a Modifier (# remaining)",
            ),
        ] {
            assert_eq!(without_note(text), expected);
        }
    }
}
