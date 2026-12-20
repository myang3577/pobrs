//! Tests of the search syntax.

use crate::search::{LineTest, SearchQuery, SearchSyntax, Subject};

/// A row with a name, stat lines, and flags.
struct Row {
    name: &'static str,
    stats: &'static [&'static str],
    flags: &'static [&'static str],
}

const SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["name", "stat"],
    flags: &["keystone", "notable"],
};

impl Subject for Row {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        let name = field != Some("stat") && test.matches(self.name);
        let stat = field != Some("name") && self.stats.iter().any(|line| test.matches(line));
        name || stat
    }

    fn has_flag(&self, flag: &'static str) -> bool {
        self.flags.contains(&flag)
    }
}

const fn row(
    name: &'static str,
    stats: &'static [&'static str],
    flags: &'static [&'static str],
) -> Row {
    Row { name, stats, flags }
}

const ROWS: [Row; 4] = [
    row(
        "Heart of Oak",
        &["+10% to maximum Life", "Regenerate 1% of Life per second"],
        &["notable"],
    ),
    row("Fire Walker", &["30% increased Fire Damage"], &["notable"]),
    row(
        "Iron Reflexes",
        &["Converts all Evasion Rating to Armour"],
        &["keystone"],
    ),
    row(
        "Cold Ward",
        &["+12% to Cold Resistance", "+8% to Fire Resistance"],
        &[],
    ),
];

/// The indices of the rows of `rows` that match `query`.
fn matching(rows: &[Row], query: &str) -> Vec<usize> {
    let query = SearchQuery::parse_with(query, &SYNTAX);
    (0..rows.len())
        .filter(|&ix| query.matches(&rows[ix]))
        .collect()
}

/// Checks the matches of `(query, indices)` cases in `rows`.
fn check(rows: &[Row], cases: &[(&str, &[usize])]) {
    for (query, expected) in cases {
        assert_eq!(matching(rows, query), *expected, "{query:?}");
    }
}

#[test]
fn needs_every_word_of_one_alternative() {
    check(
        &ROWS,
        &[
            ("HEART", &[0]),
            ("fire damage", &[1]),
            ("evasion rating", &[2]),
            ("life regenerate", &[0]),
            ("fire armour", &[]),
            ("walker, reflexes", &[1, 2]),
            ("walker | reflexes", &[1, 2]),
            ("walker|reflexes", &[1, 2]),
            ("walker,, |", &[1]),
            ("", &[0, 1, 2, 3]),
            ("  , | ", &[0, 1, 2, 3]),
        ],
    );
    assert!(SearchQuery::parse(" , | () ").is_empty());
}

