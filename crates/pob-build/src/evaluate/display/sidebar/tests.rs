use pob_core::{FullDpsPart, Game};

use super::{SidebarRow, SidebarView, sidebar_view};
use crate::{AllocationCounts, UnifiedCalcOutput, WeaponSetPointCounts};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn view(game: Game, output: &UnifiedCalcOutput) -> Result<SidebarView, serde_json::Error> {
    let points = AllocationCounts::default();
    Ok(sidebar_view(&pob_fixtures::display(game)?, output, &points))
}

fn rows(view: &SidebarView) -> impl Iterator<Item = &SidebarRow> {
    view.player.iter().flatten()
}

fn texts(view: &SidebarView) -> Vec<(String, String)> {
    rows(view)
        .map(|row| {
            let note = row.note.as_ref().map(|note| format!(" ({note})"));
            let text = format!("{}{}", row.text, note.unwrap_or_default());
            (row.label.clone(), text)
        })
        .collect()
}

pub(crate) fn pairs(want: &[(&str, &str)]) -> Vec<(String, String)> {
    want.iter()
        .map(|(label, text)| ((*label).to_owned(), (*text).to_owned()))
        .collect()
}

#[test]
fn rows_have_the_order_labels_and_formats_of_upstream() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([
        ("AverageDamage", 1234.5),
        ("TotalDPS", 12345.0),
        ("Str", 100.0),
        ("TotalEHP", 5000.4),
        ("Life", 4321.9),
        ("FireResist", 75.0),
        ("FireResistOverCap", 12.0),
        ("EffectiveMovementSpeedMod", 1.3),
    ]);
    output.skill.set_flag("notAverage", true);
    output.flags.insert("GuardSkillActive".to_owned(), true);
    let want = [
        ("Hit DPS", "12,345"),
        ("Strength", "100"),
        ("Effective Hit Pool", "5,000 (Guard)"),
        ("Total Life", "4,321"),
        ("Fire Resistance", "75% (+12%)"),
        ("Movement Speed Modifier", "+30%"),
    ];
    let shown = view(Game::Poe1, &output)?;
    assert_eq!(texts(&shown), pairs(&want));
    // Upstream separates the blocks with gaps, without titles.
    let blocks: Vec<Vec<&str>> = shown
        .player
        .iter()
        .map(|block| block.iter().map(|row| row.key.as_str()).collect())
        .collect();
    assert_eq!(
        blocks,
        [
            vec!["TotalDPS"],
            vec!["Str"],
            vec!["TotalEHP", "Life"],
            vec!["FireResist"],
            vec!["EffectiveMovementSpeedMod"],
        ]
    );

    // Only `PoE` 1 removes the zeros of a fraction.
    let poe2 = view(Game::Poe2, &output)?;
    assert_eq!(texts(&poe2)[0], pairs(&[("Hit DPS", "12,345.0")])[0]);
    Ok(())
}

#[test]
fn armor_uses_the_label_from_the_display_data() -> TestResult {
    let mut data = pob_fixtures::display(Game::Poe1)?;
    data.sidebar = vec![serde_json::from_str(
        r#"{"stat":{"stat":"Armour","label":"Armour","fmt":"d"}}"#,
    )?];
    let output = UnifiedCalcOutput::poe1_stats([("Armour", 200.0)]);
    let shown = sidebar_view(&data, &output, &AllocationCounts::default());
    assert_eq!(texts(&shown), pairs(&[("Armour", "200")]));
    Ok(())
}

#[test]
fn zero_shows_only_with_a_condition() -> TestResult {
    let output = UnifiedCalcOutput::poe1_stats([("Life", 0.0), ("FireResist", 0.0)]);
    assert_eq!(
        texts(&view(Game::Poe1, &output)?),
        pairs(&[("Fire Resistance", "0%")])
    );
    Ok(())
}

