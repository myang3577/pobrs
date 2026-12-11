//! Serializes a build to `PoB` XML. It is the inverse of `BuildDocument::parse`.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, BuildMeta, ConfigInput, ConfigSet, GemSpec, ItemSet, MinionChoice,
    MinionChoiceNames, RawItem, SkillGroup, SkillSet, SkillWeaponSets, TreeSpec, part_key,
};
use pob_core::tree_url::{TreeUrlError, decode_tree_url, encode_tree_url_excluding};
use pob_data_gen::tree::PassiveTreeData;

use crate::element::Element;
use crate::state::{active_item_set_ref, is_start_node};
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
    spec: &TreeSpec,
    tree: Option<&PassiveTreeData>,
) -> Result<String, TreeUrlError> {
    encode_tree_url_excluding(spec, &start_nodes(spec, tree))
}

fn start_nodes(spec: &TreeSpec, tree: Option<&PassiveTreeData>) -> Vec<u32> {
    tree.map_or_else(Vec::new, |tree| {
        spec.nodes
            .iter()
            .copied()
            .filter(|&id| is_start_node(tree, id))
            .collect()
    })
}

/// Whether the imported URL of a spec that [`encode_spec_url`] rejects is still correct. A spec
/// without nodes has only the URL, as in legacy files.
fn imported_url_is_current(game: Game, spec: &TreeSpec, tree: Option<&PassiveTreeData>) -> bool {
    if is_url_only(spec) {
        return true;
    }
    let Some(Ok(decoded)) = spec.url.as_ref().map(|url| decode_tree_url(game, url)) else {
        return false;
    };
    let excluded = start_nodes(spec, tree);
    let nodes: BTreeSet<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|id| !excluded.contains(id))
        .collect();
    let in_url: BTreeSet<u32> = decoded
        .nodes
        .into_iter()
        .chain(decoded.cluster_nodes)
        .collect();
    nodes == in_url
}

/// Whether a spec is a legacy one that has a URL in place of a class and nodes.
const fn is_url_only(spec: &TreeSpec) -> bool {
    spec.url.is_some() && spec.class_id.is_none() && spec.nodes.is_empty()
}

/// Extracts standard `<PlayerStat>` entries from `output` in deterministic key order. Upstream
/// writes an infinite value as `inf`.
fn export_player_stats(output: &UnifiedCalcOutput) -> BTreeMap<String, String> {
    let mut stats = BTreeMap::new();
    for &key in EXPORT_PLAYER_STATS {
        if let Some(value) = output.stat(key)
            && !value.is_nan()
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
        match encode_spec_url(spec, tree) {
            Ok(url) => spec.url = Some(url),
            Err(_) if imported_url_is_current(doc.game, spec, tree) => {}
            Err(_) => spec.url = None,
        }
    }
    match evaluation {
        Ok(Some(output)) => export_doc.meta.player_stats = export_player_stats(&output),
        Ok(None) => {}
        Err(_) => export_doc.meta.player_stats.clear(),
    }
    export_doc
}

/// Writes `doc` as `PoB` build XML for a save or a share code.
///
/// The `<Spec><URL>` links fit the nodes of their specs. `evaluation` is the calculation of
/// `doc`: `Ok(None)` keeps the imported `<PlayerStat>` values, and an error clears them.
#[must_use]
pub fn export_xml(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    evaluation: Result<Option<UnifiedCalcOutput>, AppError>,
) -> String {
    build_to_xml(&prepared_export_document(doc, bundle, evaluation))
}

/// Writes `doc` as `PoB` build XML that parses back to an equal document.
pub(crate) fn build_to_xml(doc: &BuildDocument) -> String {
    let root = match doc.game {
        Game::Poe1 => "PathOfBuilding",
        Game::Poe2 => "PathOfBuilding2",
    };
    let sections = &doc.unmodelled;
    let mut root = Element::new(root)
        .child(build_element(&doc.meta))
        .child(tree_element(doc).unmodelled_part(sections, "Tree"))
        .child(skills_element(doc).unmodelled_part(sections, "Skills"))
        .child(items_element(doc).unmodelled_part(sections, "Items"))
        .child(config_element(doc).unmodelled_part(sections, "Config"));
    let notes = Element::new("Notes")
        .text(doc.notes.as_deref().unwrap_or_default())
        .unmodelled_part(sections, "Notes");
    if !notes.is_empty() {
        root = root.child(notes);
    }
    root.unmodelled(sections).render()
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
        .children(minion_types("Spectre", &meta.spectres))
        .children(minion_types("BeastCompanion", &meta.beast_companions))
        .children(meta.player_stats.iter().map(|(stat, value)| {
            Element::new("PlayerStat")
                .attr("stat", stat)
                .attr("value", value)
        }))
        .unmodelled(&meta.unmodelled)
}

fn minion_types(name: &str, ids: &[String]) -> impl Iterator<Item = Element> {
    ids.iter().map(move |id| Element::new(name).attr("id", id))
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
    let nodes = join_ids(&spec.nodes);
    Element::new("Spec")
        .attr_opt("title", spec.title.as_ref())
        .attr_opt("treeVersion", spec.tree_version.as_ref())
        .attr_opt("classId", spec.class_id.as_ref())
        .attr_opt("ascendClassId", spec.ascend_class_id.as_ref())
        .attr("secondaryAscendClassId", spec.secondary_ascend_class_id)
        .attr_opt("classInternalId", spec.class_internal_id.as_ref())
        .attr_opt("ascendancyInternalId", spec.ascendancy_internal_id.as_ref())
        // Upstream reads the URL only when there is no `nodes` attribute.
        .attr_opt("nodes", (!is_url_only(spec)).then_some(&nodes))
        .attr_opt("masteryEffects", (!mastery.is_empty()).then_some(&mastery))
        .children(spec_children(spec))
        .unmodelled(&spec.unmodelled)
}

