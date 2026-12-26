//! The `PoE` 2 gem tooltip (`GemTooltip.lua`, `AddGemTooltip`, `addGrantedEffectInfo`, and
//! `addStatSetInfo`). Upstream indents most lines with three spaces, which the view does not need.

use std::collections::BTreeMap;

use pob_core::breakdown::lua_format;
use pob_core::skills::gem_state::GemBonusSource;
use pob_data_gen::game_data::{CostDef, GemDef, SkillDef, SkillLevelDef, StatSetDef};

use super::costs::cost_text;
use super::lines::{GemLineStyle, GemTextColor, GemTooltipLine, Lines, span};
use super::usage::{cooldown_line, use_lines};
use super::{GemInstance, TooltipData, level_at, two_places};

/// The hint of the build planner note of a gem of a skill group.
const NOTE_HINT: &str = "Right-click to add a build note (PoE2 .build export)";

/// The lines of the `PoE` 2 tooltip of `instance`.
pub(super) fn lines(data: &TooltipData<'_>, instance: &GemInstance<'_>) -> Vec<GemTooltipLine> {
    let mut lines = Lines::default();
    let skill = instance.skill;
    let gem = instance.gem;
    let name = gem.map_or(&skill.name, |gem| &gem.name);
    lines.text(GemLineStyle::Title, GemTextColor::Gem, name);
    if let Some(gem_type) = gem.and_then(|gem| gem.gem_type.as_deref()) {
        lines.text(GemLineStyle::Body, GemTextColor::Label, gem_type);
    }
    lines.separator();
    if skill.legacy {
        lines.text(GemLineStyle::Body, GemTextColor::Warning, "Legacy Gem");
        let text = "Gem only exists in Standard League";
        lines.text(GemLineStyle::Body, GemTextColor::Warning, text);
    }
    if let Some(tags) = gem
        .map(|gem| gem.tag_string.as_str())
        .filter(|tags| !tags.is_empty())
    {
        lines.tags(tags);
    }
    if let Some(family) = gem.and_then(|gem| gem.gem_family.as_deref()) {
        lines.labeled("Category: ", family);
    }
    effect_info(&mut lines, data, instance, skill, true);
    effect_stats(&mut lines, data, instance, skill, false);
    let additional = gem.map_or(&[][..], |gem| gem.additional_granted_effect_ids.as_slice());
    for effect in additional.iter().filter_map(|id| data.skill(id)) {
        if effect.is_support {
            effect_stats(&mut lines, data, instance, effect, true);
            continue;
        }
        if !effect.name.is_empty() {
            lines.separator();
            lines.text(GemLineStyle::Title, GemTextColor::Gem, &effect.name);
        }
        lines.separator();
        effect_info(&mut lines, data, instance, effect, false);
        effect_stats(&mut lines, data, instance, effect, false);
    }
    if !skill.flavor_text.is_empty() {
        lines.separator();
        for line in &skill.flavor_text {
            lines.text(GemLineStyle::Italic, GemTextColor::Unique, line);
        }
    }
    if let Some(note) = &instance.note {
        lines.separator();
        lines.text(GemLineStyle::Body, GemTextColor::Tip, NOTE_HINT);
        if !note.is_empty() {
            lines.push(
                GemLineStyle::Body,
                vec![
                    span(GemTextColor::Normal, "Note: "),
                    span(GemTextColor::Normal, note),
                ],
            );
        }
    }
    lines.finish()
}

