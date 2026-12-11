//! Serializes a build to `PoB` XML. It is the inverse of `BuildDocument::parse`.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, BuildMeta, ConfigInput, ConfigSet, GemSpec, ItemSet, RawItem, SkillGroup,
    SkillSet, TreeSpec,
};
use pob_core::tree_url::{TreeUrlError, encode_tree_url_excluding};
use pob_data_gen::tree::PassiveTreeData;

use crate::element::Element;
use crate::state::is_start_node;
use crate::{AppError, GameBundle, UnifiedCalcOutput};

/// Standard `PoB` `<PlayerStat>` keys refreshed on XML and share-code export.
const EXPORT_PLAYER_STATS: &[&str] = &[
    "AverageDamage",
    "AverageHit",
    "Speed",
    "PreEffectiveCritChance",
    "CritChance",
    "CritMultiplier",
    "HitChance",
    "TotalDPS",
    "TotalDot",
    "TotalDotDPS",
    "BleedDPS",
    "IgniteDPS",
    "PoisonDPS",
    "ImpaleDPS",
    "CullingDPS",
    "CombinedDPS",
    "FullDPS",
    "FullDotDPS",
    "Str",
    "Dex",
    "Int",
    "ReqStr",
    "ReqDex",
    "ReqInt",
    "TotalEHP",
    "PhysicalMaximumHitTaken",
    "FireMaximumHitTaken",
    "ColdMaximumHitTaken",
    "LightningMaximumHitTaken",
    "ChaosMaximumHitTaken",
    "Life",
    "LifeUnreserved",
    "LifeUnreservedPercent",
    "LifeRegen",
    "LifeRegenRecovery",
    "LifeRecharge",
    "Mana",
    "ManaUnreserved",
    "ManaUnreservedPercent",
    "ManaRegen",
    "ManaRegenRecovery",
    "EnergyShield",
    "EnergyShieldRegen",
    "EnergyShieldRegenRecovery",
    "EnergyShieldRecharge",
    "Ward",
    "Spirit",
    "SpiritUnreserved",
    "SpiritUnreservedPercent",
    "Rage",
    "Armour",
    "PhysicalDamageReduction",
    "Evasion",
    "EvadeChance",
    "MeleeEvadeChance",
    "ProjectileEvadeChance",
    "DeflectionRating",
    "DeflectChance",
    "BlockChance",
    "EffectiveBlockChance",
    "SpellBlockChance",
    "EffectiveSpellBlockChance",
    "SpellSuppressionChance",
    "EffectiveSpellSuppressionChance",
    "FireResist",
    "FireResistOverCap",
    "ColdResist",
    "ColdResistOverCap",
    "LightningResist",
    "LightningResistOverCap",
    "ChaosResist",
    "ChaosResistOverCap",
    "MovementSpeedMod",
    "EffectiveMovementSpeedMod",
    "PowerCharges",
    "PowerChargesMax",
    "FrenzyCharges",
    "FrenzyChargesMax",
    "EnduranceCharges",
    "EnduranceChargesMax",
    "ActiveTotemLimit",
    "ActiveMinionLimit",
];

/// Encodes `spec` into an official passive tree URL, omitting start nodes when `tree` is loaded.
pub(crate) fn encode_spec_url(
    game: Game,
    spec: &TreeSpec,
    tree: Option<&PassiveTreeData>,
) -> Result<String, TreeUrlError> {
    let excluded: Vec<u32> = tree.map_or_else(Vec::new, |tree| {
        spec.nodes
            .iter()
            .copied()
            .filter(|&id| is_start_node(tree, id))
            .collect()
    });
    encode_tree_url_excluding(game, spec, &excluded, None)
}

/// Extracts finite standard `<PlayerStat>` entries from `output` in deterministic key order.
fn export_player_stats(output: &UnifiedCalcOutput) -> BTreeMap<String, String> {
    let mut stats = BTreeMap::new();
    for &key in EXPORT_PLAYER_STATS {
        if let Some(value) = output.stat(key)
            && value.is_finite()
        {
            let normalized = if value == 0.0 { 0.0 } else { value };
            stats.insert(key.to_owned(), normalized.to_string());
        }
    }
    stats
}

