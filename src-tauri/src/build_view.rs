//! Read-only view of the active build for the desktop UI.

use std::collections::BTreeMap;
use std::sync::Arc;

use pob_app::{
    AllocationCounts, AppError, CharacterRuneSlot, FullDpsSkillRow, GameBundle,
    PassiveTreeAnnotations, SidebarView, SkillChoices, UnifiedCalcOutput, active_spec,
    build_planner_generated_item_text, character_rune_slots, equipment_slots,
    passive_tree_annotations, sidebar_view, skill_group_weapon_sets, supported_breakdown_stats,
};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, GemOptions, TreeSpec};
use pob_core::item::card::ItemCard;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde::Serialize;

use self::cluster_view::{ClusterGraphView, cluster_graph_view};
#[cfg(test)]
pub(crate) use self::config_views::ConfigKind;
pub(crate) use self::config_views::{ConfigView, CustomModBlockView};
use self::config_views::{
    active_config_text, config_placeholders_view, config_view, custom_mod_blocks_view,
};
pub(crate) use self::items::cache::ItemViewCache;
pub(crate) use self::items::display::DisplayItemView;
use self::items::{BuildItemView, ItemView, all_items, item_cards, item_title, items_view};
use self::jewel_views::{
    JewelItemView, TreeJewelSocketView, jewel_items, jewel_sockets, unallocated_jewel_sockets,
};
use self::override_views::{NodeOverrideView, node_overrides};
pub use self::session_view::SessionView;
use self::set_views::{SetViews, set_views};
use self::skill_views::{SkillGroupView, skills_view};
use crate::persist::view_state::ViewStateView;

pub(crate) mod breakdown;
#[cfg(test)]
mod breakdown_tests;
pub(crate) mod cluster_view;
pub(crate) mod config_views;
pub(crate) mod items;
pub(crate) mod jewel_views;
pub(crate) mod override_views;
pub(crate) mod party_view;
pub(crate) mod session_view;
pub(crate) mod set_views;
pub(crate) mod skill_views;
#[cfg(test)]
mod skill_views_tests;
#[cfg(test)]
pub(crate) mod tree_annotations_tests;

/// The setting of the build planner files of `PoE` 2 that a build keeps (`<Import>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildPlannerView {
    /// Whether an item slot without a note gets generated text.
    pub generated_item_text: bool,
}

impl BuildPlannerView {
    fn of(doc: &BuildDocument) -> Self {
        Self {
            generated_item_text: build_planner_generated_item_text(doc),
        }
    }
}

