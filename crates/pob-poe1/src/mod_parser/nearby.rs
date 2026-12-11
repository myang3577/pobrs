//! Rewrites explicit distances to the older `nearby` wording (`nearbyRewrites`).

/// The unit of a distance, after the number.
const UNITS: [&str; 2] = [" metres", " metre"];

/// Splits `text` after a distance such as `6 metres`.
fn strip_distance(text: &str) -> Option<&str> {
    let end = text
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .filter(|&end| end > 0)?;
    UNITS.iter().find_map(|unit| text[end..].strip_prefix(unit))
}

/// Rewrites `line` when it names a distance. `None` when it does not.
pub(super) fn rewrite(line: &str) -> Option<String> {
    let mut text = line.to_owned();
    let mut found = false;
    let mut from = 0;
    while let Some(at) = text[from..].find("within ").map(|at| from + at) {
        from = at + "within ".len();
        let Some(after) = strip_distance(&text[from..]) else {
            continue;
        };
        text = rewrite_at(&text[..at], after);
        found = true;
        from = 0;
    }
    found.then_some(text)
}

/// Rewrites one distance between the text `before` it and the text `after` it.
fn rewrite_at(before: &str, after: &str) -> String {
    if before == "enemy monsters "
        && let Some(rest) = after.strip_prefix(" have ")
    {
        return format!("nearby enemy monsters' {rest}");
    }
    let before = before.trim_end();
    if let Some(head) = before.strip_suffix(" enemies")
        && head.contains("while at least ")
        && head.ends_with(|c: char| c.is_ascii_digit())
    {
        return format!("{before} are nearby{after}");
    }
    let fixed = [
        (
            "while you have an ally",
            "while you have at least 1 nearby ally",
        ),
        ("when you or allies", "when you or a nearby ally"),
    ];
    for (old, new) in fixed {
        if let Some(head) = before.strip_suffix(old) {
            return format!("{head}{new}{after}");
        }
    }
    if ["rare or unique enemy", "rare or unique enemies"]
        .iter()
        .any(|noun| before.ends_with(noun))
    {
        return format!("{before} nearby{after}");
    }
    if before.ends_with(" to enemies") && before.contains("applies ") {
        return format!("{before} near it{after}");
    }
    let head = before.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let noun = &before[head.len()..];
    format!("{head}nearby {noun}{after}")
}

#[cfg(test)]
mod tests {
    use super::rewrite;

    #[test]
    fn a_distance_becomes_nearby() {
        for (line, expected) in [
            (
                "enemies within 6 metres are blinded",
                "nearby enemies are blinded",
            ),
            (
                "enemy monsters within 1.5 metres have 5% less life",
                "nearby enemy monsters' 5% less life",
            ),
            (
                "10% more life while at least 5 enemies within 6 metres",
                "10% more life while at least 5 enemies are nearby",
            ),
            (
                "life while you have an ally within 3 metres",
                "life while you have at least 1 nearby ally",
            ),
            (
                "if a rare or unique enemy within 6 metres is",
                "if a rare or unique enemy nearby is",
            ),
            (
                "•enemies within 6 metres are blinded",
                "•nearby enemies are blinded",
            ),
            (
                "alliés within 6 metres have 10% increased damage",
                "alliénearby s have 10% increased damage",
            ),
        ] {
            assert_eq!(rewrite(line).as_deref(), Some(expected), "{line}");
        }
        assert_eq!(rewrite("within reach"), None);
    }
}
