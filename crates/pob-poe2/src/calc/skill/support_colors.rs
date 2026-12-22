//! Modifiers for each support gem of a color that a skill has (`CalcOffence.lua:979-1015`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};
use pob_data_gen::game_data::{GameDataBundle, GemColor};

use super::supports::support_candidates;
use super::{MainSkill, gem_def};

/// Index of the color of a support gem: red (0), green (1), or blue (2), from the exported
/// granted effect color (`SkillDef::color`).
pub(in crate::calc) const fn support_color(color: Option<GemColor>) -> Option<usize> {
    match color {
        Some(GemColor::Red) => Some(0),
        Some(GemColor::Green) => Some(1),
        Some(GemColor::Blue) => Some(2),
        Some(GemColor::White) | None => None,
    }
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
    let mut counts = [0.0; 3];
    // Upstream counts the support list before it filters which effects can support this skill.
    for (_, gem) in support_candidates(main.group_gems, data) {
        let color = gem_def(data, gem)
            .and_then(|gem| data.skill_for_gem(gem))
            .and_then(|skill| skill.color);
        if let Some(index) = support_color(color) {
            counts[index] += 1.0;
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
