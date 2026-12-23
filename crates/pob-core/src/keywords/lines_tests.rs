use super::line_key;
use super::lines::{LineKey, LineLink, LinkedLines, fill_placeholders};

/// Lines with the keyword 0 on the text between `<` and `>` of each of `lines`.
fn linked(lines: &[&str]) -> LinkedLines {
    let mut out = LinkedLines::default();
    for line in lines {
        let start = line.find('<').unwrap_or_default();
        let end = line.find('>').unwrap_or_default() - 1;
        let link = LineLink {
            range: start..end,
            keyword: 0,
        };
        out.insert(&line.replace(['<', '>'], ""), vec![link]);
    }
    out
}

/// The texts of the links in `text`.
fn found<'a>(lines: &LinkedLines, text: &'a str) -> Vec<&'a str> {
    lines
        .find(text)
        .into_iter()
        .map(|link| &text[link.range])
        .collect()
}

#[test]
fn a_key_has_one_mark_for_each_number_form() {
    for text in [
        "#% to Fire",
        "+#% to Fire",
        "5% to Fire",
        "-5% to fire",
        "1,234.5% to Fire",
        "+(10-20)% to Fire",
        "(-5--3)% to Fire",
        "(10\u{2013}20)% to Fire",
        "  7% to Fire ",
    ] {
        assert_eq!(LineKey::new(text).key, "#% to fire", "{text}");
    }
    assert_eq!(LineKey::new("lasts 5.").key, "lasts #.");
    assert_eq!(LineKey::new("(Hit) (5)").key, "(hit) (#)");
}

#[test]
fn a_client_line_with_any_numbers_has_its_links() {
    let lines = linked(&["+#% to <Fire Resistance> for # seconds"]);
    assert_eq!(
        found(&lines, "+(10-20)% to Fire Resistance for 4 seconds"),
        ["Fire Resistance"]
    );
    assert_eq!(
        found(&lines, " -5% to fire resistance for 1.5 seconds"),
        ["fire resistance"]
    );
}

#[test]
fn a_keyword_in_another_line_is_not_linked() {
    let lines = linked(&["Area contains a <Breach>"]);
    assert_eq!(found(&lines, "Grants Skill: Into the Breach"), [""; 0]);
    assert_eq!(found(&lines, "Area contains a Breach now"), [""; 0]);
}

#[test]
fn a_link_can_hold_a_number() {
    let lines = linked(&["Gain <# Rage> on Hit"]);
    assert_eq!(found(&lines, "Gain 15 Rage on Hit"), ["15 Rage"]);
}

#[test]
fn each_line_of_a_text_is_looked_up() {
    let lines = linked(&["#% chance to <Ignite>", "<Shock> nearby"]);
    assert_eq!(
        found(&lines, "5% chance to Ignite\nother\nShock nearby"),
        ["Ignite", "Shock"]
    );
}

#[test]
fn a_client_line_after_a_prefix_has_its_links() {
    let lines = linked(&["#% chance to <Ignite>"]);
    for text in [
        "Small Passive Skills in Radius also grant (1-2)% chance to Ignite",
        "Bonded: 12% chance to Ignite",
    ] {
        assert_eq!(found(&lines, text), ["Ignite"], "{text}");
    }
}

#[test]
fn the_bullet_of_a_client_line_is_not_part_of_its_key() {
    let lines = linked(&["\u{2022} Red: <Ignite>", "\u{2022}Third <Trap>"]);
    assert_eq!(
        found(&lines, "Red: Ignite\n\u{2022} Third Trap"),
        ["Ignite", "Trap"]
    );
}

#[test]
fn placeholders_become_number_marks() {
    assert_eq!(
        fill_placeholders("{0:+d}% to [Fire] for {1} seconds"),
        "#% to [Fire] for # seconds"
    );
    assert_eq!(fill_placeholders("no value"), "no value");
}

#[test]
fn a_line_key_has_the_labels_of_the_links() {
    assert_eq!(
        line_key("#% to [FireRes|Fire Resistance]"),
        "#% to fire resistance"
    );
}