/// Returns a cloned build document with refreshed `<Spec><URL>` links and `<Build><PlayerStat>`
/// values for export.
///
/// `evaluation` is the calculation of `doc`: `Ok(None)` when its game data is not loaded, which
/// keeps the imported `<PlayerStat>` values. A failed calculation clears them, so that stale
/// values are not exported as current.
pub(crate) fn prepared_export_document(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    evaluation: Result<Option<UnifiedCalcOutput>, AppError>,
) -> BuildDocument {
    let mut export_doc = doc.clone();
    for spec in &mut export_doc.specs {
        // An inactive spec of an unknown tree version must not block the export of the build.
        let tree = bundle.and_then(|b| b.tree_for_version(spec.tree_version.as_deref()).ok());
        if let Ok(url) = encode_spec_url(export_doc.game, spec, tree) {
            spec.url = Some(url);
        }
    }
    match evaluation {
        Ok(Some(output)) => export_doc.meta.player_stats = export_player_stats(&output),
        Ok(None) => {}
        Err(_) => export_doc.meta.player_stats.clear(),
    }
    export_doc
}

/// Writes `doc` as `PoB` build XML that parses back to an equal document.
pub(crate) fn build_to_xml(doc: &BuildDocument) -> String {
    let root = match doc.game {
        Game::Poe1 => "PathOfBuilding",
        Game::Poe2 => "PathOfBuilding2",
    };
    let mut root = Element::new(root)
        .child(build_element(&doc.meta))
        .child(tree_element(doc))
        .child(skills_element(doc))
        .child(items_element(doc))
        .child(config_element(doc));
    if let Some(notes) = &doc.notes {
        root = root.child(Element::new("Notes").text(notes.as_str()));
    }
    root.render()
}

fn join_ids(ids: &[u32]) -> String {
    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
    ids.join(",")
}

fn build_element(meta: &BuildMeta) -> Element {
    Element::new("Build")
        .attr("level", meta.level)
        .attr_opt("targetVersion", meta.target_version.as_ref())
        .attr_opt("className", meta.class_name.as_ref())
        .attr_opt("ascendClassName", meta.ascend_class_name.as_ref())
        .attr("mainSocketGroup", meta.main_socket_group)
        .attr_opt("bandit", meta.bandit.as_ref())
        .attr_opt("pantheonMajorGod", meta.pantheon_major_god.as_ref())
        .attr_opt("pantheonMinorGod", meta.pantheon_minor_god.as_ref())
        .attr("characterLevelAutoMode", meta.character_level_auto_mode)
        .attr_opt("viewMode", meta.view_mode.as_ref())
        .children(meta.player_stats.iter().map(|(stat, value)| {
            Element::new("PlayerStat")
                .attr("stat", stat)
                .attr("value", value)
        }))
}

fn tree_element(doc: &BuildDocument) -> Element {
    Element::new("Tree")
        .attr("activeSpec", doc.active_spec)
        .children(doc.specs.iter().map(spec_element))
}

fn spec_element(spec: &TreeSpec) -> Element {
    let mastery: Vec<String> = spec
        .mastery_effects
        .iter()
        .map(|(node, effect)| format!("{{{node},{effect}}}"))
        .collect();
    let mastery = mastery.join(",");
    Element::new("Spec")
        .attr_opt("title", spec.title.as_ref())
        .attr_opt("treeVersion", spec.tree_version.as_ref())
        .attr_opt("classId", spec.class_id.as_ref())
        .attr_opt("ascendClassId", spec.ascend_class_id.as_ref())
        .attr("secondaryAscendClassId", spec.secondary_ascend_class_id)
        .attr_opt("classInternalId", spec.class_internal_id.as_ref())
        .attr_opt("ascendancyInternalId", spec.ascendancy_internal_id.as_ref())
        .attr("nodes", join_ids(&spec.nodes))
        .attr_opt("masteryEffects", (!mastery.is_empty()).then_some(&mastery))
        .children(spec_children(spec))
}

