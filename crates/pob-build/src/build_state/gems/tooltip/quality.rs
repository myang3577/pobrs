//! The tooltip of the quality of a gem (`SkillsTab.lua`, `slot.quality.tooltipFunc`): the
//! quality stats of each skill of the gem at +20% quality. The calculation adds the stat
//! changes of quality 20 below it.

use pob_data_gen::game_data::{GemDef, QualityStatDef, SkillDef, StatSetDef};
use pob_data_gen::stat_descriptions::StatLine;

use super::lines::{GemLineStyle, GemTextColor, GemTooltipLine, Lines};
use super::{GemInstance, TooltipData};
use crate::GameData;

/// The quality that the tooltip and [`gem_quality_effects`] describe, as upstream.
pub const PREVIEW_QUALITY: u32 = 20;

/// The description scope of gem effects that the scopes of a skill do not describe.
const GEM_SCOPE: &str = "gem_stat_descriptions";

/// The description of `stats` at [`PREVIEW_QUALITY`] in the scope `scope`.
fn described<'a>(
    data: &TooltipData<'_>,
    scope: &str,
    stats: impl IntoIterator<Item = &'a QualityStatDef>,
    quality: bool,
) -> Vec<StatLine> {
    let values = stats.into_iter().map(|stat| {
        let value = stat.per_quality * f64::from(PREVIEW_QUALITY);
        (stat.stat.clone(), value)
    });
    data.describe(&values.collect(), scope, quality)
}

fn scope_of(set: &StatSetDef) -> &str {
    set.stat_description_scope.as_deref().unwrap_or_default()
}

/// The title and the quality stat lines of one skill.
fn skill_lines(
    lines: &mut Lines,
    data: &TooltipData<'_>,
    (skill, title): (&SkillDef, &str),
    stat_set: for<'s> fn(&'s SkillDef, &QualityStatDef) -> Option<&'s StatSetDef>,
    (quality, include_alt_quality): (bool, bool),
) {
    lines.text(GemLineStyle::Title, GemTextColor::Gem, title);
    let heading = format!("At +{PREVIEW_QUALITY}% Quality:");
    lines.text(GemLineStyle::Body, GemTextColor::Normal, &heading);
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
        let text = described(data, scope_of(set), [stat], quality);
        lines.stats(text, |_| color, [&set.stat_map, data.skill_stat_map()]);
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

/// The skills of a `PoE` 2 gem that grants `skill`: `skill`, then the additional skills.
fn poe2_skills<'a>(
    data: &TooltipData<'a>,
    gem: Option<&'a GemDef>,
    skill: &'a SkillDef,
) -> impl Iterator<Item = &'a SkillDef> {
    let additional = gem.map_or(&[][..], |gem| gem.additional_granted_effect_ids.as_slice());
    std::iter::once(skill).chain(additional.iter().filter_map(|id| data.skill(id)))
}

/// The `PoE` 2 lines: the granted effect, then the additional skills of the gem. Each stat
/// uses the description scope of its first stat set.
pub(super) fn poe2_lines(
    data: &TooltipData<'_>,
    instance: &GemInstance<'_>,
) -> Vec<GemTooltipLine> {
    let mut lines = Lines::default();
    let include_alt = instance.include_alt_quality;
    let has_quality = |skill: &&SkillDef| {
        !skill.quality_stats.is_empty() || (include_alt && !skill.alt_quality_stats.is_empty())
    };
    for skill in poe2_skills(data, instance.gem, instance.skill).filter(has_quality) {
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

/// What the quality of a gem does for one of its skills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillQuality {
    /// The name of the skill, when it is an additional skill with its own name.
    pub skill: Option<String>,
    /// The effects, as text.
    pub lines: Vec<String>,
}

/// What [`PREVIEW_QUALITY`] does for the skills of a `PoE` 2 gem. A skill without an effect is not
/// there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GemQualityEffects {
    /// The effects that each gem has.
    pub normal: Vec<SkillQuality>,
    /// The effects that need [`GEMLING_QUALITY`](pob_poe2::calc::GEMLING_QUALITY).
    pub additional: Vec<SkillQuality>,
}

/// The quality effects of the `PoE` 2 gem `gem`.
#[must_use]
pub fn gem_quality_effects(game_data: &GameData, gem: &GemDef) -> GemQualityEffects {
    let data = TooltipData {
        game_data,
        ruthless: false,
    };
    let Some(granted) = data.skill(&gem.granted_effect_id) else {
        return GemQualityEffects::default();
    };
    let effects = |stats_of: fn(&SkillDef) -> &[QualityStatDef]| {
        let mut effects = Vec::new();
        for skill in poe2_skills(&data, Some(gem), granted) {
            // The name of a skill that the player does not see is its ID.
            let is_named = !skill.name.is_empty() && skill.name != skill.id;
            let is_other = skill.id != granted.id && skill.name != gem.name;
            let effect = SkillQuality {
                skill: (is_named && is_other).then(|| skill.name.clone()),
                lines: effect_lines(&data, skill, stats_of(skill)),
            };
            if !effect.lines.is_empty() && !effects.contains(&effect) {
                effects.push(effect);
            }
        }
        effects
    };
    GemQualityEffects {
        normal: effects(|skill| &skill.quality_stats),
        additional: effects(|skill| &skill.alt_quality_stats),
    }
}

/// The text of the quality stats `stats` of `skill`. The stats of one scope are described
/// together, because the client can have one description for more than one of them.
fn effect_lines(data: &TooltipData<'_>, skill: &SkillDef, stats: &[QualityStatDef]) -> Vec<String> {
    let mut scopes: Vec<(&str, Vec<&QualityStatDef>)> = Vec::new();
    for stat in stats {
        let Some(scope) = describing_scope(data, skill, stat) else {
            continue;
        };
        match scopes.iter_mut().find(|(known, _)| *known == scope) {
            Some((_, of_scope)) => of_scope.push(stat),
            None => scopes.push((scope, vec![stat])),
        }
    }
    let mut lines = Vec::new();
    for (scope, stats) in scopes {
        for line in described(data, scope, stats, true) {
            lines.extend(line.text.lines().map(str::to_owned));
        }
    }
    lines
}

/// The first scope that describes `stat`: of the stat sets that it applies to, else [`GEM_SCOPE`].
fn describing_scope<'s>(
    data: &TooltipData<'_>,
    skill: &'s SkillDef,
    stat: &QualityStatDef,
) -> Option<&'s str> {
    let applies =
        |index| stat.stat_set_indexes.is_empty() || stat.stat_set_indexes.contains(&index);
    let of_sets = (0..)
        .zip(&skill.stat_sets)
        .filter(|(index, _)| applies(*index))
        .map(|(_, set)| scope_of(set));
    of_sets
        .chain([GEM_SCOPE])
        .find(|scope| !described(data, scope, [stat], true).is_empty())
}