/// Everything the UI shows about the active build.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildView {
    /// Game of the build.
    pub game: Game,
    /// Class name.
    pub class_name: Option<String>,
    /// Ascendancy name.
    pub ascend_class_name: Option<String>,
    /// Secondary ascendancy ID of the active tree spec (`PoE` 1 bloodline). `0` for none.
    pub secondary_ascendancy: u32,
    /// Character level.
    pub level: u32,
    /// Whether the level follows the allocated points.
    pub level_auto: bool,
    /// Bandit choice (`PoE` 1 only).
    pub bandit: Option<String>,
    /// Major pantheon god ID (`PoE` 1 only).
    pub pantheon_major: Option<String>,
    /// Minor pantheon god ID (`PoE` 1 only).
    pub pantheon_minor: Option<String>,
    /// 1-based main skill group index.
    pub main_socket_group: u32,
    /// Whether the build was calculated. `false` when no game data is loaded.
    pub evaluated: bool,
    /// Whether a save exports the buffs of the build for party members ("Export Support").
    pub export_party: bool,
    /// The view state that a save writes.
    pub view_state: ViewStateView,
    /// Messages about input that the calculation could not use.
    pub warnings: Vec<String>,
    /// Finite numeric stats.
    pub stats: BTreeMap<String, f64>,
    /// Stats that are `NaN` or infinite, sorted by name, with the kind of each. JSON has no form
    /// for them, so they are not in `stats`.
    pub non_finite_stats: BTreeMap<String, NonFiniteKind>,
    /// Boolean stats.
    pub flags: BTreeMap<String, bool>,
    /// Text stats.
    pub strings: BTreeMap<String, String>,
    /// Calculated output stat keys that support modifier breakdowns for this game.
    pub supported_breakdown_stats: Vec<String>,
    /// Contributions of the skills included in Full DPS.
    pub full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the main skill. `None` when no gem grants it or the build was not calculated.
    pub skill_choices: Option<SkillChoices>,
    /// Minion types of the spectres of the build.
    pub spectres: Vec<String>,
    /// Minion types of the tamed beasts of the build (`PoE` 2).
    pub beast_companions: Vec<String>,
    /// Rows of the stat sidebar. Empty when the build was not calculated.
    pub sidebar: SidebarView,
    /// Skill groups.
    pub skills: Vec<SkillGroupView>,
    /// Gem Options of the Skills tab.
    pub gem_options: GemOptions,
    /// Equipment slots available to the active build.
    pub equipment_slots: Vec<String>,
    /// Equipped items of the active item set.
    pub items: Vec<ItemView>,
    /// All items in the build (equipped and unequipped), in build order.
    pub all_items: Vec<BuildItemView>,
    /// Computed content of the card of each item, by item ID. Empty when no game data is loaded.
    pub item_cards: BTreeMap<u32, ItemCard>,
    /// The item that the Items tab shows and edits, if any.
    pub display_item: Option<DisplayItemView>,
    /// Rune slots of the character. Empty when the build has none.
    pub character_runes: Vec<CharacterRuneSlot>,
    /// Config inputs.
    pub config: Vec<ConfigView>,
    /// Numbers that empty config fields stand for.
    pub config_placeholders: Vec<ConfigView>,
    /// Ids of the config options that the build uses.
    pub visible_config_options: Vec<String>,
    /// Sources already granting the conditions of each option.
    pub config_condition_sources: BTreeMap<String, Vec<String>>,
    /// Custom modifier blocks of the active config set.
    pub custom_mod_blocks: Vec<CustomModBlockView>,
    /// Build notes.
    pub notes: String,
    /// The setting of the build planner files of `PoE` 2 that the build keeps.
    pub build_planner: BuildPlannerView,
    /// The Party tab.
    pub party: party_view::PartyView,
    /// Passive tree version of the active spec. The UI reloads the tree when it changes.
    pub tree_version: Option<String>,
    /// Allocated passive node ids of the active tree spec.
    pub allocated_nodes: Vec<u32>,
    /// Passive, ascendancy, and total allocated node counts of the active spec.
    pub allocation_counts: AllocationCounts,
    /// Selected mastery effect id per allocated mastery node id.
    pub mastery_effects: BTreeMap<u32, u32>,
    /// Nodes of the active tree spec that a tattoo, a runegraft, or an attribute choice replaces.
    pub node_overrides: Vec<NodeOverrideView>,
    /// Author notes of nodes of the active tree spec, by node ID. Empty for `PoE` 1.
    pub node_notes: BTreeMap<u32, String>,
    /// Nodes allocated for each weapon set (`[set1, set2, set3]`) in the active tree spec
    /// (`PoE` 2).
    pub weapon_set_nodes: [Vec<u32>; 3],
    /// Allocated jewel sockets of the active tree spec and their jewels.
    pub jewel_sockets: Vec<TreeJewelSocketView>,
    /// Sockets of the active tree spec that hold a jewel but are not allocated.
    pub unallocated_jewel_sockets: Vec<TreeJewelSocketView>,
    /// Jewel items of the build, for the jewel socket choices.
    pub jewel_items: Vec<JewelItemView>,
    /// Build-specific positioned cluster jewel subgraphs (`PoE` 1 only; empty for `PoE` 2).
    pub cluster_graph: ClusterGraphView,
    /// Anointed and instilled nodes, timeless jewel changes, and jewel radii of the active tree.
    /// Empty when no game data is loaded.
    pub tree_annotations: PassiveTreeAnnotations,
    /// Tree specs, item sets, skill sets, config sets, and their active IDs.
    #[serde(flatten)]
    pub sets: SetViews,
    /// Undo/redo, dirty state, and saved build name.
    #[serde(flatten)]
    pub session: SessionView,
}

/// Picks the entry with the active id. Falls back to the first entry, as upstream does.
fn active_by_id<T>(entries: &[T], active: u32, id: impl Fn(&T) -> u32) -> Option<&T> {
    entries
        .iter()
        .find(|entry| id(entry) == active)
        .or_else(|| entries.first())
}

