use std::collections::BTreeMap;

use super::*;

fn variant(limits: Vec<StatLimit>, text: &str) -> StatDescriptionVariant {
    StatDescriptionVariant {
        limits,
        text: text.to_owned(),
        transforms: Vec::new(),
        gem_quality: false,
        reminder_ids: Vec::new(),
    }
}

const POE1_FILE: &str = "include \"Metadata/StatDescriptions/stat_descriptions.csd\"\r
no_description dummy_stat\r
\r
description\r
\t1 base_skill_area_of_effect_+%\r
\t2\r
\t\t1|# \"{0}% increased Area of Effect\"\r
\t\t#|-1 \"{0}% reduced Area of Effect\" negate 1 reminderstring ReminderTextArea\r
\tlang \"French\"\r
\t1\r
\t\t# \"Zone {0}\"\r
handed_description\r
\t2 main_hand_stat off_hand_stat\r
\t2\r
\t\t# # \"First line\\nSecond line\" table_only\r
\t\t# # \"Grants [Fire|fire] damage\\\\\"\r
description\r
\t1 skill_quality_stat\r
\t1\r
\t\t# gem_quality \"Quality: {0}\"\r
";

#[test]
fn parses_a_poe1_scope_file() -> Result<(), String> {
    let file = parse_scope_file(POE1_FILE, Game::Poe1)?;
    assert_eq!(file.parent.as_deref(), Some("stat_descriptions"));
    let scope = file.scope;
    let stats: Vec<_> = scope
        .descriptions
        .iter()
        .map(|description| description.stats.join(","))
        .collect();
    assert_eq!(
        stats,
        [
            "dummy_stat",
            "base_skill_area_of_effect_+%",
            "main_hand_stat,off_hand_stat",
            "skill_quality_stat"
        ]
    );
    assert_eq!(scope.descriptions[0].variants, []);
    // The French variants end the default language; `reminderstring` changes no value and
    // gives a reminder ID.
    assert_eq!(
        scope.descriptions[1].variants,
        [
            variant(
                vec![StatLimit::Range(Some(1.0), None)],
                "{0}% increased Area of Effect"
            ),
            StatDescriptionVariant {
                transforms: vec![StatTransform {
                    name: "negate".to_owned(),
                    stat: 0,
                }],
                reminder_ids: vec!["ReminderTextArea".to_owned()],
                ..variant(
                    vec![StatLimit::Range(None, Some(-1.0))],
                    "{0}% reduced Area of Effect"
                )
            },
        ]
    );
    // A `table_only` line is skipped. Lua reads the backslash escapes of the text.
    assert_eq!(
        scope.descriptions[2].variants,
        [variant(
            vec![StatLimit::Range(None, None); 2],
            "Grants fire damage\\"
        )]
    );
    assert!(scope.descriptions[3].variants[0].gem_quality);
    assert_eq!(
        scope.stat_index,
        BTreeMap::from(
            [
                ("dummy_stat", 0),
                ("base_skill_area_of_effect_+%", 1),
                ("main_hand_stat", 2),
                ("off_hand_stat", 2),
                ("skill_quality_stat", 3),
            ]
            .map(|(stat, index)| (stat.to_owned(), index))
        )
    );
    Ok(())
}

#[test]
fn joins_an_unread_stat_line_and_indexes_to_the_last_description() -> Result<(), String> {
    let text = "description\n\t\n\t1 joined_stat\n\t1\n\t\t# \"a\"\n\
                description\nno_description shadowed_stat\n\t1 late_stat\n\t1\n\t\t# \"b\"\n";
    let scope = parse_scope_file(text, Game::Poe1)?.scope;
    assert_eq!(scope.descriptions[0].stats, ["joined_stat"]);
    // Upstream indexes `late_stat` to the `no_description` entry that came after the header.
    assert_eq!(scope.descriptions[1].stats, ["late_stat"]);
    assert_eq!(scope.descriptions[1].variants.len(), 1);
    assert_eq!(scope.stat_index["late_stat"], 2);
    assert_eq!(scope.stat_index["shadowed_stat"], 2);
    Ok(())
}

#[test]
fn parses_a_poe2_scope_file() -> Result<(), String> {
    let text = "include \"Data/StatDescriptions/specific_skill_stat_descriptions\\herald/statset_0.csd\"\n\
                description\n\t1 stat_a\n\t1\n\t\t# \"<rgb(255,0,0)>Hot \u{2014} \u{e9}\\bend\\x\"\n";
    let file = parse_scope_file(text, Game::Poe2)?;
    assert_eq!(
        file.parent.as_deref(),
        Some("specific_skill_stat_descriptions/herald_statset_0")
    );
    // `sanitiseText`, then `\x` starts a new line; Lua reads `\b` and `\n`.
    assert_eq!(
        file.scope.descriptions[0].variants[0].text,
        "Hot - ??\u{8}end\nx"
    );
    Ok(())
}

#[test]
fn rejects_what_upstream_cannot_read() {
    for text in [
        "1 stat_before_description\n",
        "description\n\t1 stat\n\t1\n\t\t# \"bad \\q escape\"\n",
        "description\n\t1 stat\n\t1\n\t\t# \"v\" negate 0\n",
    ] {
        assert!(parse_scope_file(text, Game::Poe1).is_err(), "{text}");
    }
}
