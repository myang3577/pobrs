//! Serializes a build to `PoB` XML. It is the inverse of `BuildDocument::parse`.

mod build_planner;
#[cfg(test)]
mod build_xml_tests;
mod items;
mod party;
mod skills;
mod stats;
mod view_state;

use std::collections::BTreeSet;

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, BuildMeta, CalculatedResults, ConfigInput, ConfigSet, SavedStat, TreeSpec,
    part_key,
};
use pob_core::tree_url::{TreeUrlError, decode_tree_url, encode_tree_url_excluding};
use pob_data_gen::display::DisplayData;
use pob_data_gen::tree::PassiveTreeData;

pub use self::build_planner::{
    BuildPlannerFile, BuildPlannerLoadout, BuildPlannerSets, BuildPlannerText, PlannerNote,
    PlannerNoteTarget, build_planner_default_dir, build_planner_display_path, build_planner_file,
    build_planner_generated_item_text, build_planner_loadout_files, build_planner_loadout_path,
    build_planner_loadouts, build_planner_path,
};
pub(crate) use self::build_planner::{gem_note, planner_slot_name, set_gem_note, set_slot_note};
#[cfg(test)]
pub(crate) use self::build_planner::{planner_test_data, slot_note};
use self::items::items_element;
use self::skills::skills_element;
use self::view_state::{calcs_element, timeless_element, tree_view_element};
use crate::build_state::is_start_node;
use crate::element::Element;
use crate::evaluate::calcs_output;
use crate::import::is_url_only;
use crate::{BuildError, CalcsSkillTarget, GameData, UnifiedCalcOutput};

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