fn active_tree_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
    // Spec ids are 1-based positions.
    let index = usize::try_from(doc.active_spec.saturating_sub(1)).unwrap_or(0);
    doc.specs.get(index).or_else(|| doc.specs.first())
}

fn allocated_nodes(doc: &BuildDocument) -> Vec<u32> {
    active_tree_spec(doc).map_or_default(|spec| spec.nodes.clone())
}

/// The nodes of all three passive tree weapon sets of the active spec (`[set1, set2, set3]`).
fn all_weapon_set_nodes(doc: &BuildDocument) -> [Vec<u32>; 3] {
    let nodes = |set| {
        active_tree_spec(doc)
            .and_then(|spec| spec.weapon_sets.get(&set))
            .cloned()
            .unwrap_or_default()
    };
    [nodes(1), nodes(2), nodes(3)]
}

fn mastery_effects(doc: &BuildDocument) -> BTreeMap<u32, u32> {
    active_tree_spec(doc).map_or_default(|spec| spec.mastery_effects.iter().copied().collect())
}

/// The kind of a stat value that is not finite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum NonFiniteKind {
    /// Positive infinity.
    #[serde(rename = "inf")]
    Inf,
    /// Negative infinity.
    #[serde(rename = "-inf")]
    NegInf,
    /// Not a number.
    #[serde(rename = "nan")]
    Nan,
}

impl NonFiniteKind {
    /// The kind of `value`, or `None` when it is finite.
    fn of(value: f64) -> Option<Self> {
        if value.is_nan() {
            Some(Self::Nan)
        } else if value == f64::INFINITY {
            Some(Self::Inf)
        } else if value == f64::NEG_INFINITY {
            Some(Self::NegInf)
        } else {
            None
        }
    }
}

/// Splits `NaN` and infinite stats from the finite ones. JSON has no form for them: `serde_json`
/// writes `null`, which the UI cannot tell from a missing number. Each one keeps its kind.
pub(crate) fn split_stats(
    stats: BTreeMap<String, f64>,
) -> (BTreeMap<String, f64>, BTreeMap<String, NonFiniteKind>) {
    let mut finite = BTreeMap::new();
    let mut non_finite = BTreeMap::new();
    for (name, value) in stats {
        match NonFiniteKind::of(value) {
            Some(kind) => {
                non_finite.insert(name, kind);
            }
            None => {
                finite.insert(name, value);
            }
        }
    }
    (finite, non_finite)
}

/// The rune slots of a character that has them.
fn character_runes(
    doc: &BuildDocument,
    data: Option<&GameDataBundle>,
    flags: &BTreeMap<String, bool>,
) -> Vec<CharacterRuneSlot> {
    data.filter(|_| flags.get("SocketRunesOnCharacter") == Some(&true))
        .map_or_default(|data| character_rune_slots(doc, data))
}

/// A choice of the character, which newer builds keep in the config input `input`.
fn character_choice(doc: &BuildDocument, saved: Option<&String>, input: &str) -> Option<String> {
    saved.cloned().or_else(|| active_config_text(doc, input))
}

/// The sidebar of a calculation. It is empty without a calculation or game data.
fn sidebar_of(
    output: Option<&UnifiedCalcOutput>,
    bundle: Option<&Arc<GameBundle>>,
    counts: &AllocationCounts,
) -> SidebarView {
    match (output, bundle) {
        (Some(output), Some(bundle)) => sidebar_view(&bundle.display, output, counts),
        _ => SidebarView::default(),
    }
}

/// The passive tree annotations of the active spec. They are empty without game data.
fn tree_annotations_of(
    doc: &BuildDocument,
    bundle: Option<&Arc<GameBundle>>,
) -> Result<PassiveTreeAnnotations, AppError> {
    Ok(bundle
        .map(|bundle| passive_tree_annotations(doc, bundle))
        .transpose()?
        .unwrap_or_default())
}

