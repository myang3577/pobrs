use std::collections::BTreeMap;

use pob_app::{ConfigChoiceView, ConfigOptionView, ConfigSectionView, SidebarRow, SidebarView};
use pob_core::Game;
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};

use super::{PreviewStatGroup, preview_header, preview_stat_groups};
use crate::BuildView;
use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The `PoE` 1 build of the workbench fixture: a level 30 Marauder with Cleave.
fn fixture() -> Result<BuildView, Box<dyn std::error::Error>> {
    Ok(loaded_state()?.build_view()?.ok_or("no build view")?)
}

/// The fixture build of `game` with only `stats` and no sidebar rows.
fn with_stats(game: Game, stats: &[(&str, f64)]) -> Result<BuildView, Box<dyn std::error::Error>> {
    let mut build = fixture()?;
    build.game = game;
    build.sidebar = SidebarView::default();
    build.stats = stats
        .iter()
        .map(|(key, value)| ((*key).to_owned(), *value))
        .collect();
    build.bandit = None;
    build.pantheon_major = None;
    build.pantheon_minor = None;
    Ok(build)
}

fn values(groups: &[PreviewStatGroup], label: &str) -> BTreeMap<String, String> {
    groups
        .iter()
        .find(|group| group.label == label)
        .map_or_default(|group| {
            group
                .stats
                .iter()
                .map(|stat| {
                    let parts: Vec<&str> = stat.parts.iter().map(|p| p.text.as_str()).collect();
                    (stat.key.to_owned(), parts.join(" / "))
                })
                .collect()
        })
}

fn expected(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
        .collect()
}

fn list(name: &str, choices: &[(&str, &str)]) -> ConfigOptionView {
    ConfigOptionView {
        id: name.to_owned(),
        name: name.to_owned(),
        label: name.to_owned(),
        kind: ConfigOptionKind::List,
        choices: choices
            .iter()
            .map(|(label, value)| ConfigChoiceView {
                label: (*label).to_owned(),
                value: ConfigOptionValue::Text((*value).to_owned()),
                tooltip: None,
                boss_damage_type: None,
            })
            .collect(),
        default: None,
        placeholder: None,
        tooltip: None,
        hide_if_invalid: false,
        show_all_excluded: false,
        compare_show_all_excluded: false,
    }
}

/// The bandit and pantheon lists of the `PoE` 1 config options.
fn choice_sections() -> Vec<ConfigSectionView> {
    vec![ConfigSectionView {
        name: "General".to_owned(),
        column: Some(1),
        headings: Vec::new(),
        options: vec![
            list("bandit", &[("Kill all", "None"), ("Help Alira", "Alira")]),
            list(
                "pantheonMajorGod",
                &[("Nothing", "None"), ("Soul of Lunaris", "Lunaris")],
            ),
            list(
                "pantheonMinorGod",
                &[("Nothing", "None"), ("Soul of Gruthkul", "Gruthkul")],
            ),
        ],
    }]
}

#[test]
fn the_title_has_the_level_class_and_main_skill() -> TestResult {
    let mut build = fixture()?;
    build.ascend_class_name = Some("None".to_owned());
    build.tree_version = Some("3_28".to_owned());
    let group = build
        .skills
        .first_mut()
        .ok_or("the fixture has a skill group")?;
    group.active_skills = vec!["Cleave".to_owned(), "Earthquake".to_owned()];
    group.main_active_skill = 1;
    let header = preview_header(&build);
    assert_eq!(header.title, "Level 30 Marauder Cleave");
    assert_eq!(
        (header.game, header.tree_version.as_deref()),
        (Game::Poe1, Some("3.28"))
    );

    build.ascend_class_name = Some("Juggernaut".to_owned());
    build.main_socket_group = 9;
    if let Some(group) = build.skills.first_mut() {
        group.main_active_skill = 5;
    }
    assert_eq!(
        preview_header(&build).title,
        "Level 30 Juggernaut Earthquake"
    );

    build.skills.clear();
    assert_eq!(preview_header(&build).title, "Level 30 Juggernaut");
    Ok(())
}