fn spec_children(spec: &TreeSpec) -> Vec<Element> {
    let parts = &spec.unmodelled;
    let url = Element::new("URL")
        .text(spec.url.as_deref().unwrap_or_default())
        .unmodelled_part(parts, "URL");
    let weapon_sets = spec.weapon_sets.iter().map(|(number, nodes)| {
        let name = format!("WeaponSet{number}");
        Element::new(&name)
            .attr("nodes", join_ids(nodes))
            .unmodelled_part(parts, &name)
    });
    [url, sockets_element(spec), overrides_element(spec)]
        .into_iter()
        .filter(|element| !element.is_empty())
        .chain(weapon_sets)
        .collect()
}

fn sockets_element(spec: &TreeSpec) -> Element {
    let data = spec.unmodelled.parts.get("Sockets");
    let sockets = spec.sockets.iter().map(|(node_id, item_id)| {
        let socket = Element::new("Socket")
            .attr("nodeId", node_id)
            .attr("itemId", item_id);
        match data {
            Some(data) => socket.unmodelled_part(data, &part_key("Socket", node_id)),
            None => socket,
        }
    });
    Element::new("Sockets")
        .children(sockets)
        .unmodelled_part(&spec.unmodelled, "Sockets")
}

fn overrides_element(spec: &TreeSpec) -> Element {
    let overrides = spec.overrides.iter().map(|node| {
        Element::new("Override")
            .attr("nodeId", node.node_id)
            .attr_opt("dn", node.name.as_ref())
            .attr_opt("icon", node.icon.as_ref())
            .attr_opt("activeEffectImage", node.active_effect_image.as_ref())
            .text(node.lines.join("\n"))
            .unmodelled(&node.unmodelled)
    });
    let attributes = spec.attribute_overrides.iter().map(|node| {
        Element::new("AttributeOverride")
            .attr("strNodes", join_ids(&node.str_nodes))
            .attr("dexNodes", join_ids(&node.dex_nodes))
            .attr("intNodes", join_ids(&node.int_nodes))
            .unmodelled(&node.unmodelled)
    });
    Element::new("Overrides")
        .children(overrides)
        .children(attributes)
        .unmodelled_part(&spec.unmodelled, "Overrides")
}

fn skills_element(doc: &BuildDocument) -> Element {
    Element::new("Skills")
        .attr("activeSkillSet", doc.active_skill_set)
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
        .attr("includeInFullDPS", group.include_in_full_dps)
        .attr_opt("groupCount", group.group_count.as_ref())
        .attr_opt("set1", sets.map(SkillWeaponSets::set1).as_ref())
        .attr_opt("set2", sets.map(SkillWeaponSets::set2).as_ref())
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
        .attr_opt(main.0.minion, main.1.minion.as_ref())
        .attr_opt(main.0.skill, main.1.skill.as_ref())
        .attr_opt(calcs.0.minion, calcs.1.minion.as_ref())
        .attr_opt(calcs.0.skill, calcs.1.skill.as_ref())
        .attr_opt("skillMinionItemSet", gem.skill_minion_item_set.as_ref())
        .attr_opt("skillMineCount", gem.skill_mine_count.as_ref())
        .attr_opt("skillStageCount", gem.skill_stage_count.as_ref())
        .children(gem.stat_set_indexes.iter().map(|(ge, idx)| {
            Element::new("StatSetIndex")
                .attr("grantedEffect", ge)
                .attr("index", idx)
                .unmodelled_part(&gem.unmodelled, &part_key("StatSetIndex", ge))
        }))
        .children(minion_stat_sets(gem, main))
        .children(minion_stat_sets(gem, calcs))
        .unmodelled(&gem.unmodelled)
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

fn items_element(doc: &BuildDocument) -> Element {
    let use_second_weapon_set = active_item_set_ref(doc).map(|set| set.use_second_weapon_set);
    Element::new("Items")
        .attr("activeItemSet", doc.active_item_set)
        .attr_opt("useSecondWeaponSet", use_second_weapon_set.as_ref())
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
                .unmodelled_part(&item.unmodelled, &part_key("ModRange", range.id))
        }))
        .unmodelled(&item.unmodelled)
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
                .unmodelled(&slot.unmodelled)
        }))
        .unmodelled(&set.unmodelled)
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
        .children(value_elements("Input", &set.inputs, set))
        .children(value_elements("Placeholder", &set.placeholders, set))
        .children(set.custom_modifier_blocks.iter().map(|block| {
            Element::new("CustomModifierBlock")
                .attr("title", &block.title)
                .attr("enabled", block.enabled)
                .text(block.text.as_str())
                .unmodelled(&block.unmodelled)
        }))
        .unmodelled(&set.unmodelled)
}

fn value_elements(
    tag: &str,
    values: &[ConfigInput],
    set: &ConfigSet,
) -> impl Iterator<Item = Element> {
    values.iter().map(move |input| {
        let element = Element::new(tag).attr("name", input.name());
        match input {
            ConfigInput::Bool { value, .. } => element.attr("boolean", value),
            ConfigInput::Number { value, .. } => element.attr("number", value),
            ConfigInput::Text { value, .. } => element.attr_raw_newlines("string", value),
        }
        .unmodelled_part(&set.unmodelled, &part_key(tag, input.name()))
    })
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