/// Builds the UI view of a build. `output` is `None` when the build was not calculated. `tree` and
/// `bundle` are `None` when the game data is not loaded. `item_cache` keeps the item metadata for
/// the next view.
///
/// # Errors
///
/// Returns an error if `bundle` does not have the passive tree version of the active spec.
pub(crate) fn build_view(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    bundle: Option<&Arc<GameBundle>>,
    output: Option<UnifiedCalcOutput>,
    allocation_counts: AllocationCounts,
    session: SessionView,
    item_cache: &mut ItemViewCache,
) -> Result<BuildView, AppError> {
    let evaluated = output.is_some();
    let data = bundle.map(|bundle| &bundle.data);
    let sidebar = sidebar_of(output.as_ref(), bundle, &allocation_counts);
    let item_metas = item_cache.item_metas(doc, bundle);
    let output = output.unwrap_or_else(|| UnifiedCalcOutput::empty(doc.game));
    let equipment_slots = equipment_slots(doc, bundle.map(Arc::as_ref), &output);
    let (stats, non_finite_stats) = split_stats(output.stats);
    let config_usage = output.config_usage.unwrap_or_default();
    let sets = set_views(doc, bundle, &output.flags, &item_metas, &equipment_slots);
    let weapon_sets = bundle
        .map(|bundle| skill_group_weapon_sets(doc, bundle))
        .transpose()?
        .flatten();
    Ok(BuildView {
        game: doc.game,
        class_name: doc.meta.class_name.clone(),
        ascend_class_name: doc.meta.ascend_class_name.clone(),
        secondary_ascendancy: active_tree_spec(doc)
            .map_or(0, |spec| spec.secondary_ascend_class_id),
        level: doc.meta.level,
        level_auto: doc.meta.character_level_auto_mode,
        bandit: character_choice(doc, doc.meta.bandit.as_ref(), "bandit"),
        pantheon_major: character_choice(
            doc,
            doc.meta.pantheon_major_god.as_ref(),
            "pantheonMajorGod",
        ),
        pantheon_minor: character_choice(
            doc,
            doc.meta.pantheon_minor_god.as_ref(),
            "pantheonMinorGod",
        ),
        main_socket_group: doc.meta.main_socket_group,
        evaluated,
        export_party: doc.export_party(),
        view_state: ViewStateView::of(doc),
        warnings: output.warnings,
        stats,
        non_finite_stats,
        character_runes: character_runes(doc, data, &output.flags),
        flags: output.flags,
        strings: output.strings,
        supported_breakdown_stats: supported_breakdown_stats(doc.game)
            .iter()
            .map(|&stat| stat.to_owned())
            .collect(),
        full_dps_skills: output.full_dps_skills,
        skill_choices: output.skill_choices,
        spectres: doc.meta.spectres.clone(),
        beast_companions: doc.meta.beast_companions.clone(),
        skills: skills_view(
            doc,
            (data, tree),
            output.group_spirit_reservations.as_deref(),
            weapon_sets.as_deref(),
        ),
        gem_options: doc.gem_options,
        sidebar,
        items: items_view(doc, &item_metas),
        all_items: all_items(doc, &item_metas, bundle.map(Arc::as_ref), &equipment_slots),
        equipment_slots,
        item_cards: item_cards(doc, &item_metas),
        display_item: None,
        config: config_view(doc),
        config_placeholders: config_placeholders_view(doc, &config_usage.enemy_defaults),
        visible_config_options: config_usage.visible_options,
        config_condition_sources: config_usage.condition_sources,
        custom_mod_blocks: custom_mod_blocks_view(doc),
        notes: doc.notes.clone().unwrap_or_default(),
        build_planner: BuildPlannerView::of(doc),
        party: party_view::party_view(doc),
        tree_version: active_spec(doc).and_then(|spec| spec.tree_version.clone()),
        allocated_nodes: allocated_nodes(doc),
        allocation_counts,
        mastery_effects: mastery_effects(doc),
        node_overrides: node_overrides(doc, tree),
        node_notes: active_tree_spec(doc)
            .filter(|_| doc.game == Game::Poe2)
            .map_or_default(|spec| spec.node_notes.clone()),
        weapon_set_nodes: all_weapon_set_nodes(doc),
        jewel_sockets: jewel_sockets(doc, tree),
        unallocated_jewel_sockets: unallocated_jewel_sockets(doc, tree),
        jewel_items: jewel_items(doc),
        cluster_graph: cluster_graph_view(doc, tree, bundle.map(Arc::as_ref)),
        tree_annotations: tree_annotations_of(doc, bundle)?,
        sets,
        session,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_lists_non_finite_stats_with_their_kind_so_ipc_never_sends_null()
    -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/></PathOfBuilding>",
        )?;
        let mut output = UnifiedCalcOutput::empty(Game::Poe1);
        output.stats = BTreeMap::from([
            ("Life".to_owned(), 100.0),
            ("ChaosDotEHP".to_owned(), f64::INFINITY),
            ("Down".to_owned(), f64::NEG_INFINITY),
            ("SelfStunChance".to_owned(), f64::NAN),
        ]);
        let view = build_view(
            &doc,
            None,
            None,
            Some(output),
            AllocationCounts::default(),
            SessionView::default(),
            &mut ItemViewCache::default(),
        )?;
        assert_eq!(view.stats, BTreeMap::from([("Life".to_owned(), 100.0)]));
        assert_eq!(
            view.non_finite_stats,
            BTreeMap::from([
                ("ChaosDotEHP".to_owned(), NonFiniteKind::Inf),
                ("Down".to_owned(), NonFiniteKind::NegInf),
                ("SelfStunChance".to_owned(), NonFiniteKind::Nan),
            ])
        );
        let json = serde_json::to_value(&view)?;
        assert_eq!(
            json["non_finite_stats"],
            serde_json::json!({
                "ChaosDotEHP": "inf",
                "Down": "-inf",
                "SelfStunChance": "nan",
            })
        );
        assert!(
            json["stats"]
                .as_object()
                .is_some_and(|stats| { stats.values().all(serde_json::Value::is_number) })
        );
        Ok(())
    }

    #[test]
    fn view_reports_the_tree_version_of_the_active_spec() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut doc = BuildDocument::parse(
            "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
             <Tree activeSpec=\"2\"><Spec treeVersion=\"3_29\" classId=\"1\"/>\
             <Spec treeVersion=\"3_30\" classId=\"1\"/><Spec classId=\"1\"/></Tree>\
             </PathOfBuilding>",
        )?;
        let version = |doc: &BuildDocument| {
            let view = build_view(
                doc,
                None,
                None,
                None,
                AllocationCounts::default(),
                SessionView::default(),
                &mut ItemViewCache::default(),
            )?;
            Ok::<_, AppError>(view.tree_version)
        };
        assert_eq!(version(&doc)?.as_deref(), Some("3_30"));
        doc.active_spec = 1;
        assert_eq!(version(&doc)?.as_deref(), Some("3_29"));
        doc.active_spec = 3;
        assert_eq!(version(&doc)?, None);
        let json = serde_json::to_value(build_view(
            &doc,
            None,
            None,
            None,
            AllocationCounts::default(),
            SessionView::default(),
            &mut ItemViewCache::default(),
        )?)?;
        assert!(json["tree_version"].is_null());
        Ok(())
    }

    #[test]
    fn view_reports_the_weapon_set_nodes_of_the_active_spec()
    -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            "<PathOfBuilding2><Build level=\"1\" className=\"Witch\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,3,4,5\">\
             <WeaponSet1 nodes=\"2,3\"/><WeaponSet2 nodes=\"4\"/><WeaponSet3 nodes=\"5\"/></Spec>\
             <Spec classId=\"1\"/></Tree></PathOfBuilding2>",
        )?;
        let view = build_view(
            &doc,
            None,
            None,
            None,
            AllocationCounts::default(),
            SessionView::default(),
            &mut ItemViewCache::default(),
        )?;
        assert_eq!(view.weapon_set_nodes, [vec![2, 3], vec![4], vec![5]]);
        let json = serde_json::to_value(&view)?;
        assert_eq!(
            json["weapon_set_nodes"],
            serde_json::json!([[2, 3], [4], [5]])
        );

        let mut other = doc;
        other.active_spec = 2;
        let view = build_view(
            &other,
            None,
            None,
            None,
            AllocationCounts::default(),
            SessionView::default(),
            &mut ItemViewCache::default(),
        )?;
        assert!(view.weapon_set_nodes.iter().all(Vec::is_empty));
        Ok(())
    }
}