#[test]
fn conditions_read_flags_of_the_output() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([("ManaCost", 0.0), ("ChaosResist", 75.0)]);
    assert_eq!(texts(&view(Game::Poe1, &output)?), []);
    output.flags.insert("ManaHasCost".to_owned(), true);
    output.flags.insert("ManaCostWarning".to_owned(), true);
    output.flags.insert("ChaosInoculation".to_owned(), true);
    output
        .strings
        .insert("ManaCostWarningList".to_owned(), "Arc, Orb".to_owned());
    let shown = view(Game::Poe1, &output)?;
    let want = [("Mana Cost", "0"), ("Chaos Resistance", "75% (Immune)")];
    assert_eq!(texts(&shown), pairs(&want));
    let cost = rows(&shown).next().ok_or("no cost")?;
    assert!(cost.negative && cost.lower_is_better);
    let immune = rows(&shown).nth(1).ok_or("no immunity")?;
    assert_eq!(
        (immune.key.as_str(), immune.note.as_deref()),
        ("ChaosResist:Immune", Some("Immune"))
    );
    assert_eq!(
        shown.warnings,
        ["You do not have enough Mana to use: Arc, Orb"]
    );
    Ok(())
}

#[test]
fn warnings_name_the_item_and_color_the_value() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([
        ("Str", 50.0),
        ("ReqStr", 60.0),
        ("Life", 2000.0),
        ("MainHand.Accuracy", 1500.0),
    ]);
    output
        .strings
        .insert("ReqStrItem.sourceItem.name".to_owned(), "Axe".to_owned());
    let shown = view(Game::Poe1, &output)?;
    assert_eq!(
        shown.warnings,
        [
            "You do not meet the Strength requirement of Axe",
            "You do not have enough Accuracy",
        ]
    );
    let accuracy = rows(&shown)
        .find(|row| row.key == "MainHand.Accuracy")
        .ok_or("no accuracy")?;
    assert!(accuracy.negative);
    Ok(())
}

#[test]
fn a_minion_has_its_own_rows_and_skill_flags() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([
        ("Life", 100.0),
        ("Minion.Life", 2000.0),
        ("Minion.ImpaleDPS", 50.0),
        ("ImpaleDPS", 1.0),
    ]);
    output.skill.set_flag("impale", true);
    let shown = view(Game::Poe2, &output)?;
    let keys = |view: &SidebarView| -> Vec<String> {
        view.minion
            .iter()
            .flatten()
            .flatten()
            .map(|row| row.key.clone())
            .collect()
    };
    assert_eq!(keys(&shown), ["Minion.Life"]);
    output.minion_skill.set_flag("impale", true);
    assert_eq!(
        keys(&view(Game::Poe2, &output)?),
        ["Minion.Life", "Minion.ImpaleDPS"]
    );
    Ok(())
}

fn breakdown_keys(blocks: &[Vec<SidebarRow>]) -> Vec<(String, Option<String>)> {
    blocks
        .iter()
        .flatten()
        .map(|row| (row.key.clone(), row.breakdown.clone()))
        .collect()
}

/// A row has the breakdown key of upstream (`GetStatBreakdownKey`) with the prefix of the actor,
/// when the calculation made a breakdown that shows something. Life has `modNames`, so it has a
/// key without a calculated breakdown.
#[test]
fn rows_have_the_calculated_breakdowns() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([
        ("Str", 10.0),
        ("Life", 100.0),
        ("FireResist", 50.0),
        ("Minion.Life", 50.0),
    ]);
    let key = |name: &str, key: Option<&str>| (name.to_owned(), key.map(str::to_owned));
    let before = view(Game::Poe1, &output)?;
    assert_eq!(
        breakdown_keys(&before.player),
        [
            key("Str", None),
            key("Life", Some("Life")),
            key("FireResist", None)
        ]
    );
    output
        .breakdowns
        .set("FireResist", vec!["Total: 50%".to_owned()]);
    let shown = view(Game::Poe1, &output)?;
    assert_eq!(
        breakdown_keys(&shown.player),
        [
            key("Str", None),
            key("Life", Some("Life")),
            key("FireResist", Some("FireResist"))
        ]
    );
    assert_eq!(
        breakdown_keys(shown.minion.as_deref().unwrap_or_default()),
        [key("Minion.Life", Some("Minion.Life"))]
    );
    Ok(())
}

