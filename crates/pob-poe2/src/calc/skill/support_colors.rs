//! Modifiers for each support gem of a color that a skill has (`CalcOffence.lua:979-1015`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};
use pob_data_gen::game_data::{GameDataBundle, GemDef};

use super::{MainSkill, gem_def, link_supports};

/// Index of the color of a support gem: red, green, or blue.
pub(in crate::calc) fn support_color(gem: &GemDef) -> Option<usize> {
    let requirements = [gem.req_str, gem.req_dex, gem.req_int];
    let highest = requirements.into_iter().max().filter(|value| *value > 0)?;
    requirements.iter().position(|value| *value == highest)
}

/// Modifiers that the player has for each flag value.
const COLOR_STATS: [(&str, &[&str]); 3] = [
    ("SkillDamageIncreasedPerRedSupport", &["Damage"]),
    (
        "SkillSpeedIncreasedPerGreenSupport",
        &["Speed", "WarcrySpeed", "TotemPlacementSpeed"],
    ),
    ("SkillCritChanceIncreasedPerBlueSupport", &["CritChance"]),
];

/// Modifiers of `main` for the colors of the support gems that support it.
pub(in crate::calc) fn support_color_mods(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    db: &dyn ModStore,
) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    let values = COLOR_STATS.map(|(flag, _)| {
        db.tabulate(Some(ModType::Flag), &[flag], &cfg)
            .into_iter()
            .find_map(|entry| match entry.value {
                ModValue::Number(value) => Some((value, entry.source_mod.source)),
                _ => None,
            })
    });
    if values.iter().all(Option::is_none) {
        return Vec::new();
    }
    let mut types: BTreeSet<String> = main.skill.skill_types.iter().cloned().collect();
    let mut counts = [0.0; 3];
    for (_, gem) in link_supports(main.group_gems, data, main.skill, &mut types) {
        if let Some(color) = gem_def(data, gem).and_then(support_color) {
            counts[color] += 1.0;
        }
    }
    let mut mods = Vec::new();
    for (((_, stats), count), value) in COLOR_STATS.iter().zip(counts).zip(values) {
        let Some((value, source)) = value else {
            continue;
        };
        for stat in *stats {
            let mut modifier = Mod::number(stat, ModType::Inc, count * value);
            modifier.source.clone_from(&source);
            mods.push(modifier);
        }
    }
    mods
}
