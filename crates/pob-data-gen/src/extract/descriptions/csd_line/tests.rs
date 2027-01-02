use super::*;

fn parsed(line: &str, game: Game) -> Option<Variant> {
    variant(line, game).ok().flatten()
}

#[test]
fn escapes_ggg_markup() {
    assert_eq!(
        escape_ggg_string("+{0} to <enchanted>{[MaximumLife|maximum Life]}"),
        "+{0} to maximum Life"
    );
    assert_eq!(
        escape_ggg_string("Grants [Fire] [Damage|damage]"),
        "Grants Fire damage"
    );
    // `[^|]+` of the label gives back bytes until a `]` follows it.
    assert_eq!(escape_ggg_string("[A|B] and [C|D]"), "B and D");
    // Empty tags and links do not match, but the first `[^|]+` of a label crosses `]`.
    assert_eq!(escape_ggg_string("<>{x} [] [|x] [x|]"), "<>{x} x [x|]");
}

#[test]
fn sanitises_bytes_like_lua() {
    assert_eq!(
        sanitise_text("<default>M\u{00F6}bius \u{2013} 5"),
        "Mobius - 5"
    );
    assert_eq!(sanitise_text("\u{2022} Point"), "Point");
    // An unbalanced `<` stays. Each byte of another character becomes `?`.
    assert_eq!(sanitise_text("a < b \u{e9}"), "a < b ??");
    // The continuation byte 150 of `Ŗ` becomes `-` before the other bytes become `?`.
    assert_eq!(sanitise_text("\u{156}"), "?-");
    assert_eq!(sanitise_text("plain"), "plain");
}

#[test]
fn splits_poe2_escapes_once() {
    assert_eq!(split_poe2_escapes("a\\nb\\bc\\d"), "a\\nb\\bc\\nd");
    assert_eq!(split_poe2_escapes("\\\\x"), "\\n\\x");
    assert_eq!(split_poe2_escapes("end\\"), "end\\");
}

#[test]
fn parses_limits_like_upstream() {
    assert_eq!(
        parse_limit("1|99#", Game::Poe1),
        Some(Limit::Range(Some(1), Some(99)))
    );
    assert_eq!(parse_limit("1|99#", Game::Poe2), None);
    assert_eq!(parse_limit("!0", Game::Poe2), Some(Limit::Not(0)));
    assert_eq!(parse_limit("#", Game::Poe2), Some(Limit::Range(None, None)));
    assert_eq!(
        parse_limit("-5", Game::Poe2),
        Some(Limit::Range(Some(-5), Some(-5)))
    );
    assert_eq!(
        parse_limit("#|-1", Game::Poe2),
        Some(Limit::Range(None, Some(-1)))
    );
    assert_eq!(parse_limit("!", Game::Poe2), None);
    assert!(variant("\t5- \"text\"", Game::Poe2).is_err());
}

#[test]
fn parses_variant_lines() -> Result<(), String> {
    let line = "\t\t1|# #|-1 gem_quality \"{0}% more, {1}\" negate 2 reminderstring ReminderTextX canonical_line";
    let found = parsed(line, Game::Poe1).ok_or("no variant")?;
    assert_eq!(
        found.limits,
        [Limit::Range(Some(1), None), Limit::Range(None, Some(-1))]
    );
    assert_eq!(found.text, "{0}% more, {1}");
    assert!(found.gem_quality);
    let ops: Vec<_> = found
        .ops
        .iter()
        .map(|op| (op.key.as_str(), op.stat_index))
        .collect();
    assert_eq!(
        ops,
        [
            ("negate", Some(2)),
            ("reminderstring", None),
            ("canonical_line", None)
        ]
    );
    assert_eq!(found.reminder_ids, ["ReminderTextX"]);
    let plain = parsed("\t\t# \"text\" other", Game::Poe2).ok_or("no variant")?;
    assert!(!plain.gem_quality);
    assert_eq!(plain.ops.len(), 0);
    assert_eq!(plain.reminder_ids, [] as [String; 0]);
    let two = parsed(
        "\t\t# \"text\" reminderstring ReminderTextA canonical_line reminderstring ReminderTextB",
        Game::Poe1,
    )
    .ok_or("no variant")?;
    assert_eq!(two.reminder_ids, ["ReminderTextA", "ReminderTextB"]);
    assert!(parsed("\t\t2", Game::Poe1).is_none());
    Ok(())
}

#[test]
fn matches_header_stat_and_lang_lines() {
    assert!(is_description_header("description"));
    assert!(is_description_header("handed_description"));
    assert!(is_description_header("description skill_name"));
    assert!(!is_description_header("no_description stat"));
    assert_eq!(
        no_description("no_description base_+%_x"),
        Some("base_+%_x")
    );
    assert_eq!(
        stat_list("\t2 stat_a stat_b"),
        Some(vec!["stat_a".to_owned(), "stat_b".to_owned()])
    );
    assert_eq!(stat_list("\t1  \""), Some(Vec::new()));
    assert_eq!(stat_list("\tstat_a"), None);
    assert!(is_lang_header("\tlang \"French\""));
    assert!(!is_lang_header("\tlang \""));
}

#[test]
fn the_mark_of_a_whole_line_goes_away() {
    for (raw, expected) in [
        (
            "<enchanted>{{{0}% increased Pack size}}",
            "{0}% increased Pack size",
        ),
        ("<enchanted>{{Grants {0}}}", "Grants {0}"),
        ("<enchanted>{Grants Life}", "Grants Life"),
    ] {
        assert_eq!(describe_text(Game::Poe1, raw), expected);
    }
}