/// A row of a stat with `modNames` has a breakdown without a calculated one: upstream lists the
/// modifiers on hover. An explicit `breakdown` key needs a calculated breakdown, and an empty one
/// with `modNames` takes the output name.
#[test]
fn rows_with_mod_names_have_a_breakdown_without_a_calculated_one() -> TestResult {
    let mut display = pob_fixtures::display(Game::Poe1)?;
    let stats = serde_json::json!([
        {"stat": {"stat": "Life", "label": "Total Life", "fmt": "d", "mod_names": ["Life"]}},
        {"stat": {"stat": "Str", "label": "Strength", "fmt": "d", "mod_names": [""]}},
        {"stat": {
            "stat": "PreEffectiveCritChance",
            "label": "Crit Chance",
            "fmt": ".2f%%",
            "breakdown": "PreEffectiveCritChance"
        }},
        {"stat": {
            "stat": "EffectiveSpellSuppressionChance",
            "label": "Spell Suppression Chance",
            "fmt": ".2f%%",
            "breakdown": "",
            "mod_names": ["SpellSuppressionChance"]
        }}
    ]);
    display.sidebar = serde_json::from_value(stats)?;
    let mut output = UnifiedCalcOutput::poe1_stats([
        ("Life", 66.0),
        ("Str", 32.0),
        ("PreEffectiveCritChance", 10.0),
        ("EffectiveSpellSuppressionChance", 50.0),
    ]);
    let keys = |output: &UnifiedCalcOutput| {
        let shown = sidebar_view(&display, output, &AllocationCounts::default());
        breakdown_keys(&shown.player)
    };
    let key = |name: &str, key: Option<&str>| (name.to_owned(), key.map(str::to_owned));
    assert_eq!(
        keys(&output),
        [
            key("Life", Some("Life")),
            key("Str", None),
            key("PreEffectiveCritChance", None),
            key(
                "EffectiveSpellSuppressionChance",
                Some("EffectiveSpellSuppressionChance")
            ),
        ]
    );
    output
        .breakdowns
        .set("PreEffectiveCritChance", vec!["5%".to_owned()]);
    assert_eq!(
        keys(&output)[2],
        key("PreEffectiveCritChance", Some("PreEffectiveCritChance"))
    );
    Ok(())
}

#[test]
fn a_build_without_a_minion_has_no_minion_rows() -> TestResult {
    let output = UnifiedCalcOutput::poe1_stats([("Life", 100.0)]);
    assert_eq!(view(Game::Poe1, &output)?.minion, None);
    Ok(())
}

/// Upstream hides the amount over the cap of Chaos Resistance under Chaos Inoculation
/// (`overCapStatCondFunc`), so the "Immune" suffix shows.
#[test]
fn chaos_inoculation_hides_the_chaos_resistance_over_the_cap() -> TestResult {
    let mut display = pob_fixtures::display(Game::Poe1)?;
    display.sidebar = serde_json::from_value(serde_json::json!([{"stat": {
        "stat": "ChaosResist", "label": "Chaos Resistance", "fmt": "d%%",
        "over_cap_stat": "ChaosResistOverCap",
        "over_cap_stat_cond_func": {"function": "function(v,o) return not o.ChaosInoculation end"},
        "suffix": "Immune",
        "suffix_cond_func": {"function": "function(v,o) return o.ChaosInoculation end"},
    }}]))?;
    let mut output =
        UnifiedCalcOutput::poe1_stats([("ChaosResist", 75.0), ("ChaosResistOverCap", 10.0)]);
    let points = AllocationCounts::default();
    let chaos = |output: &UnifiedCalcOutput| texts(&sidebar_view(&display, output, &points));
    assert_eq!(chaos(&output), pairs(&[("Chaos Resistance", "75% (+10%)")]));
    output.flags.insert("ChaosInoculation".to_owned(), true);
    assert_eq!(
        chaos(&output),
        pairs(&[("Chaos Resistance", "75% (Immune)")])
    );
    Ok(())
}