fn level_lines(lines: &mut Lines, instance: &GemInstance<'_>) {
    let max = if instance.at_max_level() {
        " (Max)"
    } else {
        ""
    };
    let own = i64::from(instance.level);
    let corruption = i64::from(instance.level_bonus(GemBonusSource::Corruption));
    let global = i64::from(instance.level_bonus(GemBonusSource::Global));
    let display = i64::from(instance.display_level());
    let total = display.max(own + corruption);
    if corruption != 0 || global > 0 || display - own - corruption > 0 {
        lines.push(
            GemLineStyle::Body,
            vec![
                span(GemTextColor::Label, "Level: "),
                span(GemTextColor::Magic, total.to_string()),
            ],
        );
        let text = format!("{own} Levels from Gem{max}");
        lines.text(GemLineStyle::Body, GemTextColor::Normal, &text);
    } else {
        lines.labeled("Level: ", format!("{total}{max}"));
    }
    if corruption != 0 {
        let text = format!("{corruption:+} Level from Corruption");
        lines.text(GemLineStyle::Body, GemTextColor::Magic, &text);
    }
    let supports = if global > 0 {
        let text = format!("+{global} Levels from Global Modifiers");
        lines.text(GemLineStyle::Body, GemTextColor::Magic, &text);
        total - own - corruption - global
    } else {
        total - own - corruption
    };
    if supports > 0 {
        let text = format!("+{supports} Levels from Supports");
        lines.text(GemLineStyle::Body, GemTextColor::Magic, &text);
    }
}

fn quality_lines(lines: &mut Lines, instance: &GemInstance<'_>) {
    let global = i64::from(instance.quality_bonus(GemBonusSource::Global));
    let own = i64::from(instance.quality);
    if own > 0 {
        lines.push(
            GemLineStyle::Body,
            vec![
                span(GemTextColor::Label, "Quality: "),
                span(GemTextColor::Magic, format!("+{own}%")),
            ],
        );
    }
    if global > 0 {
        let text = format!("+{global}% Quality from Global Modifiers");
        lines.text(GemLineStyle::Body, GemTextColor::Magic, &text);
    }
    let supports = i64::from(instance.display_quality()) - global - own;
    if supports > 0 {
        let text = format!("+{supports}% Quality from Supports");
        lines.text(GemLineStyle::Body, GemTextColor::Magic, &text);
    }
}

fn support_lines(lines: &mut Lines, row: &SkillLevelDef) {
    let reservation = row.reservation.get("reservationMultiplier").copied();
    let percent = |multiplier: f64| format!("{}%", lua_format::d(multiplier + 100.0));
    match (row.mana_multiplier, reservation) {
        (Some(cost), Some(reservation)) if cost.total_cmp(&reservation).is_eq() => {
            lines.labeled("Cost & Reservation Multiplier: ", percent(cost));
        }
        (_, Some(reservation)) => lines.labeled("Reservation Multiplier: ", percent(reservation)),
        (Some(cost), None) => lines.labeled("Cost Multiplier: ", percent(cost)),
        (None, None) => {}
    }
    if let Some(spirit) = row.reservation.get("spiritReservationFlat") {
        let text = format!("{} Spirit", lua_format::d(*spirit));
        lines.labeled("Additional Reservation: ", text);
    }
}

fn active_lines(lines: &mut Lines, costs: &[CostDef], row: &SkillLevelDef) {
    if let Some(spirit) = row.reservation.get("spiritReservationFlat") {
        lines.labeled(
            "Reservation: ",
            format!("{} Spirit", lua_format::d(*spirit)),
        );
    }
    if let Some(spirit) = row.reservation.get("spiritReservationPercent") {
        let text = format!("{}% Spirit", lua_format::f(*spirit, 1));
        lines.labeled("Reservation: ", text);
    }
    if let Some(cost) = cost_text(costs, row) {
        lines.labeled("Cost: ", cost);
    }
}

