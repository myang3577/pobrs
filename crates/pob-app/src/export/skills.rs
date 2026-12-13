//! Serializes the skill sets of a build to `PoB` XML.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, GemSpec, MinionChoice, MinionChoiceNames, SkillGroup, SkillSet, part_key,
};

use crate::element::Element;

pub(super) fn skills_element(doc: &BuildDocument) -> Element {
    let options = &doc.gem_options;
    Element::new("Skills")
        .attr("activeSkillSet", doc.active_skill_set)
        .attr("defaultGemLevel", options.default_gem_level.as_str())
        .attr("defaultGemQuality", options.default_gem_quality)
        .attr("sortGemsByDPS", options.sort_gems_by_dps)
        .attr(
            "showSupportGemTypes",
            options.show_support_gem_types.as_str(),
        )
        .attr(
            "sortGemsByDPSField",
            options.sort_gems_by_dps_field.as_str(),
        )
        .attr("showLegacyGems", options.show_legacy_gems)
        .children(
            doc.skill_sets
                .iter()
                .map(|set| skill_set_element(doc.game, set)),
        )
}

fn skill_set_element(game: Game, set: &SkillSet) -> Element {
    Element::new("SkillSet")
        .attr("id", set.id)
        .attr_opt("title", set.title.as_ref())
        .children(set.groups.iter().map(|group| group_element(game, group)))
        .unmodelled(&set.unmodelled)
}

fn group_element(game: Game, group: &SkillGroup) -> Element {
    let sets = (game == Game::Poe2).then_some(group.weapon_sets);
    Element::new("Skill")
        .attr_opt("slot", group.slot.as_ref())
        .attr("enabled", group.enabled)
        .attr_opt("label", group.label.as_ref())
        .attr_opt("source", group.source.as_ref())
        .attr_opt("imbuedSupport", group.imbued_support.as_ref())
        .attr("mainActiveSkill", group.main_active_skill)
        .attr("mainActiveSkillCalcs", group.main_active_skill_calcs)
        .attr("includeInFullDPS", group.include_in_full_dps)
        .attr_opt("groupCount", group.group_count.as_ref())
        .attr_opt("set1", sets.map(|s| s.set1).as_ref())
        .attr_opt("set2", sets.map(|s| s.set2).as_ref())
        .attr_opt("set3", sets.map(|s| s.set3).as_ref())
        .children(group.gems.iter().map(gem_element))
        .unmodelled(&group.unmodelled)
}

fn gem_element(gem: &GemSpec) -> Element {
    let [main, calcs] = gem.minion_choices();
    Element::new("Gem")
        .attr("nameSpec", &gem.name_spec)
        .attr_opt("skillId", gem.skill_id.as_ref())
        .attr_opt("gemId", gem.gem_id.as_ref())
        .attr_opt("variantId", gem.variant_id.as_ref())
        .attr_opt("level", gem.level.as_ref())
        .attr_opt(
            "corruptLevel",
            (gem.corrupt_level != 0).then_some(&gem.corrupt_level),
        )
        .attr_opt("corrupted", gem.corrupted.then_some(&gem.corrupted))
        .attr_opt("quality", gem.quality.as_ref())
        .attr_opt("qualityId", gem.quality_id.as_ref())
        .attr("enabled", gem.enabled)
        .attr("count", gem.count)
        .attr("enableGlobal1", gem.enable_global1)
        .attr("enableGlobal2", gem.enable_global2)
        .attr_opt("skillPart", gem.skill_part.as_ref())
        .attr_opt("skillPartCalcs", gem.calcs.skill_part.as_ref())
        .attr_opt(main.0.minion, main.1.minion.as_ref())
        .attr_opt(main.0.skill, main.1.skill.as_ref())
        .attr_opt(calcs.0.minion, calcs.1.minion.as_ref())
        .attr_opt(calcs.0.skill, calcs.1.skill.as_ref())
        .attr_opt("skillMinionItemSet", gem.skill_minion_item_set.as_ref())
        .attr_opt(
            "skillMinionItemSetCalcs",
            gem.calcs.skill_minion_item_set.as_ref(),
        )
        .attr_opt("skillMineCount", gem.skill_mine_count.as_ref())
        .attr_opt("skillMineCountCalcs", gem.calcs.skill_mine_count.as_ref())
        .attr_opt("skillStageCount", gem.skill_stage_count.as_ref())
        .attr_opt("skillStageCountCalcs", gem.calcs.skill_stage_count.as_ref())
        .children(stat_sets(gem, "StatSetIndex", &gem.stat_set_indexes))
        .children(stat_sets(
            gem,
            "StatSetCalcsIndex",
            &gem.calcs.stat_set_indexes,
        ))
        .children(minion_stat_sets(gem, main))
        .children(minion_stat_sets(gem, calcs))
        .unmodelled(&gem.unmodelled)
}

fn stat_sets<'a>(
    gem: &'a GemSpec,
    name: &'static str,
    indexes: &'a BTreeMap<String, u32>,
) -> impl Iterator<Item = Element> + 'a {
    indexes.iter().map(move |(effect, index)| {
        Element::new(name)
            .attr("grantedEffect", effect)
            .attr("index", index)
            .unmodelled_part(&gem.unmodelled, &part_key(name, effect))
    })
}

fn minion_stat_sets<'a>(
    gem: &'a GemSpec,
    (names, choice): (MinionChoiceNames, &'a MinionChoice),
) -> impl Iterator<Item = Element> + 'a {
    choice.stat_sets.iter().map(move |(effect, indexes)| {
        Element::new(names.stat_sets)
            .attr("grantedEffect", effect)
            .children(indexes.iter().map(|(skill, set)| {
                Element::new("MinionSkillIndexMap")
                    .attr("skillIndex", skill)
                    .attr("statSetIndex", set)
            }))
            .unmodelled_part(&gem.unmodelled, &part_key(names.stat_sets, effect))
    })
}