#[test]
fn hides_core_and_defence_stats_below_their_thresholds() -> TestResult {
    let build = with_stats(
        Game::Poe1,
        &[
            ("Armour", 4999.),
            ("BlockChance", 29.),
            ("ChaosResist", -60.),
            ("ColdResist", 75.),
            ("EnergyShield", 9.),
            ("Evasion", 4999.),
            ("FireResist", 75.),
            ("Life", 3500.),
            ("LightningResist", 75.),
            ("Mana", 600.),
            ("MeleeEvadeChance", 19.),
            ("SpellBlockChance", 9.),
            ("SpellSuppressionChance", 29.),
            ("TotalEHP", 20_000.),
            ("Ward", 99.),
        ],
    )?;
    let groups = preview_stat_groups(&build, &[]);
    assert_eq!(
        values(&groups, "Core"),
        expected(&[("Life", "3,500"), ("Mana", "600"), ("TotalEHP", "20,000")])
    );
    assert_eq!(
        values(&groups, "Defence"),
        expected(&[("Resistances", "75% / 75% / 75% / -60%")])
    );
    Ok(())
}

#[test]
fn shows_core_and_defence_stats_at_their_thresholds() -> TestResult {
    let build = with_stats(
        Game::Poe1,
        &[
            ("Armour", 5000.),
            ("BlockChance", 30.),
            ("ChaosResist", 0.),
            ("ColdResist", 75.),
            ("EnergyShield", 10.),
            ("Evasion", 5000.),
            ("FireResist", 75.),
            ("Life", 3500.),
            ("LightningResist", 75.),
            ("Mana", 600.),
            ("MeleeEvadeChance", 20.),
            ("SpellBlockChance", 10.),
            ("SpellSuppressionChance", 30.),
            ("Ward", 100.),
        ],
    )?;
    let groups = preview_stat_groups(&build, &[]);
    assert_eq!(
        values(&groups, "Core"),
        expected(&[
            ("EnergyShield", "10"),
            ("Life", "3,500"),
            ("Mana", "600"),
            ("Ward", "100"),
        ])
    );
    assert_eq!(
        values(&groups, "Defence"),
        expected(&[
            ("Armour", "5,000"),
            ("BlockChance", "30%"),
            ("Evasion", "5,000"),
            ("MeleeEvadeChance", "20%"),
            ("Resistances", "75% / 75% / 75% / 0%"),
            ("SpellBlockChance", "10%"),
            ("SpellSuppressionChance", "30%"),
        ])
    );
    Ok(())
}

#[test]
fn shows_ward_spell_suppression_and_choices_only_for_poe1() -> TestResult {
    let stats = [
        ("Life", 4000.),
        ("SpellSuppressionChance", 100.),
        ("Spirit", 100.),
        ("Ward", 400.),
    ];
    let mut poe1 = with_stats(Game::Poe1, &stats)?;
    poe1.bandit = Some("Alira".to_owned());
    poe1.pantheon_major = Some("Lunaris".to_owned());
    poe1.pantheon_minor = Some("Gruthkul".to_owned());
    let groups = preview_stat_groups(&poe1, &choice_sections());
    assert_eq!(
        values(&groups, "Core"),
        expected(&[("Life", "4,000"), ("Ward", "400")])
    );
    assert_eq!(
        values(&groups, "Defence"),
        expected(&[("SpellSuppressionChance", "100%")])
    );
    assert_eq!(
        values(&groups, "Choices"),
        expected(&[
            ("Bandit", "Help Alira"),
            ("Pantheon", "Soul of Lunaris, Soul of Gruthkul"),
        ])
    );

    let poe2 = BuildView {
        game: Game::Poe2,
        ..poe1
    };
    let groups = preview_stat_groups(&poe2, &choice_sections());
    assert_eq!(
        values(&groups, "Core"),
        expected(&[("Life", "4,000"), ("Spirit", "100")])
    );
    assert!(values(&groups, "Defence").is_empty());
    assert!(values(&groups, "Choices").is_empty());
    Ok(())
}

