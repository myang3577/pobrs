//! The text that the game copies with the details of the modifiers: a header line above the lines
//! of each modifier, and the range of a roll after its value.

use super::range::parse_number;

/// The annotations of the lines below a header such as
/// `{ Fractured Suffix Modifier "of the Ice" (Tier: 2) — Elemental, Cold, Resistance }`, as
/// `{fractured}{suffix}{tags:elemental,cold,resistance}`. `None` when `line` is not a header.
pub(super) fn header_annotations(line: &str) -> Option<String> {
    let header = line
        .strip_prefix("{ ")?
        .trim_end_matches('}')
        .replace('—', "-");
    let mut parts = header.split(" - ").map(str::trim);
    let name = parts.next()?;
    if name.contains("Enhancement") {
        return Some("{enchant}".to_owned());
    }
    let words = name.rsplit_once("Modifier").map_or("", |(words, _)| words);
    let words = words.replace("Vaal Unique", "Mutated").to_lowercase();
    let mut annotations = String::new();
    for word in words.split_whitespace() {
        annotations.extend(["{", word, "}"]);
    }
    if let Some(tags) = parts.next() {
        let tags: Vec<String> = tags
            .split(',')
            .map(|tag| tag.trim().to_lowercase().replace(' ', "_"))
            .collect();
        let tags = tags.join(",");
        annotations.extend(["{tags:", &tags, "}"]);
    }
    Some(annotations)
}

/// Removes the range after each rolled value: `+30(30-33) to Spirit` gives `+30 to Spirit`. It also
/// removes the base after a fixed value, as in `10(10)`, and the ends of a range of names, as in
/// `Vorana(Medved-Olroth)`.
pub(super) fn keep_rolled_values(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, group)) = rest.split_once('(') {
        out.push_str(before);
        let Some((inner, after)) = group.split_once(')') else {
            rest = &rest[before.len()..];
            break;
        };
        if is_name_range(inner) {
            out.truncate(out.trim_end().len());
        } else if !(before.ends_with(|c: char| c.is_ascii_digit()) && is_roll(inner)) {
            out.push('(');
            out.push_str(inner);
            out.push(')');
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Whether `text` is a number or a range of two numbers.
fn is_roll(text: &str) -> bool {
    let bytes = text.as_bytes();
    let Some((_, end)) = parse_number(bytes, 0) else {
        return false;
    };
    end == bytes.len()
        || (bytes[end] == b'-'
            && parse_number(bytes, end + 1).is_some_and(|(_, end)| end == bytes.len()))
}

fn is_name_range(text: &str) -> bool {
    text.contains('-') && !text.contains(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::{header_annotations, keep_rolled_values};

    #[test]
    fn a_header_gives_the_flags_and_the_tags_of_its_lines() {
        for (header, annotations) in [
            ("{ Unique Modifier }", "{unique}"),
            (
                "{ Implicit Modifier — Elemental, Cold, Resistance }",
                "{implicit}{tags:elemental,cold,resistance}",
            ),
            (
                "{ Fractured Suffix Modifier \"of the Ice\" (Tier: 2) — Cold }",
                "{fractured}{suffix}{tags:cold}",
            ),
            (
                "{ Prefix Modifier \"Hale\" (Tier: 1) — Life  — 20% Increased }",
                "{prefix}{tags:life}",
            ),
            ("{ Vaal Unique Modifier — Life }", "{mutated}{tags:life}"),
            ("{ Enhancement }", "{enchant}"),
        ] {
            assert_eq!(
                header_annotations(header).as_deref(),
                Some(annotations),
                "{header}"
            );
        }
        assert_eq!(header_annotations("{fractured}+5 to Strength"), None);
    }

    #[test]
    fn a_roll_keeps_only_its_value() {
        for (line, kept) in [
            ("+30(30-33) to Spirit", "+30 to Spirit"),
            (
                "Adds 5(1-5) to 82(62-89) Lightning Damage",
                "Adds 5 to 82 Lightning Damage",
            ),
            ("0.35(0.3-0.5)% of Damage", "0.35% of Damage"),
            (
                "-12(-15--10)% to Fire Resistance",
                "-12% to Fire Resistance",
            ),
            ("+10(10) to Strength", "+10 to Strength"),
            (
                "Remembrancing 4000(100-8000) deeds by the line of Vorana(Medved-Olroth)",
                "Remembrancing 4000 deeds by the line of Vorana",
            ),
            ("+(20-30) to Dexterity", "+(20-30) to Dexterity"),
            ("16 (augmented) (x", "16 (augmented) (x"),
        ] {
            assert_eq!(keep_rolled_values(line), kept);
        }
    }
}
