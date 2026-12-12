use pob_core::Game;

use super::stat_deltas;
use crate::evaluate::{StatDelta, UnifiedCalcOutput};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn lines<const A: usize, const B: usize>(
    game: Game,
    before: [(&str, f64); A],
    after: [(&str, f64); B],
) -> Result<Vec<(String, bool)>, serde_json::Error> {
    let [before, after] = [
        UnifiedCalcOutput::poe1_stats(before),
        UnifiedCalcOutput::poe1_stats(after),
    ]
    .map(|mut output| {
        output.flags.insert("ManaHasCost".to_owned(), true);
        output
    });
    Ok(stat_deltas(&pob_fixtures::display(game)?, &before, &after)
        .into_iter()
        .map(|delta| (delta.line, delta.improved))
        .collect())
}

fn want(lines: &[(&str, bool)]) -> Vec<(String, bool)> {
    lines
        .iter()
        .map(|&(line, improved)| (line.to_owned(), improved))
        .collect()
}

#[test]
fn a_change_has_the_label_the_format_and_the_percentage_of_upstream() -> TestResult {
    let before = [("Life", 1000.0), ("ManaCost", 20.0), ("FullDPS", 1.0)];
    let after = [
        ("Life", 1100.0),
        ("ManaCost", 15.0),
        ("EffectiveMovementSpeedMod", 0.3),
        ("FullDPS", 1.0005),
    ];
    assert_eq!(
        lines(Game::Poe1, before, after)?,
        want(&[
            ("-5 Mana Cost", true),
            ("+100 Total Life (+10.0%)", true),
            ("+30% Movement Speed Modifier", true),
        ])
    );
    Ok(())
}

#[test]
fn a_stat_without_the_skill_flag_does_not_show() -> TestResult {
    let deltas = lines(Game::Poe1, [("TotalDPS", 1.0)], [("TotalDPS", 5.0)])?;
    assert_eq!(deltas, []);
    Ok(())
}

#[test]
fn the_changes_of_a_minion_come_first() -> TestResult {
    let before = [("Life", 10.0), ("Minion.Life", 100.0)];
    let after = [("Life", 5.0), ("Minion.Life", 150.0)];
    assert_eq!(
        lines(Game::Poe2, before, after)?,
        want(&[
            ("+50.0 Minion Total Life", true),
            ("-5 Total Life (-50.0%)", false),
        ])
    );
    Ok(())
}

#[test]
fn a_change_to_or_from_an_infinite_value_shows() -> TestResult {
    let stat = "Life";
    let change = |before, after| lines(Game::Poe1, [(stat, before)], [(stat, after)]);
    let infinity = f64::INFINITY;
    assert_eq!(
        change(5000.0, infinity)?,
        want(&[("+inf Total Life", true)])
    );
    assert_eq!(
        change(infinity, 5000.0)?,
        want(&[("-inf Total Life", false)])
    );
    assert_eq!(change(infinity, infinity)?, []);
    Ok(())
}

#[test]
fn an_infinite_value_is_text_in_json() -> TestResult {
    let before = UnifiedCalcOutput::poe1_stats([("Life", 5000.0)]);
    let after = UnifiedCalcOutput::poe1_stats([("Life", f64::INFINITY)]);
    let deltas = stat_deltas(&pob_fixtures::display(Game::Poe1)?, &before, &after);
    let json = serde_json::to_value(&deltas)?;
    assert_eq!(json[0]["before"], 5000.0);
    assert_eq!(json[0]["after"], "inf");
    assert_eq!(json[0]["delta"], "inf");
    assert_eq!(serde_json::from_value::<Vec<StatDelta>>(json)?, deltas);
    Ok(())
}
