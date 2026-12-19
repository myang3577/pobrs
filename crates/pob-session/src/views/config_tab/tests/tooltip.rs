//! Tooltips, hover previews, and the damage type of boss skill presets.

use pob_build::{ConfigChoiceView, ConfigOptionView, ConfigSectionView};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};

use super::{TestResult, build, choice, option, saved, section, text, uses};
use crate::views::config_tab::selected_boss_preset;
use crate::views::config_tab::tooltip::{
    TooltipLine, TooltipTone, locked, preview_value, shown, tooltip_lines,
};
use crate::views::config_tab::visible::{CatalogRow, visible_sections};

fn damage_section() -> ConfigSectionView {
    ConfigSectionView {
        name: "Enemy Stats".to_owned(),
        column: Some(3),
        headings: Vec::new(),
        options: vec![
            ConfigOptionView {
                name: "presetBossSkills".to_owned(),
                choices: vec![
                    choice("None", text("None")),
                    ConfigChoiceView {
                        boss_damage_type: Some("Spell".to_owned()),
                        ..choice("Atziri Flameblast", text("Atziri Flameblast"))
                    },
                ],
                default: Some(text("None")),
                ..option("39", ConfigOptionKind::List)
            },
            ConfigOptionView {
                name: "enemyDamageType".to_owned(),
                choices: ["Average", "Physical", "Spell"]
                    .map(|value| choice(value, text(value)))
                    .to_vec(),
                default: Some(text("Average")),
                ..option("40", ConfigOptionKind::List)
            },
        ],
    }
}

#[test]
fn locks_the_enemy_damage_type_to_the_one_of_a_boss_skill_preset() -> TestResult {
    let sections = [damage_section()];
    let mut build = build()?;
    uses(&mut build, &["39", "40"]);
    saved(&mut build, "enemyDamageType", "Physical");
    let visible = visible_sections(&sections, &build, "", false);
    let rows: Vec<_> = visible[0]
        .rows
        .iter()
        .filter_map(|row| match row {
            CatalogRow::Option(option) => Some(option),
            CatalogRow::Heading(_) => None,
        })
        .collect();
    let damage = rows[1];
    assert_eq!(selected_boss_preset(&sections, &build), None);
    assert!(!locked(damage.row.option, None));
    assert_eq!(shown(damage, None), "Physical");
    saved(&mut build, "presetBossSkills", "Atziri Flameblast");
    let preset = selected_boss_preset(&sections, &build);
    assert_eq!(
        preset.map(|choice| choice.label.as_str()),
        Some("Atziri Flameblast")
    );
    assert!(locked(damage.row.option, preset));
    assert_eq!(shown(damage, preset), "Spell");
    Ok(())
}

#[test]
fn previews_the_other_state_of_a_checkbox_and_a_pointed_list_entry() -> TestResult {
    let check = section("General", vec![option("12", ConfigOptionKind::Check)]);
    let sections = [damage_section()];
    let mut build = build()?;
    uses(&mut build, &["12", "39", "40"]);
    let check_rows = visible_sections(std::slice::from_ref(&check), &build, "", false);
    let CatalogRow::Option(onslaught) = &check_rows[0].rows[0] else {
        return Err("missing check row".into());
    };
    assert_eq!(
        preview_value(onslaught, "false", None),
        Some(ConfigOptionValue::Bool(true))
    );
    let list_rows = visible_sections(&sections, &build, "", false);
    let CatalogRow::Option(damage) = &list_rows[0].rows[1] else {
        return Err("missing list row".into());
    };
    let spell = &damage.row.option.choices[2];
    let average = &damage.row.option.choices[0];
    assert_eq!(
        preview_value(damage, "Average", Some(spell)),
        Some(text("Spell"))
    );
    assert_eq!(preview_value(damage, "Average", Some(average)), None);
    assert_eq!(preview_value(damage, "Average", None), None);
    build.visible_config_options.clear();
    saved(&mut build, "option12", "true");
    let invalid_rows = visible_sections(std::slice::from_ref(&check), &build, "", false);
    let CatalogRow::Option(invalid) = &invalid_rows[0].rows[0] else {
        return Err("missing invalid row".into());
    };
    assert!(invalid.invalid);
    assert_eq!(preview_value(invalid, "true", None), None);
    Ok(())
}

#[test]
fn tooltips_name_the_help_sources_and_invalid_state() -> TestResult {
    let help = ConfigOptionView {
        tooltip: Some("At {full_life}% life, below {low_life_reserved}% reserved.".to_owned()),
        ..option("12", ConfigOptionKind::Check)
    };
    let mut build = build()?;
    build.stats.insert("FullLifePercentage".to_owned(), 90.);
    build.stats.remove("LowLifePercentage");
    build.config_condition_sources.insert(
        "12".to_owned(),
        vec!["Ring 1".to_owned(), "Tree".to_owned()],
    );
    assert_eq!(
        tooltip_lines(&help, true, &build, None),
        [
            TooltipLine {
                text: "At 90% life, below 50% reserved.".to_owned(),
                tone: TooltipTone::Plain
            },
            TooltipLine {
                text: "Already active from: Ring 1, Tree".to_owned(),
                tone: TooltipTone::Tip
            },
            TooltipLine {
                text: "This config option is conditional with missing source and is invalid."
                    .to_owned(),
                tone: TooltipTone::Danger
            },
        ]
    );
    let pointed = ConfigChoiceView {
        tooltip: Some("Choice help".to_owned()),
        ..choice("Spell", text("Spell"))
    };
    build.config_condition_sources.clear();
    assert_eq!(
        tooltip_lines(&help, false, &build, Some(&pointed)),
        [TooltipLine {
            text: "Choice help".to_owned(),
            tone: TooltipTone::Plain
        }]
    );
    Ok(())
}