fn spec_children(spec: &TreeSpec) -> Vec<Element> {
    let mut children = Vec::new();
    if let Some(url) = &spec.url {
        children.push(Element::new("URL").text(url.as_str()));
    }
    if !spec.sockets.is_empty() {
        children.push(Element::new("Sockets").children(spec.sockets.iter().map(
            |(node_id, item_id)| {
                Element::new("Socket")
                    .attr("nodeId", node_id)
                    .attr("itemId", item_id)
            },
        )));
    }
    if !spec.overrides.is_empty() || !spec.attribute_overrides.is_empty() {
        children.push(overrides_element(spec));
    }
    children.extend(spec.weapon_sets.iter().map(|(number, nodes)| {
        Element::new(format!("WeaponSet{number}")).attr("nodes", join_ids(nodes))
    }));
    children
}

fn overrides_element(spec: &TreeSpec) -> Element {
    let overrides = spec.overrides.iter().map(|node| {
        Element::new("Override")
            .attr("nodeId", node.node_id)
            .attr_opt("dn", node.name.as_ref())
            .attr_opt("icon", node.icon.as_ref())
            .attr_opt("activeEffectImage", node.active_effect_image.as_ref())
            .text(node.lines.join("\n"))
    });
    let attributes = spec.attribute_overrides.iter().map(|node| {
        Element::new("AttributeOverride")
            .attr("strNodes", join_ids(&node.str_nodes))
            .attr("dexNodes", join_ids(&node.dex_nodes))
            .attr("intNodes", join_ids(&node.int_nodes))
    });
    Element::new("Overrides")
        .children(overrides)
        .children(attributes)
}

fn skills_element(doc: &BuildDocument) -> Element {
    Element::new("Skills")
        .attr("activeSkillSet", doc.active_skill_set)
        .children(doc.skill_sets.iter().map(skill_set_element))
}

fn skill_set_element(set: &SkillSet) -> Element {
    Element::new("SkillSet")
        .attr("id", set.id)
        .attr_opt("title", set.title.as_ref())
        .children(set.groups.iter().map(group_element))
}

fn group_element(group: &SkillGroup) -> Element {
    Element::new("Skill")
        .attr_opt("slot", group.slot.as_ref())
        .attr("enabled", group.enabled)
        .attr_opt("label", group.label.as_ref())
        .attr_opt("source", group.source.as_ref())
        .attr_opt("imbuedSupport", group.imbued_support.as_ref())
        .attr("mainActiveSkill", group.main_active_skill)
        .attr("includeInFullDPS", group.include_in_full_dps)
        .attr_opt("groupCount", group.group_count.as_ref())
        .children(group.gems.iter().map(gem_element))
}

fn gem_element(gem: &GemSpec) -> Element {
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
        .attr_opt("skillMinionItemSet", gem.skill_minion_item_set.as_ref())
        .attr_opt("skillMineCount", gem.skill_mine_count.as_ref())
        .attr_opt("skillStageCount", gem.skill_stage_count.as_ref())
        .children(gem.stat_set_indexes.iter().map(|(ge, idx)| {
            Element::new("StatSetIndex")
                .attr("grantedEffect", ge)
                .attr("index", idx)
        }))
}

fn items_element(doc: &BuildDocument) -> Element {
    Element::new("Items")
        .attr("activeItemSet", doc.active_item_set)
        .children(doc.items.iter().map(item_element))
        .children(doc.item_sets.iter().map(item_set_element))
}

