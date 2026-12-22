use super::Segment;
use super::markup::parse_segments;

fn text(text: &str) -> Segment {
    Segment::Text(text.to_owned())
}

fn link(id: &str, label: &str) -> Segment {
    Segment::Link {
        id: id.to_owned(),
        label: label.to_owned(),
    }
}

#[test]
fn a_link_without_a_label_shows_its_id() {
    assert_eq!(
        parse_segments("Deals [Fire] damage"),
        [text("Deals "), link("Fire", "Fire"), text(" damage")]
    );
}

#[test]
fn a_link_with_a_label_shows_the_label() {
    assert_eq!(
        parse_segments("[Ignite] is an [Ailments|Ailment]."),
        [
            link("Ignite", "Ignite"),
            text(" is an "),
            link("Ailments", "Ailment"),
            text("."),
        ]
    );
}

#[test]
fn adjacent_links_have_no_text_between_them() {
    assert_eq!(
        parse_segments("[Fire][Cold|Chill]"),
        [link("Fire", "Fire"), link("Cold", "Chill")]
    );
}

#[test]
fn brackets_that_are_not_links_stay_text() {
    for literal in [
        "[]",
        "[|Label]",
        "[Id|]",
        "[A|B|C]",
        "[two words]",
        "a [ b",
        "a ] b",
    ] {
        assert_eq!(parse_segments(literal), [text(literal)], "{literal}");
    }
}

#[test]
fn an_unclosed_bracket_before_a_link_stays_text() {
    assert_eq!(
        parse_segments("a [b [Fire] c"),
        [text("a [b "), link("Fire", "Fire"), text(" c")]
    );
}

#[test]
fn newlines_and_multibyte_text_stay_unchanged() {
    assert_eq!(
        parse_segments("Über\n[Freeze|Gefrieren]—ok"),
        [text("Über\n"), link("Freeze", "Gefrieren"), text("—ok")]
    );
}

#[test]
fn an_empty_description_has_no_segments() {
    assert_eq!(parse_segments(""), []);
}
