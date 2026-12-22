use super::matcher::AliasMatcher;

/// The matched text and the alias index of each match of `aliases` in `text`.
fn find<'a>(aliases: &[&str], text: &'a str) -> Vec<(&'a str, usize)> {
    let matcher = AliasMatcher::new(aliases.iter().copied().zip(0..));
    matcher
        .find(text)
        .into_iter()
        .map(|found| (&text[found.start..found.end], found.keyword))
        .collect()
}

#[test]
fn matches_ignore_case() {
    assert_eq!(
        find(&["ignite"], "IGNITE and Ignite"),
        [("IGNITE", 0), ("Ignite", 0)]
    );
}

#[test]
fn matches_do_not_start_or_end_inside_a_word() {
    assert_eq!(find(&["fire"], "Bonfire fires fire_x Fire"), [("Fire", 0)]);
}

#[test]
fn punctuation_ends_a_word() {
    assert_eq!(
        find(&["ignite", "chill"], "(Ignite), Chill's \"chill\"."),
        [("Ignite", 0), ("Chill", 1), ("chill", 1)]
    );
}

#[test]
fn an_alias_that_starts_with_punctuation_matches_after_a_word() {
    assert_eq!(find(&["-1 charge"], "gains-1 charge"), [("-1 charge", 0)]);
}

#[test]
fn the_longest_alias_wins() {
    assert_eq!(
        find(
            &["critical", "critical hit", "hit"],
            "a Critical Hit or a hit"
        ),
        [("Critical Hit", 1), ("hit", 2)]
    );
}

#[test]
fn a_longer_alias_that_ends_inside_a_word_gives_way_to_a_shorter_one() {
    assert_eq!(
        find(&["critical", "critical hit"], "Critical Hits"),
        [("Critical", 0)]
    );
}

#[test]
fn matches_do_not_overlap() {
    assert_eq!(
        find(&["energy shield", "shield block"], "Energy Shield Block"),
        [("Energy Shield", 0)]
    );
}

#[test]
fn a_multi_word_alias_matches_across_any_whitespace() {
    assert_eq!(
        find(&["armour break"], "Armour\nBreak and Armour\tbreak"),
        [("Armour\nBreak", 0), ("Armour\tbreak", 0)]
    );
}

#[test]
fn ranges_are_bytes_of_multibyte_text() {
    let text = "Ünd Élan — Élan!";
    let matcher = AliasMatcher::new([("élan", 0)]);
    let ranges: Vec<_> = matcher.find(text).iter().map(|m| m.start..m.end).collect();
    assert_eq!(ranges, [5..10, 15..20]);
    assert_eq!(&text[5..10], "Élan");
    assert_eq!(&text[15..20], "Élan");
}

#[test]
fn a_char_whose_lowercase_is_longer_still_matches() {
    // `İ` lowercases to two chars, `i` and a combining dot.
    assert_eq!(find(&["İzmir"], "in İZMIR"), [("İZMIR", 0)]);
}

#[test]
fn a_word_after_a_match_can_start_the_next_match() {
    assert_eq!(
        find(&["fire", "damage"], "Fire Damage"),
        [("Fire", 0), ("Damage", 1)]
    );
}

#[test]
fn no_aliases_find_nothing() {
    assert_eq!(find(&[], "Ignite"), []);
}
