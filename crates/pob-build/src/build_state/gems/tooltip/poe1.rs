//! The `PoE` 1 gem tooltip (`GemTooltip.lua`, `AddGemTooltip` and `addCommonGemInfo`).

use std::collections::BTreeMap;

use pob_core::breakdown::lua_format;
use pob_core::skills::gem_state::GemBonusSource;
use pob_data_gen::game_data::{CostDef, SkillDef, SkillLevelDef};

use super::costs::{cost_text, poe1_reservation_text};
use super::lines::{GemLineStyle, GemTextColor, GemTooltipLine, Lines, span};
use super::usage::{cooldown_line, use_lines};
use super::{GemInstance, TooltipData, level_at, two_places};

/// What `addCommonGemInfo` adds besides the effect lines.
struct Parts<'a> {
    /// Adds the level lines.
    level: bool,
    /// Adds the quality lines and the requirements.
    requirements: bool,
    /// A support skill whose stats add to the stats of the effect (`mergeStatsFrom`).
    merge: Option<&'a SkillDef>,
}

/// The lines of the `PoE` 1 tooltip of `instance`.
pub(super) fn lines(data: &TooltipData<'_>, instance: &GemInstance<'_>) -> Vec<GemTooltipLine> {
    let mut lines = Lines::default();
    let primary = instance.skill;
    let secondary = instance
        .gem
        .and_then(|gem| gem.secondary_granted_effect_id.as_deref())
        .and_then(|id| data.skill(id));
    let secondary_name = instance
        .gem
        .and_then(|gem| gem.secondary_effect_name.as_deref());
    let tags = instance.gem.map_or("", |gem| gem.tag_string.as_str());
    match secondary {
        // Upstream reads `gemData.VaalGem`, which no gem has, so the granted effect is first.
        Some(secondary) if !secondary.is_support || secondary_name.is_some() => {
            lines.text(GemLineStyle::Title, GemTextColor::Gem, &primary.name);
            lines.separator();
            lines.text(GemLineStyle::Body, GemTextColor::Label, tags);
            let parts = Parts {
                level: true,
                requirements: true,
                merge: None,
            };
            common_info(&mut lines, data, instance, primary, &parts);
            lines.separator();
            let name = secondary_name.unwrap_or(&secondary.name);
            lines.text(GemLineStyle::Title, GemTextColor::Gem, name);
            lines.separator();
            let parts = Parts {
                level: false,
                requirements: false,
                merge: None,
            };
            common_info(&mut lines, data, instance, secondary, &parts);
        }
        _ => {
            lines.text(GemLineStyle::Title, GemTextColor::Gem, &primary.name);
            lines.separator();
            if primary.legacy {
                lines.text(GemLineStyle::Title, GemTextColor::Warning, "Legacy Gem");
                let text = "Gem only exists in Standard League";
                lines.text(GemLineStyle::Body, GemTextColor::Warning, text);
                lines.separator();
            }
            if instance.gem.is_some() {
                lines.text(GemLineStyle::Body, GemTextColor::Label, tags);
            }
            let parts = Parts {
                level: true,
                requirements: true,
                merge: secondary.filter(|secondary| secondary.is_support),
            };
            common_info(&mut lines, data, instance, primary, &parts);
        }
    }
    if !primary.flavor_text.is_empty() {
        lines.separator();
        for line in &primary.flavor_text {
            lines.text(GemLineStyle::Italic, GemTextColor::Unique, line);
        }
    }
    lines.finish()
}

/// `%+d` of a bonus, in the color of a bonus or of a malus.
fn bonus_span(amount: i32, text: &str) -> Vec<super::GemTextSpan> {
    let color = if amount > 0 {
        GemTextColor::Magic
    } else {
        GemTextColor::Warning
    };
    vec![span(color, format!("{amount:+}{text}"))]
}

const LEVEL_SOURCES: [(GemBonusSource, &str); 3] = [
    (GemBonusSource::Item, "Item"),
    (GemBonusSource::Global, "Global Modifiers"),
    (GemBonusSource::Supports, "Supports"),
];

const QUALITY_SOURCES: [(GemBonusSource, &str); 4] = [
    (GemBonusSource::Item, "Item"),
    (GemBonusSource::Global, "Global Modifiers"),
    (GemBonusSource::Supports, "Supports"),
    (GemBonusSource::Socket, "Socket Colour"),
];