fn item_element(item: &RawItem) -> Element {
    Element::new("Item")
        .attr("id", item.id)
        .attr_opt("variant", item.variant.as_ref())
        .attr_opt("variantAlt", item.variant_alt.as_ref())
        .attr_opt("variantAlt2", item.variant_alt2.as_ref())
        .attr_opt("variantAlt3", item.variant_alt3.as_ref())
        .attr_opt("variantAlt4", item.variant_alt4.as_ref())
        .attr_opt("variantAlt5", item.variant_alt5.as_ref())
        .text(item.text.as_str())
        .children(item.mod_ranges.iter().map(|range| {
            Element::new("ModRange")
                .attr("id", range.id)
                .attr("range", range.range)
        }))
}

fn item_set_element(set: &ItemSet) -> Element {
    Element::new("ItemSet")
        .attr("id", set.id)
        .attr_opt("title", set.title.as_ref())
        .attr("useSecondWeaponSet", set.use_second_weapon_set)
        .children(set.slots.iter().map(|slot| {
            Element::new("Slot")
                .attr("name", &slot.name)
                .attr("itemId", slot.item_id)
                .attr("active", slot.active)
        }))
}

fn config_element(doc: &BuildDocument) -> Element {
    Element::new("Config")
        .attr("activeConfigSet", doc.active_config_set)
        .children(doc.config_sets.iter().map(config_set_element))
}

fn config_set_element(set: &ConfigSet) -> Element {
    Element::new("ConfigSet")
        .attr("id", set.id)
        .attr_opt("title", set.title.as_ref())
        .children(set.inputs.iter().map(|input| input_element("Input", input)))
        .children(
            set.placeholders
                .iter()
                .map(|input| input_element("Placeholder", input)),
        )
        .children(set.custom_modifier_blocks.iter().map(|block| {
            Element::new("CustomModifierBlock")
                .attr("title", &block.title)
                .attr("enabled", block.enabled)
                .text(block.text.as_str())
        }))
}

fn input_element(tag: &str, input: &ConfigInput) -> Element {
    let element = Element::new(tag).attr("name", input.name());
    match input {
        ConfigInput::Bool { value, .. } => element.attr("boolean", value),
        ConfigInput::Number { value, .. } => element.attr("number", value),
        ConfigInput::Text { value, .. } => element.attr_raw_newlines("string", value),
    }
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;

    use super::build_to_xml;

    #[test]
    fn exported_xml_round_trips_mine_stage_and_group_counts()
    -> Result<(), Box<dyn std::error::Error>> {
        let xml = r#"<PathOfBuilding><Build level="1" className="Marauder"/>
            <Skills activeSkillSet="1"><SkillSet id="1">
                <Skill enabled="true" groupCount="3" includeInFullDPS="true">
                    <Gem nameSpec="Exsanguinate" level="20" skillMineCount="5" skillStageCount="4"/>
                    <Gem nameSpec="Frost" level="17"/>
                </Skill>
                <Skill enabled="true">
                    <Gem nameSpec="Arc" level="15"/>
                </Skill>
            </SkillSet></Skills></PathOfBuilding>"#;
        let doc = BuildDocument::parse(xml)?;
        let exported = build_to_xml(&doc);
        let parsed = BuildDocument::parse(&exported)?;
        let groups = &parsed.skill_sets[0].groups;
        assert_eq!(groups[0].group_count, Some(3), "{exported}");
        assert_eq!(groups[1].group_count, None, "{exported}");
        assert_eq!(groups[0].gems[0].skill_mine_count, Some(5), "{exported}");
        assert_eq!(groups[0].gems[0].skill_stage_count, Some(4), "{exported}");
        assert_eq!(groups[0].gems[1].skill_mine_count, None, "{exported}");
        assert_eq!(groups[0].gems[1].skill_stage_count, None, "{exported}");
        assert_eq!(exported.matches("groupCount").count(), 1, "{exported}");
        assert_eq!(exported.matches("skillMineCount").count(), 1, "{exported}");
        assert_eq!(exported.matches("skillStageCount").count(), 1, "{exported}");
        Ok(())
    }
}