/// Upstream `addGrantedEffectInfo`. `first` is the granted effect of the gem, which shows the
/// level, the quality, and the requirements.
fn effect_info(
    lines: &mut Lines,
    data: &TooltipData<'_>,
    instance: &GemInstance<'_>,
    skill: &SkillDef,
    first: bool,
) {
    let empty = SkillLevelDef::default();
    let row = level_at(skill, instance.display_level()).unwrap_or(&empty);
    let gem = instance.gem;
    let lineage = gem.is_some_and(|gem| gem.is_lineage);
    if let Some(level) = gem.and_then(GemDef::uncut_support_level) {
        lines.labeled("Uncut Support Gem: ", format!("Level {level}"));
    } else if let Some(tier) = gem.and_then(|gem| gem.tier).filter(|tier| *tier > 0)
        && !lineage
        && !skill.hidden
    {
        lines.labeled("Tier: ", tier.to_string());
    }
    if first && !skill.is_support {
        level_lines(lines, instance);
    }
    let support_gem = gem.and_then(|gem| gem.gem_type.as_deref()) == Some("Support");
    if first && instance.display_quality() > 0 && !support_gem {
        quality_lines(lines, instance);
    }
    if skill.is_support {
        support_lines(lines, row);
    } else {
        active_lines(lines, data.costs(), row);
    }
    cooldown_line(lines, row);
    use_lines(lines, instance, (skill, row), !skill.hidden);
    if let Some(chance) = row.crit_chance {
        lines.labeled("Critical Hit Chance: ", format!("{}%", two_places(chance)));
    }
    if first {
        data.add_requirements(lines, instance, skill);
    }
    if let Some(weapons) = gem.and_then(|gem| gem.weapon_requirements.as_deref())
        && !skill.hidden
    {
        lines.labeled("Requires: ", weapons);
    }
    if let Some(description) = &skill.description {
        lines.separator();
        lines.text(GemLineStyle::Italic, GemTextColor::Description, description);
    }
    if instance.corrupted {
        lines.separator();
        lines.text(GemLineStyle::Body, GemTextColor::Negative, "Corrupted");
    }
}

/// Upstream `addEffectStats`: the lines of each stat set. `no_label` hides the stat set names.
fn effect_stats(
    lines: &mut Lines,
    data: &TooltipData<'_>,
    instance: &GemInstance<'_>,
    skill: &SkillDef,
    no_label: bool,
) {
    for (index, set) in skill.stat_sets.iter().enumerate() {
        stat_set_info(lines, data, instance, skill, (index, set), no_label);
    }
}

/// Upstream `addStatSetInfo`.
fn stat_set_info(
    lines: &mut Lines,
    data: &TooltipData<'_>,
    instance: &GemInstance<'_>,
    skill: &SkillDef,
    (index, set): (usize, &StatSetDef),
    no_label: bool,
) {
    let level = instance.display_level();
    let label = set.label.as_deref().unwrap_or_default();
    let named_first = index == 0 && label == skill.name;
    if !named_first && !label.is_empty() && !no_label {
        lines.separator();
        lines.text(GemLineStyle::Title, GemTextColor::Gem, label);
        lines.separator();
    }
    let row = set
        .levels
        .iter()
        .find(|row| row.level == level)
        .or_else(|| set.levels.first());
    if let Some(chance) = row.and_then(|row| row.crit_chance) {
        lines.labeled("Critical Hit Chance: ", format!("{}%", two_places(chance)));
    }
    if let Some(multiplier) = row.and_then(|row| row.base_multiplier) {
        let text = format!("{}%", lua_format::d(multiplier * 100.0));
        lines.labeled("Attack Damage: ", text);
    }
    if !no_label {
        lines.separator();
    }
    let stats = data.instance_stats(
        skill,
        set,
        level,
        instance.display_quality(),
        instance.include_alt_quality,
    );
    let scope = set.stat_description_scope.as_deref().unwrap_or_default();
    let described = data.describe(&stats, scope, false);
    let maps: [&BTreeMap<_, _>; 2] = [&set.stat_map, data.skill_stat_map()];
    let color = |stat: &str| {
        if instance.include_alt_quality
            && skill.alt_quality_stats.iter().any(|alt| alt.stat == stat)
        {
            GemTextColor::Enchanted
        } else {
            GemTextColor::Magic
        }
    };
    lines.stats(described, color, maps);
}