fn level_lines(lines: &mut Lines, instance: &GemInstance<'_>) {
    let max = if instance.at_max_level() {
        " (Max)"
    } else {
        ""
    };
    let bonuses: Vec<(i32, &str)> = LEVEL_SOURCES
        .iter()
        .map(|(source, name)| (instance.level_bonus(*source), *name))
        .collect();
    if bonuses.iter().all(|(amount, _)| *amount == 0) {
        lines.labeled("Level: ", format!("{}{max}", instance.level));
        return;
    }
    let display = instance.display_level();
    lines.push(
        GemLineStyle::Body,
        vec![
            span(GemTextColor::Label, "Level: "),
            span(GemTextColor::Magic, display.to_string()),
        ],
    );
    let gem_levels = format!("{} Levels from Gem{max}", instance.level);
    lines.text(GemLineStyle::Body, GemTextColor::Normal, &gem_levels);
    for (amount, name) in &bonuses {
        if *amount != 0 {
            lines.push(
                GemLineStyle::Body,
                bonus_span(*amount, &format!(" Levels from {name}")),
            );
        }
    }
    let total = bonuses
        .iter()
        .fold(i64::from(instance.level), |sum, (amount, _)| {
            sum + i64::from(*amount)
        });
    if i64::from(display) != total {
        let limited = format!("Limited to Level {display}");
        lines.text(GemLineStyle::Body, GemTextColor::Label, &limited);
    }
}

fn quality_lines(lines: &mut Lines, instance: &GemInstance<'_>) {
    if instance.quality > 0 {
        lines.push(
            GemLineStyle::Body,
            vec![
                span(GemTextColor::Label, "Quality: +"),
                span(GemTextColor::Magic, format!("{}%", instance.quality)),
            ],
        );
    }
    for (source, name) in QUALITY_SOURCES {
        let amount = instance.quality_bonus(source);
        if amount != 0 {
            lines.push(
                GemLineStyle::Body,
                bonus_span(amount, &format!("% Quality from {name}")),
            );
        }
    }
}

fn support_lines(lines: &mut Lines, costs: &[CostDef], row: &SkillLevelDef) {
    if let Some(multiplier) = row.mana_multiplier {
        let text = format!("{}%", lua_format::d(multiplier + 100.0));
        lines.labeled("Cost & Reservation Multiplier: ", text);
    }
    if let Some(reservation) = poe1_reservation_text(costs, row) {
        lines.labeled("Reservation Override: ", reservation);
    }
    cooldown_line(lines, row);
}

fn active_lines(
    lines: &mut Lines,
    (instance, costs): (&GemInstance<'_>, &[CostDef]),
    skill: &SkillDef,
    row: &SkillLevelDef,
) {
    if let Some(reservation) = poe1_reservation_text(costs, row) {
        lines.labeled("Reservation: ", reservation);
    }
    if let Some(cost) = cost_text(costs, row) {
        lines.labeled("Cost: ", cost);
    }
    cooldown_line(lines, row);
    use_lines(lines, instance, (skill, row), true);
    if let Some(chance) = row.crit_chance {
        let text = format!("{}%", two_places(chance));
        lines.labeled("Critical Strike Chance: ", text);
    }
    if let Some(effectiveness) = row.damage_effectiveness {
        let text = format!("{}%", lua_format::d(effectiveness * 100.0));
        lines.labeled("Effectiveness of Added Damage: ", text);
    }
}

/// Upstream `addCommonGemInfo`.
fn common_info(
    lines: &mut Lines,
    data: &TooltipData<'_>,
    instance: &GemInstance<'_>,
    skill: &SkillDef,
    parts: &Parts<'_>,
) {
    let level = instance.display_level();
    let empty = SkillLevelDef::default();
    let row = level_at(skill, level).unwrap_or(&empty);
    if parts.level {
        level_lines(lines, instance);
    }
    let costs = data.costs();
    if skill.is_support {
        support_lines(lines, costs, row);
    } else {
        active_lines(lines, (instance, costs), skill, row);
    }
    if parts.requirements {
        quality_lines(lines, instance);
    }
    lines.separator();
    if parts.requirements {
        data.add_requirements(lines, instance, skill);
    }
    if let Some(description) = &skill.description {
        lines.text(GemLineStyle::Body, GemTextColor::Gem, description);
    }
    lines.separator();
    let Some(set) = skill.stat_sets.first() else {
        return;
    };
    let quality = instance.display_quality();
    let mut stats = data.instance_stats(skill, set, level, quality, false);
    if let Some(merge) = parts.merge
        && let Some(merge_set) = merge.stat_sets.first()
    {
        for (stat, value) in data.instance_stats(merge, merge_set, level, quality, false) {
            *stats.entry(stat).or_insert(0.0) += value;
        }
    }
    let scope = set.stat_description_scope.as_deref().unwrap_or_default();
    let described = data.describe(&stats, scope, false);
    let maps: [&BTreeMap<_, _>; 2] = [&set.stat_map, data.skill_stat_map()];
    lines.stats(described, |_| GemTextColor::Magic, maps);
}