/// Returns a cloned build document with refreshed `<Spec><URL>` links and calculated results for
/// export.
///
/// `evaluation` is the calculation of `doc`: `Ok(None)` when its game data is not loaded, which
/// keeps the imported results. A failed calculation clears them, so that stale values are not
/// exported as current.
pub(crate) fn prepared_export_document(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
    evaluation: Result<Option<UnifiedCalcOutput>, BuildError>,
) -> BuildDocument {
    let mut export_doc = doc.clone();
    for spec in &mut export_doc.specs {
        // An inactive spec of an unknown tree version must not block the export of the build.
        let tree = game_data.and_then(|b| b.tree_for_version(spec.tree_version.as_deref()).ok());
        match encode_spec_url(spec, tree) {
            Ok(url) => spec.url = Some(url),
            Err(_) if imported_url_is_current(doc.game, spec, tree) => {}
            Err(_) => spec.url = None,
        }
    }
    match evaluation {
        Ok(Some(output)) => {
            if let Some(game_data) = game_data {
                let calcs = (doc.game == Game::Poe2)
                    .then(|| calcs_output(doc, game_data, &CalcsSkillTarget::saved(doc)).ok())
                    .flatten();
                export_doc.meta.results =
                    stats::calculated_results(&game_data.display, &output, calcs.as_ref());
            }
            if let Some(exports) = &output.party_exports {
                export_doc.party.set_exported(exports);
            }
        }
        Ok(None) => {}
        Err(_) => export_doc.meta.results = CalculatedResults::default(),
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
    game_data: Option<&GameData>,
    evaluation: Result<Option<UnifiedCalcOutput>, BuildError>,
) -> String {
    let display = game_data.map(|game_data| &game_data.display);
    build_to_xml(
        &prepared_export_document(doc, game_data, evaluation),
        display,
    )
}

/// Writes `doc` as `PoB` build XML that parses back to an equal document. `display` gives the
/// sub-sections of the Calcs tab.
pub(crate) fn build_to_xml(doc: &BuildDocument, display: Option<&DisplayData>) -> String {
    let root = match doc.game {
        Game::Poe1 => "PathOfBuilding",
        Game::Poe2 => "PathOfBuilding2",
    };
    let sections = &doc.unmodeled;
    let mut root = Element::new(root)
        .child(build_element(doc.game, &doc.meta))
        .child(tree_element(doc).unmodeled_part(sections, "Tree"))
        .child(skills_element(doc).unmodeled_part(sections, "Skills"))
        .child(items_element(doc).unmodeled_part(sections, "Items"))
        .child(config_element(doc).unmodeled_part(sections, "Config"));
    let notes = Element::new("Notes")
        .text(doc.notes.as_deref().unwrap_or_default())
        .unmodeled_part(sections, "Notes");
    if !notes.is_empty() {
        root = root.child(notes);
    }
    root.child(party::party_element(&doc.party))
        .child(calcs_element(doc, display))
        .child(tree_view_element(&doc.tree_view))
        .unmodeled(sections)
        .render()
}

fn join_ids(ids: &[u32]) -> String {
    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
    ids.join(",")
}

fn build_element(game: Game, meta: &BuildMeta) -> Element {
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
        .children(minion_types("Spectre", &meta.specters))
        .children(minion_types("BeastCompanion", &meta.beast_companions))
        .children(results_elements(&meta.results))
        .child(timeless_element(game, &meta.timeless))
        .unmodeled(&meta.unmodeled)
}

fn results_elements(results: &CalculatedResults) -> Vec<Element> {
    let stat = |name: &str, saved: &SavedStat| {
        Element::new(name)
            .attr("stat", &saved.stat)
            .attr("value", &saved.value)
    };
    let full_dps = results.full_dps_skills.iter().map(|skill| {
        Element::new("FullDPSSkill")
            .attr("stat", &skill.stat)
            .attr("value", &skill.value)
            .attr("skillPart", &skill.skill_part)
            .attr("source", &skill.source)
    });
    let buffs = results.buffs.iter().map(|buffs| {
        Element::new("Buffs")
            .attr_opt("buffList", buffs.buff_list.as_ref())
            .attr_opt("combatList", buffs.combat_list.as_ref())
            .attr_opt("curseList", buffs.curse_list.as_ref())
    });
    results
        .player_stats
        .iter()
        .map(|saved| stat("PlayerStat", saved))
        .chain(full_dps)
        .chain(
            results
                .minion_stats
                .iter()
                .map(|saved| stat("MinionStat", saved)),
        )
        .chain(buffs)
        .collect()
}

fn minion_types(name: &str, ids: &[String]) -> impl Iterator<Item = Element> {
    ids.iter().map(move |id| Element::new(name).attr("id", id))
}

fn tree_element(doc: &BuildDocument) -> Element {
    Element::new("Tree")
        .attr("activeSpec", doc.active_spec)
        .children(doc.specs.iter().map(|spec| spec_element(doc.game, spec)))
}

fn spec_element(game: Game, spec: &TreeSpec) -> Element {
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
        .attr_opt(
            "clusterHashFormatVersion",
            (game == Game::Poe1)
                .then(|| spec.cluster_hash_format.version())
                .as_ref(),
        )
        .attr_opt("classId", spec.class_id.as_ref())
        .attr_opt("ascendClassId", spec.ascend_class_id.as_ref())
        .attr("secondaryAscendClassId", spec.secondary_ascend_class_id)
        .attr_opt("classInternalId", spec.class_internal_id.as_ref())
        .attr_opt("ascendancyInternalId", spec.ascendancy_internal_id.as_ref())
        // Upstream reads the URL only when there is no `nodes` attribute.
        .attr_opt("nodes", (!is_url_only(spec)).then_some(&nodes))
        .attr_opt("masteryEffects", (!mastery.is_empty()).then_some(&mastery))
        .children(spec_children(spec))
        .unmodeled(&spec.unmodeled)
}

fn spec_children(spec: &TreeSpec) -> Vec<Element> {
    let parts = &spec.unmodeled;
    let url = Element::new("URL")
        .text(spec.url.as_deref().unwrap_or_default())
        .unmodeled_part(parts, "URL");
    let weapon_sets = spec.weapon_sets.iter().map(|(number, nodes)| {
        let name = format!("WeaponSet{number}");
        Element::new(&name)
            .attr("nodes", join_ids(nodes))
            .unmodeled_part(parts, &name)
    });
    [
        url,
        sockets_element(spec),
        overrides_element(spec),
        notes_element(spec),
    ]
    .into_iter()
    .filter(|element| !element.is_empty())
    .chain(weapon_sets)
    .collect()
}

fn sockets_element(spec: &TreeSpec) -> Element {
    let data = spec.unmodeled.parts.get("Sockets");
    let sockets = spec.sockets.iter().map(|(node_id, item_id)| {
        let socket = Element::new("Socket")
            .attr("nodeId", node_id)
            .attr("itemId", item_id);
        match data {
            Some(data) => socket.unmodeled_part(data, &part_key("Socket", node_id)),
            None => socket,
        }
    });
    Element::new("Sockets")
        .children(sockets)
        .unmodeled_part(&spec.unmodeled, "Sockets")
}

fn overrides_element(spec: &TreeSpec) -> Element {
    let overrides = spec.overrides.iter().map(|node| {
        Element::new("Override")
            .attr("nodeId", node.node_id)
            .attr_opt("dn", node.name.as_ref())
            .attr_opt("icon", node.icon.as_ref())
            .attr_opt("activeEffectImage", node.active_effect_image.as_ref())
            .text(node.lines.join("\n"))
            .unmodeled(&node.unmodeled)
    });
    let variants = spec.variant_overrides.iter().map(|node| {
        Element::new("VariantOverride")
            .attr("nodeId", node.node_id)
            .attr("effectId", node.effect_id)
            .unmodeled(&node.unmodeled)
    });
    let attributes = spec.attribute_overrides.iter().map(|node| {
        let others = node.others.iter().map(|other| {
            Element::new("other")
                .attr("id", other.node_id)
                .attr("dn", &other.name)
                .unmodeled(&other.unmodeled)
        });
        Element::new("AttributeOverride")
            .attr("strNodes", join_ids(&node.str_nodes))
            .attr("dexNodes", join_ids(&node.dex_nodes))
            .attr("intNodes", join_ids(&node.int_nodes))
            .children(others)
            .unmodeled(&node.unmodeled)
    });
    Element::new("Overrides")
        .children(overrides)
        .children(variants)
        .children(attributes)
        .unmodeled_part(&spec.unmodeled, "Overrides")
}

/// The author notes of nodes, as element body text (`PoE` 2 `PassiveSpec:Save`).
fn notes_element(spec: &TreeSpec) -> Element {
    let data = spec.unmodeled.parts.get("Notes");
    let notes = spec.node_notes.iter().map(|(node_id, text)| {
        let note = Element::new("Note").attr("nodeId", node_id).text(text);
        match data {
            Some(data) => note.unmodeled_part(data, &part_key("Note", node_id)),
            None => note,
        }
    });
    Element::new("Notes")
        .children(notes)
        .unmodeled_part(&spec.unmodeled, "Notes")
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
                .unmodeled(&block.unmodeled)
        }))
        .unmodeled(&set.unmodeled)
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
        .unmodeled_part(&set.unmodeled, &part_key(tag, input.name()))
    })
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::{BuildDocument, SkillCount};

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
        let exported = build_to_xml(&doc, None);
        let parsed = BuildDocument::parse(&exported)?;
        let groups = &parsed.skill_sets[0].groups;
        assert_eq!(
            groups[0].group_count,
            Some(SkillCount::from(3)),
            "{exported}"
        );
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

    #[test]
    fn exported_xml_round_trips_fractional_gem_and_group_counts()
    -> Result<(), Box<dyn std::error::Error>> {
        let xml = r#"<PathOfBuilding2><Build level="1" className="Witch"/>
            <Skills activeSkillSet="1"><SkillSet id="1">
                <Skill enabled="true" groupCount="2.5">
                    <Gem nameSpec="Spark" level="20" count="1.5"/>
                    <Gem nameSpec="Arc" level="20" count="2"/>
                </Skill>
            </SkillSet></Skills></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(xml)?;
        let exported = build_to_xml(&doc, None);
        assert!(exported.contains(r#"groupCount="2.5""#), "{exported}");
        assert!(exported.contains(r#"count="1.5""#), "{exported}");
        assert!(exported.contains(r#"count="2""#), "{exported}");
        let counts = |doc: &BuildDocument| {
            let group = &doc.skill_sets[0].groups[0];
            let gems: Vec<SkillCount> = group.gems.iter().map(|gem| gem.count).collect();
            (group.group_count, gems)
        };
        assert_eq!(counts(&BuildDocument::parse(&exported)?), counts(&doc));
        Ok(())
    }
}