/// `PoE` 2 shows a skill count other than one (`%g`), and `PoE` 1 a count of two or more.
#[test]
fn full_dps_counts_follow_the_rule_of_each_game() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([("FullDPS", 300.0)]);
    output.full_dps_parts = vec![
        FullDpsPart::skill("Ball", 1.5, 100.0),
        FullDpsPart::skill("Arc", 1.0 / 3.0, 300.0),
    ];
    let labels = |game| -> Result<Vec<String>, Box<dyn std::error::Error>> {
        Ok(rows(&view(game, &output)?)
            .map(|row| row.label.clone())
            .collect())
    };
    assert_eq!(labels(Game::Poe1)?, ["Full DPS", "Ball", "Arc"]);
    assert_eq!(
        labels(Game::Poe2)?,
        ["Full DPS", "1.5x Ball", "0.333333x Arc"]
    );
    Ok(())
}

#[test]
fn skills_in_full_dps_show_with_the_strongest_first() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([("FullDPS", 350.0)]);
    output.full_dps_parts = vec![
        FullDpsPart::skill("Arc", 1.0, 100.0).triggered_by(Some("Arcanist Brand")),
        FullDpsPart::skill("Ball", 2.0, 100.0).triggered_by(Some("")),
        FullDpsPart::effect("Best Ignite DPS", 50.0, Some("Arc")),
    ];
    assert_eq!(
        texts(&view(Game::Poe1, &output)?),
        pairs(&[
            ("Full DPS", "350"),
            ("2x Ball", "200"),
            ("Arc (Arcanist Brand)", "100"),
            ("Best Ignite DPS", "50"),
        ])
    );
    // Upstream draws "from X" on its own line under the row (`Build.lua:2428`).
    let shown = view(Game::Poe1, &output)?;
    let sources: Vec<_> = rows(&shown).map(|row| row.source.as_deref()).collect();
    assert_eq!(sources, [None, None, None, Some("Arc")]);
    Ok(())
}

#[test]
fn full_dps_rows_have_the_skill_part_line_of_upstream() -> TestResult {
    let mut output = UnifiedCalcOutput::poe1_stats([("FullDPS", 300.0)]);
    output.full_dps_parts = vec![
        FullDpsPart::skill("Galvanic Arrow", 1.0, 200.0)
            .with_skill_part(Some("Combined Average Projectiles")),
        FullDpsPart::skill("Fireball", 1.0, 100.0),
    ];
    let view = view(Game::Poe1, &output)?;
    let parts: Vec<_> = rows(&view)
        .map(|row| (row.label.as_str(), row.skill_part.as_deref()))
        .collect();
    assert_eq!(
        parts,
        [
            ("Full DPS", None),
            ("Galvanic Arrow", Some("Combined Average Projectiles")),
            ("Fireball", None),
        ]
    );
    Ok(())
}

#[test]
fn points_over_the_budget_give_warnings() -> TestResult {
    let warnings = |points: &AllocationCounts| {
        let display = pob_fixtures::display(Game::Poe2)?;
        let output = UnifiedCalcOutput::empty(Game::Poe2);
        Ok::<_, serde_json::Error>(sidebar_view(&display, &output, points).warnings)
    };
    let points = |set1, set2| AllocationCounts {
        budget_points: 124,
        max_points: 123,
        weapon_sets: Some(WeaponSetPointCounts {
            used: [set1, set2, 0],
            count: 2,
            max: 24,
        }),
        ..AllocationCounts::default()
    };
    assert_eq!(
        warnings(&points(24, 24))?,
        ["You have too many passive points allocated"]
    );
    assert_eq!(
        warnings(&points(26, 20))?.last().map(String::as_str),
        Some("You have allocated 2 too many weapon set 1 passives")
    );
    assert_eq!(
        warnings(&points(20, 23))?.last().map(String::as_str),
        Some("You have 3 Weapon set 1 passives available")
    );
    let three_sets = |used: [usize; 3]| AllocationCounts {
        budget_points: 100,
        max_points: 123,
        weapon_sets: Some(WeaponSetPointCounts {
            used,
            count: 3,
            max: 24,
        }),
        ..AllocationCounts::default()
    };
    assert_eq!(
        warnings(&three_sets([3, 3, 1]))?,
        ["You have 2 Weapon set 3 passives available"]
    );
    assert_eq!(warnings(&three_sets([2, 2, 2]))?, Vec::<String>::new());
    assert_eq!(
        warnings(&three_sets([20, 20, 25]))?,
        ["You have allocated 1 too many weapon set 3 passives"]
    );
    Ok(())
}