#[test]
fn shows_the_saved_kill_all_bandit_and_omits_unset_gods() -> TestResult {
    let mut build = with_stats(Game::Poe1, &[])?;
    build.bandit = Some("None".to_owned());
    build.pantheon_major = Some("None".to_owned());
    let groups = preview_stat_groups(&build, &choice_sections());
    assert_eq!(
        values(&groups, "Choices"),
        expected(&[("Bandit", "Kill all")])
    );
    Ok(())
}

#[test]
fn shows_infinite_ehp_and_omits_nan_ehp() -> TestResult {
    let infinite = with_stats(Game::Poe1, &[("Life", 1000.), ("TotalEHP", f64::INFINITY)])?;
    assert_eq!(
        values(&preview_stat_groups(&infinite, &[]), "Core"),
        expected(&[("Life", "1,000"), ("TotalEHP", "inf")])
    );
    let nan = with_stats(Game::Poe1, &[("Life", 1000.), ("TotalEHP", f64::NAN)])?;
    assert_eq!(
        values(&preview_stat_groups(&nan, &[]), "Core"),
        expected(&[("Life", "1,000")])
    );
    Ok(())
}

#[test]
fn prefers_full_dps_and_shows_crit_from_its_threshold() -> TestResult {
    let build = with_stats(
        Game::Poe1,
        &[
            ("CombinedDPS", 100_000.),
            ("CritChance", 48.25),
            ("CritMultiplier", 2.5),
            ("FullDPS", 250_000.5),
            ("HitChance", 100.),
            ("Speed", 4.5),
        ],
    )?;
    assert_eq!(
        values(&preview_stat_groups(&build, &[]), "Offence"),
        expected(&[
            ("CritChance", "48.25%"),
            ("CritMultiplier", "250%"),
            ("FullDPS", "250,000.5"),
            ("HitChance", "100%"),
            ("Speed", "4.5"),
        ])
    );
    Ok(())
}

#[test]
fn uses_minion_offence_without_full_dps_and_hides_low_crit() -> TestResult {
    let build = with_stats(
        Game::Poe1,
        &[
            ("CombinedDPS", 500.),
            ("FullDPS", 0.),
            ("Minion.CombinedDPS", 85_000.),
            ("Minion.CritChance", 12.),
            ("Minion.CritMultiplier", 1.5),
            ("Minion.HitChance", 98.),
            ("Minion.Speed", 2.25),
        ],
    )?;
    assert_eq!(
        values(&preview_stat_groups(&build, &[]), "Offence"),
        expected(&[
            ("HitChance", "98%"),
            ("Minion.CombinedDPS", "85,000"),
            ("Speed", "2.25"),
        ])
    );
    Ok(())
}

#[test]
fn speed_has_the_sidebar_label_of_the_selected_actor() -> TestResult {
    let row = |key: &str, label: &str| SidebarRow {
        key: key.to_owned(),
        label: label.to_owned(),
        color: None,
        text: String::new(),
        note: None,
        skill_part: None,
        source: None,
        negative: false,
        breakdown: None,
        scale: 1.0,
        lower_is_better: false,
    };
    let mut build = with_stats(
        Game::Poe1,
        &[
            ("Minion.Speed", 2.5),
            ("Minion.TriggerTime", 0.4),
            ("Speed", 4.),
        ],
    )?;
    build.sidebar.player = vec![vec![row("Speed", "Attack Rate")]];
    build.sidebar.minion = Some(vec![vec![row("Minion.Speed", "Effective Trigger Rate")]]);
    let groups = preview_stat_groups(&build, &[]);
    let speed = groups
        .iter()
        .flat_map(|group| &group.stats)
        .find(|stat| stat.key == "Speed")
        .ok_or("Speed shows")?;
    assert_eq!(speed.parts[0].text, "2.5");
    assert_eq!(speed.title.as_deref(), Some("Effective Trigger Rate"));
    Ok(())
}
