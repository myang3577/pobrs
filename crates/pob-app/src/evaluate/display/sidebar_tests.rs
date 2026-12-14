use pob_core::{FullDpsPart, Game};

use super::{SidebarRow, SidebarView, sidebar_view};
use crate::{AllocationCounts, UnifiedCalcOutput, WeaponSetPointCounts};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn view(game: Game, output: &UnifiedCalcOutput) -> Result<SidebarView, serde_json::Error> {
    let points = AllocationCounts::default();
    Ok(sidebar_view(&pob_fixtures::display(game)?, output, &points))
}

fn rows(view: &SidebarView) -> impl Iterator<Item = &SidebarRow> {
    view.player
        .iter()
        .flat_map(|section| &section.blocks)
        .flatten()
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

pub(super) fn pairs(want: &[(&str, &str)]) -> Vec<(String, String)> {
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
    let titles: Vec<_> = shown.player.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Offence",
            "Attributes",
            "Survivability",
            "Pools",
            "Resistances",
            "Movement",
        ]
    );

    // Only `PoE` 1 removes the zeros of a fraction.
    let poe2 = view(Game::Poe2, &output)?;
    assert_eq!(texts(&poe2)[0], pairs(&[("Hit DPS", "12,345.0")])[0]);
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
fn a_minion_has_its_own_sections_and_skill_flags() -> TestResult {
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
            .flat_map(|section| &section.blocks)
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