#[test]
fn groups_alternatives_inside_a_query() {
    check(
        &ROWS,
        &[
            ("(fire|cold) resistance", &[3]),
            ("(walker|reflexes)", &[1, 2]),
            ("(fire|life) (damage|second)", &[0, 1]),
            ("((oak|walker) | iron) -fire", &[0, 2]),
            ("-(fire|life)", &[2]),
            ("!(cold resistance)", &[0, 1, 2]),
            ("(oak, ward) life", &[0]),
            ("(fire", &[1, 3]),
            ("fire)) damage", &[1]),
            ("()", &[0, 1, 2, 3]),
            ("a(oak)", &[0]),
            (r#""(fire|cold)""#, &[]),
        ],
    );
}

#[test]
fn limits_words_and_groups_to_fields_and_tests_flags() {
    check(
        &ROWS,
        &[
            ("name:fire", &[1]),
            ("stat:walker", &[]),
            ("stat:/^converts/", &[2]),
            ("NAME:heart -stat:armour", &[0]),
            ("name: fire", &[1, 3]),
            ("name:(oak|iron)", &[0, 2]),
            ("-name:(oak|iron)", &[1, 3]),
            ("is:notable", &[0, 1]),
            ("IS:Keystone", &[2]),
            ("-is:notable", &[2, 3]),
            ("is:(notable|keystone) -fire", &[0, 2]),
            ("is:other", &[]),
            ("is:", &[0, 1, 2, 3]),
            ("other:fire", &[]),
            ("other:(fire|cold)", &[]),
            ("-other:(fire|cold)", &[0, 1, 2, 3]),
            ("other:()", &[]),
        ],
    );
    let query = SearchQuery::parse("is:notable");
    assert!(query.matches_text(&["Is:Notable here"]));
    assert!(!query.matches_text(&["notable"]));

    let unknown_group = SearchQuery::parse_with("other:(fire|cold)", &SYNTAX);
    assert!(unknown_group.matches_text(&["other: fire"]));
    assert!(!unknown_group.matches_text(&["other: water"]));
    assert!(!unknown_group.matches_text(&["fire"]));

    let negated_unknown = SearchQuery::parse("-name:(of)");
    assert!(negated_unknown.matches_text(&["Ring of Power"]));
    assert!(negated_unknown.matches_text(&["Headhunter"]));
    assert!(!negated_unknown.matches_text(&["name: of"]));

    let nested_unknown = SearchQuery::parse_with("name:(other:(oak))", &SYNTAX);
    assert!(nested_unknown.matches(&row("other: oak", &[], &[])));
    assert!(!nested_unknown.matches(&row("oak", &["other:"], &[])));

    let unknown_flag_group = SearchQuery::parse("is:(notable|keystone)");
    assert!(unknown_flag_group.matches_text(&["is: notable"]));
    assert!(!unknown_flag_group.matches_text(&["notable"]));
}

#[test]
fn matches_by_negation_and_pattern() {
    let long = format!("/{}/", "o".repeat(129));
    check(
        &ROWS,
        &[
            ("-fire", &[0, 2]),
            ("!fire -life", &[2]),
            ("damage -walker, armour", &[2]),
            ("-", &[]),
            (r"/^\d+% increased/", &[1]),
            ("/heart|iron/", &[0, 2]),
            ("/of oak/", &[0]),
            ("-/life/", &[1, 2, 3]),
            ("/heart/i", &[0]),
            ("/HEART/gi, /walker/m", &[0, 1]),
            ("name:/fire/i", &[1]),
            ("/heart/k", &[]),
            (r"/\d+\%/", &[0, 1, 3]),
            (&long, &[]),
        ],
    );
}

#[test]
fn reads_quoted_phrases_as_exact_text() {
    check(
        &ROWS,
        &[
            (r#""maximum life""#, &[0]),
            (r#"-"maximum life" life"#, &[]),
            (r#"name:"heart of oak", stat:"fire damage""#, &[0, 1]),
            (r#""""#, &[0, 1, 2, 3]),
            (r#"life "+10%" "[""#, &[]),
        ],
    );
}

#[test]
fn matches_a_bad_pattern_or_text_after_the_closing_slash_as_text() {
    let query = |text: &str, line: &str| SearchQuery::parse(text).matches_text(&[line]);
    assert!(query("/[/", "Odd [ Name"));
    assert!(query("/a/b", "Path /a/b"));
    assert!(!query("/a/b", "Path a"));
}

#[test]
fn reads_upper_case_m_and_s_flags_as_lower_case() {
    let lines = ["Alpha\nBeta"];
    for (query, expected) in [
        ("/^beta/", false),
        ("/^beta/m", true),
        ("/^beta/M", true),
        ("/alpha.beta/", false),
        ("/alpha.beta/s", true),
        ("/alpha.beta/S", true),
    ] {
        assert_eq!(
            SearchQuery::parse(query).matches_text(&lines),
            expected,
            "{query}"
        );
    }
}

#[test]
fn reads_nested_quantifier_patterns_as_text_and_keeps_safe_repeated_groups() {
    let lines = [
        "+20 to maximum life and +15% to fire!",
        "Literal (a+)+",
        "FireFire",
    ];
    for (query, expected) in [
        ("/([a-z ]+)+$/", &[][..]),
        ("/(a+)+/", &[1]),
        ("/(a*)+/", &[]),
        ("/(a+){2,}/", &[]),
        ("/((a+))+/", &[]),
        ("/(?:fire)+/", &[0, 2]),
        ("/(fire){2}/", &[2]),
    ] {
        let query_lines = SearchQuery::parse(query);
        let found: Vec<usize> = (0..lines.len())
            .filter(|&ix| query_lines.matches_text(&lines[ix..=ix]))
            .collect();
        assert_eq!(found, expected, "{query}");
    }
}

#[test]
fn matches_patterns_that_look_around_or_refer_back() {
    let lines = [
        "Minions deal 10% increased Damage",
        "10% increased Fire Damage",
        "10% more Spell Damage",
    ];
    for (query, expected) in [
        ("/^(?!.*minion).*damage/", &[1, 2][..]),
        ("/(?<=fire )damage/", &[1]),
        ("/increased(?= fire)/", &[1]),
        (r"/(l)\1/", &[2]),
    ] {
        let parsed = SearchQuery::parse(query);
        let found: Vec<usize> = (0..lines.len())
            .filter(|&ix| parsed.matches_text(&lines[ix..=ix]))
            .collect();
        assert_eq!(found, expected, "{query}");
    }
}

#[test]
fn matches_text_without_regard_to_case_also_outside_ascii() {
    let query = SearchQuery::parse("ÉCLAT fire");
    assert!(query.matches_text(&["Éclat", "FIRE"]));
    assert!(!query.matches_text(&["Eclat fire"]));
}

#[test]
fn joins_groups_past_the_deepest_group_into_their_group() {
    let deep = format!("{}fire{} walker", "(".repeat(40), ")".repeat(40));
    check(&ROWS, &[(&deep, &[1])]);
}
