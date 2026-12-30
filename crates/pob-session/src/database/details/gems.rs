//! The details of a gem: its tooltip, its levels, and the gems that go with it.

use pob_build::{GameData, GemPick, gem_supports, gem_tooltip, skill_cost};
use pob_core::Game;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};
use pob_format::localize_number;

use super::{DetailSection, EntryCard, EntryDetails, GemCard, SectionBody, Table, quality};
use crate::database::DatabaseCategory;
use crate::{BuildSession, SessionError};

pub(super) fn gem(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let data = &game_data.data;
    let options = session.list_gems(data.game)?;
    let Some(option) = options.iter().find(|gem| gem.gem_id == key) else {
        return Ok(None);
    };
    let pick = GemPick {
        name: &option.name,
        gem_id: Some(&option.gem_id),
        skill_id: Some(&option.skill_id),
    };
    let tooltip = gem_tooltip(game_data, &pick, option.default_level, 0)?;
    let skill = data.skill_by_id(&option.skill_id);
    let max_level = skill
        .and_then(|skill| skill.levels.last())
        .map_or(option.default_level, |row| row.level);

    let gem = data.gem_by_id(key);
    let partners = options
        .iter()
        .filter(|other| other.is_support != option.is_support)
        .filter(|other| {
            let Some((gem, other)) = gem.zip(data.gem_by_id(&other.gem_id)) else {
                return false;
            };
            gem_supports(data, gem, other) || gem_supports(data, other, gem)
        })
        .map(|other| (other.gem_id.clone(), other.name.clone()));
    let title = if option.is_support {
        "Supported skills"
    } else {
        "Support gems"
    };
    let sections = [
        quality::gem_section(game_data, key)?,
        skill.and_then(|skill| levels(data, skill)),
        DetailSection::links(title, DatabaseCategory::Gems, partners),
    ];
    Ok(Some(EntryDetails {
        card: EntryCard::Gem(Box::new(GemCard {
            name: option.name.clone(),
            gem_id: option.gem_id.clone(),
            skill_id: option.skill_id.clone(),
            level: option.default_level,
            max_level,
            tooltip,
        })),
        sections: sections.into_iter().flatten().collect(),
    }))
}

/// `value` with at most two decimals, as the number format of the user shows it.
pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.2}");
    localize_number(text.trim_end_matches('0').trim_end_matches('.'))
}

/// A column of the level table: its name and the cell of a level. `None` when the level has no
/// value.
type Column<'a> = (
    &'static str,
    Box<dyn Fn(&SkillLevelDef) -> Option<String> + 'a>,
);

/// The values of each level of `skill`. A column without a value does not show. `None` for a gem
/// with one level.
fn levels(data: &GameDataBundle, skill: &SkillDef) -> Option<DetailSection> {
    if skill.levels.len() < 2 {
        return None;
    }
    let percent = |value: Option<f64>| value.map(|value| format!("{}%", number(value)));
    let set = skill.stat_sets.first();
    let set_row =
        move |level: u32| set.and_then(|set| set.levels.iter().find(|row| row.level == level));
    let critical_chance = match data.game {
        Game::Poe1 => "Critical strike chance",
        Game::Poe2 => "Critical hit chance",
    };
    let columns: [Column<'_>; 7] = [
        (
            "Required level",
            Box::new(|row| Some(row.level_requirement.to_string())),
        ),
        ("Cost", Box::new(|row| skill_cost(data, row))),
        (
            "Cost multiplier",
            Box::new(move |row| percent(row.mana_multiplier.map(|more| more + 100.0))),
        ),
        (
            "Base damage",
            Box::new(move |row| {
                let of_set = set_row(row.level).and_then(|row| row.base_multiplier);
                percent(of_set.or(row.base_multiplier).map(|value| value * 100.0))
            }),
        ),
        (
            "Added damage",
            Box::new(move |row| percent(row.damage_effectiveness.map(|value| value * 100.0))),
        ),
        (
            critical_chance,
            Box::new(move |row| {
                let of_set = set_row(row.level).and_then(|row| row.crit_chance);
                percent(of_set.or(row.crit_chance))
            }),
        ),
        (
            "Cooldown",
            Box::new(|row| row.cooldown.map(|seconds| format!("{} s", number(seconds)))),
        ),
    ];
    let shown: Vec<&Column<'_>> = columns
        .iter()
        .filter(|(_, cell)| skill.levels.iter().any(|row| cell(row).is_some()))
        .collect();
    let rows = skill.levels.iter().map(|row| {
        std::iter::once(row.level.to_string())
            .chain(shown.iter().map(|(_, cell)| cell(row).unwrap_or_default()))
            .collect()
    });
    Some(DetailSection {
        title: "Levels".to_owned(),
        body: SectionBody::Table(Table {
            columns: std::iter::once("Level")
                .chain(shown.iter().map(|(name, _)| *name))
                .collect(),
            rows: rows.collect(),
        }),
    })
}
