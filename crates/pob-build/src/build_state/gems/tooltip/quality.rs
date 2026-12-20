//! The tooltip of the quality of a gem (`SkillsTab.lua`, `slot.quality.tooltipFunc`): the
//! quality stats of each skill of the gem at +20% quality. The calculation adds the stat
//! changes of quality 20 below it.

use std::collections::BTreeMap;

use pob_data_gen::game_data::{QualityStatDef, SkillDef, StatSetDef};

use super::lines::{GemLineStyle, GemTextColor, GemTooltipLine, Lines};
use super::{GemInstance, TooltipData};

/// The quality that the tooltip describes, as upstream.
const PREVIEW_QUALITY: f64 = 20.0;

/// The title and the quality stat lines of one skill.
fn skill_lines(
    lines: &mut Lines,
    data: &TooltipData<'_>,
    (skill, title): (&SkillDef, &str),
    stat_set: for<'s> fn(&'s SkillDef, &QualityStatDef) -> Option<&'s StatSetDef>,
    (quality, include_alt_quality): (bool, bool),
) {
    lines.text(GemLineStyle::Title, GemTextColor::Gem, title);
    lines.text(GemLineStyle::Body, GemTextColor::Normal, "At +20% Quality:");
    let base = skill
        .quality_stats
        .iter()
        .map(|stat| (stat, GemTextColor::Magic));
    let alt = if include_alt_quality {
        skill.alt_quality_stats.as_slice()
    } else {
        &[]
    }
    .iter()
    .map(|stat| (stat, GemTextColor::Enchanted));
    for (stat, color) in base.chain(alt) {
        let Some(set) = stat_set(skill, stat) else {
            continue;
        };
        let stats = BTreeMap::from([(stat.stat.clone(), stat.per_quality * PREVIEW_QUALITY)]);
        let scope = set.stat_description_scope.as_deref().unwrap_or_default();
        let described = data.describe(&stats, scope, quality);
        lines.stats(described, |_| color, [&set.stat_map, data.skill_stat_map()]);
    }
}

/// The only stat set of a `PoE` 1 skill.
fn first_set<'s>(skill: &'s SkillDef, _: &QualityStatDef) -> Option<&'s StatSetDef> {
    skill.stat_sets.first()
}

/// The first stat set that a `PoE` 2 quality stat applies to, or the first stat set.
fn indexed_set<'s>(skill: &'s SkillDef, stat: &QualityStatDef) -> Option<&'s StatSetDef> {
    let index = stat.stat_set_indexes.first().copied().unwrap_or(0);
    let index = usize::try_from(index).unwrap_or(0);
    skill
        .stat_sets
        .get(index)
        .or_else(|| skill.stat_sets.first())
}

/// The `PoE` 1 lines: the granted effect, then the second skill of the gem.
pub(super) fn poe1_lines(
    data: &TooltipData<'_>,
    instance: &GemInstance<'_>,
) -> Vec<GemTooltipLine> {
    let mut lines = Lines::default();
    let secondary = instance
        .gem
        .and_then(|gem| gem.secondary_granted_effect_id.as_deref())
        .and_then(|id| data.skill(id));
    let skills = std::iter::once(instance.skill).chain(secondary);
    for skill in skills.filter(|skill| !skill.quality_stats.is_empty()) {
        skill_lines(
            &mut lines,
            data,
            (skill, &skill.name),
            first_set,
            (false, false),
        );
        lines.separator();
    }
    lines.finish()
}

/// The `PoE` 2 lines: the granted effect, then the additional skills of the gem. Each stat
/// uses the description scope of its first stat set.
pub(super) fn poe2_lines(
    data: &TooltipData<'_>,
    instance: &GemInstance<'_>,
) -> Vec<GemTooltipLine> {
    let mut lines = Lines::default();
    let include_alt = instance.include_alt_quality;
    let additional = instance
        .gem
        .map_or(&[][..], |gem| gem.additional_granted_effect_ids.as_slice());
    let skills =
        std::iter::once(instance.skill).chain(additional.iter().filter_map(|id| data.skill(id)));
    let has_quality = |skill: &&SkillDef| {
        !skill.quality_stats.is_empty() || (include_alt && !skill.alt_quality_stats.is_empty())
    };
    for skill in skills.filter(has_quality) {
        lines.separator();
        let first_label = skill.stat_sets.first().and_then(|set| set.label.as_deref());
        let title = if skill.name.is_empty() {
            first_label.unwrap_or_default()
        } else {
            &skill.name
        };
        skill_lines(
            &mut lines,
            data,
            (skill, title),
            indexed_set,
            (true, include_alt),
        );
    }
    lines.finish()
}
