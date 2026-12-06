//! Read-only view of the active build for the desktop UI.

use std::collections::BTreeMap;

use pob_app::{
    AllocationCounts, UnifiedCalcOutput, active_spec, gem_is_support, gem_part_count,
    group_active_skills,
};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput, GemSpec, SkillGroup, TreeSpec};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde::Serialize;

use self::item_views::{BuildItemView, all_items};
use self::jewel_views::{JewelItemView, TreeJewelSocketView, jewel_items, jewel_sockets};
use self::set_views::{SetViews, set_views};

pub(crate) mod item_views;
pub(crate) mod jewel_views;
pub(crate) mod set_views;
#[cfg(test)]
mod skill_views_tests;

/// A gem in a skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GemView {
    /// Display name.
    pub name_spec: String,
    /// Gem level.
    pub level: Option<u32>,
    /// Gem quality.
    pub quality: Option<u32>,
    /// Whether the gem is enabled.
    pub enabled: bool,
    /// Gem count.
    pub count: u32,
    /// Selected 1-based skill part of a multi-part skill. `None` selects the first part.
    pub skill_part: Option<u32>,
    /// Number of parts of the skill that the gem grants. Zero when the skill has no parts or the
    /// game data is not loaded.
    pub part_count: u32,
    /// Active mine count (`skillMineCount`).
    pub skill_mine_count: Option<u32>,
    /// Active stage count for multi-stage skills (`skillStageCount`).
    pub skill_stage_count: Option<u32>,
    /// Whether the gem is a support gem.
    pub is_support: bool,
}

/// A skill group of the active skill set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillGroupView {
    /// Whether the group is enabled.
    pub enabled: bool,
    /// Whether the group counts toward Full DPS.
    pub include_in_full_dps: bool,
    /// Item slot name.
    pub slot: Option<String>,
    /// User label.
    pub label: Option<String>,
    /// Imbued support gem name (`PoE` 1).
    pub imbued_support: Option<String>,
    /// Source of a generated group, for example `Item:10:Name`. Item groups cannot have an imbued
    /// support.
    pub source: Option<String>,
    /// Socket-group skill count override (`groupCount`).
    pub group_count: Option<u32>,
    /// 1-based index of the main active skill in the group.
    pub main_active_skill: u32,
    /// Ordered display names of enabled active skills in `main_active_skill` index order.
    pub active_skills: Vec<String>,
    /// Gems in file order.
    pub gems: Vec<GemView>,
}

/// An item assigned to a slot of the active item set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemView {
    /// Slot name, for example `Weapon 1`.
    pub slot: String,
    /// Name and base lines of the item, without the `Rarity:` line.
    pub title: String,
    /// Raw item text.
    pub raw: String,
    /// Whether the slot is marked active (for example, a flask slot).
    pub active: bool,
}

/// Value type of a config input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigKind {
    /// A boolean option.
    Bool,
    /// A number option.
    Number,
    /// A text option.
    Text,
}

/// A saved config input of the active config set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConfigView {
    /// Option name.
    pub name: String,
    /// Value type.
    pub kind: ConfigKind,
    /// Value as text.
    pub value: String,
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
    /// Character level.
    pub level: u32,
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
    /// Skill groups.
    pub skills: Vec<SkillGroupView>,
    /// Equipped items of the active item set.
    pub items: Vec<ItemView>,
    /// All items in the build (equipped and unequipped), in build order.
    pub all_items: Vec<BuildItemView>,
    /// Config inputs.
    pub config: Vec<ConfigView>,
    /// Build notes.
    pub notes: String,
    /// Passive tree version of the active spec. The UI reloads the tree when it changes.
    pub tree_version: Option<String>,
    /// Allocated passive node ids of the active tree spec.
    pub allocated_nodes: Vec<u32>,
    /// Passive, ascendancy, and total allocated node counts of the active spec.
    pub allocation_counts: AllocationCounts,
    /// Selected mastery effect id per allocated mastery node id.
    pub mastery_effects: BTreeMap<u32, u32>,
    /// Nodes allocated for weapon set 1 in the active tree spec (`PoE` 2).
    pub weapon_set1_nodes: Vec<u32>,
    /// Nodes allocated for weapon set 2 in the active tree spec (`PoE` 2).
    pub weapon_set2_nodes: Vec<u32>,
    /// Allocated jewel sockets of the active tree spec and their jewels.
    pub jewel_sockets: Vec<TreeJewelSocketView>,
    /// Jewel items of the build, for the jewel socket choices.
    pub jewel_items: Vec<JewelItemView>,
    /// Tree specs, item sets, skill sets, config sets, and their active IDs.
    #[serde(flatten)]
    pub sets: SetViews,
    /// Whether an edit can be undone.
    pub can_undo: bool,
    /// Whether an undone edit can be redone.
    pub can_redo: bool,
}

/// Picks the entry with the active id. Falls back to the first entry, as upstream does.
fn active_by_id<T>(entries: &[T], active: u32, id: impl Fn(&T) -> u32) -> Option<&T> {
    entries
        .iter()
        .find(|entry| id(entry) == active)
        .or_else(|| entries.first())
}

fn gem_view(gem: &GemSpec, data: Option<&GameDataBundle>) -> GemView {
    GemView {
        name_spec: gem.name_spec.clone(),
        level: gem.level,
        quality: gem.quality,
        enabled: gem.enabled,
        count: gem.count,
        skill_part: gem.skill_part,
        part_count: data.map_or(0, |data| gem_part_count(data, gem)),
        skill_mine_count: gem.skill_mine_count,
        skill_stage_count: gem.skill_stage_count,
        is_support: gem_is_support(data, gem),
    }
}

fn skill_group_view(
    game: Game,
    group: &SkillGroup,
    data: Option<&GameDataBundle>,
) -> SkillGroupView {
    SkillGroupView {
        enabled: group.enabled,
        include_in_full_dps: group.include_in_full_dps,
        slot: group.slot.clone(),
        label: group.label.clone(),
        imbued_support: group.imbued_support.clone(),
        source: group.source.clone(),
        group_count: group.group_count,
        main_active_skill: group.main_active_skill,
        active_skills: group_active_skills(game, data, group),
        gems: group.gems.iter().map(|gem| gem_view(gem, data)).collect(),
    }
}

/// Returns the item name lines, stripping `Item Class:`, `Rarity:`, and section separators.
fn item_title(raw: &str) -> String {
    raw.lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty() && !line.starts_with("Item Class:") && !line.starts_with("Rarity:")
        })
        .take_while(|line| *line != "--------")
        .take(2)
        .collect::<Vec<_>>()
        .join(" — ")
}

fn items_view(doc: &BuildDocument) -> Vec<ItemView> {
    let Some(set) = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id) else {
        return Vec::new();
    };
    set.slots
        .iter()
        .filter_map(|slot| {
            let item = doc.items.iter().find(|item| item.id == slot.item_id)?;
            Some(ItemView {
                slot: slot.name.clone(),
                title: item_title(&item.text),
                raw: item.text.clone(),
                active: slot.active,
            })
        })
        .collect()
}

/// The config input that holds the custom modifier lines.
const CUSTOM_MODS: &str = "customMods";

fn config_kind(input: &ConfigInput) -> ConfigKind {
    match input {
        ConfigInput::Bool { .. } => ConfigKind::Bool,
        ConfigInput::Number { .. } => ConfigKind::Number,
        ConfigInput::Text { .. } => ConfigKind::Text,
    }
}

fn config_value(input: &ConfigInput) -> String {
    match input {
        ConfigInput::Bool { value, .. } => value.to_string(),
        ConfigInput::Number { value, .. } => value.to_string(),
        ConfigInput::Text { value, .. } => value.clone(),
    }
}

fn config_view(doc: &BuildDocument) -> Vec<ConfigView> {
    active_by_id(&doc.config_sets, doc.active_config_set, |set| set.id).map_or_default(|set| {
        let mut views: Vec<ConfigView> = set
            .inputs
            .iter()
            .map(|input| ConfigView {
                name: input.name().to_owned(),
                kind: config_kind(input),
                value: config_value(input),
            })
            .collect();
        // Calculations read the custom modifier blocks, not the legacy input, so show them.
        if let Some(text) = set.effective_custom_mods() {
            let view = ConfigView {
                name: CUSTOM_MODS.to_owned(),
                kind: ConfigKind::Text,
                value: text,
            };
            match views
                .iter_mut()
                .find(|existing| existing.name == CUSTOM_MODS)
            {
                Some(existing) => *existing = view,
                None => views.push(view),
            }
        }
        views
    })
}

fn skills_view(doc: &BuildDocument, data: Option<&GameDataBundle>) -> Vec<SkillGroupView> {
    active_by_id(&doc.skill_sets, doc.active_skill_set, |set| set.id).map_or_default(|set| {
        set.groups
            .iter()
            .map(|group| skill_group_view(doc.game, group, data))
            .collect()
    })
}

fn active_tree_spec(doc: &BuildDocument) -> Option<&TreeSpec> {
    // Spec ids are 1-based positions.
    let index = usize::try_from(doc.active_spec.saturating_sub(1)).unwrap_or(0);
    doc.specs.get(index).or_else(|| doc.specs.first())
}

fn allocated_nodes(doc: &BuildDocument) -> Vec<u32> {
    active_tree_spec(doc).map_or_default(|spec| spec.nodes.clone())
}

/// The nodes of one passive tree weapon set of the active spec. The set number is 1 or 2.
fn weapon_set_nodes(doc: &BuildDocument, set: u32) -> Vec<u32> {
    active_tree_spec(doc)
        .and_then(|spec| spec.weapon_sets.get(&set))
        .cloned()
        .unwrap_or_default()
}

fn mastery_effects(doc: &BuildDocument) -> BTreeMap<u32, u32> {
    active_tree_spec(doc).map_or_default(|spec| spec.mastery_effects.iter().copied().collect())
}

fn active_config_text(doc: &BuildDocument, input_name: &str) -> Option<String> {
    active_by_id(&doc.config_sets, doc.active_config_set, |set| set.id).and_then(|set| {
        set.inputs.iter().find_map(|input| match input {
            ConfigInput::Text { name, value } if name == input_name => Some(value.clone()),
            _ => None,
        })
    })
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

/// Builds the UI view of a build. `output` is `None` when the build was not calculated. `tree` and
/// `data` are `None` when the game data is not loaded.
#[must_use]
pub(crate) fn build_view(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    data: Option<&GameDataBundle>,
    output: Option<UnifiedCalcOutput>,
    allocation_counts: AllocationCounts,
    can_undo: bool,
    can_redo: bool,
) -> BuildView {
    let evaluated = output.is_some();
    let (stats, non_finite_stats, flags, strings, warnings) =
        output.map_or_else(Default::default, |out| {
            let (stats, non_finite_stats) = split_stats(out.stats);
            (
                stats,
                non_finite_stats,
                out.flags,
                out.strings,
                out.warnings,
            )
        });
    BuildView {
        game: doc.game,
        class_name: doc.meta.class_name.clone(),
        ascend_class_name: doc.meta.ascend_class_name.clone(),
        level: doc.meta.level,
        bandit: doc
            .meta
            .bandit
            .clone()
            .or_else(|| active_config_text(doc, "bandit")),
        pantheon_major: doc
            .meta
            .pantheon_major_god
            .clone()
            .or_else(|| active_config_text(doc, "pantheonMajorGod")),
        pantheon_minor: doc
            .meta
            .pantheon_minor_god
            .clone()
            .or_else(|| active_config_text(doc, "pantheonMinorGod")),
        main_socket_group: doc.meta.main_socket_group,
        evaluated,
        warnings,
        stats,
        non_finite_stats,
        flags,
        strings,
        skills: skills_view(doc, data),
        items: items_view(doc),
        all_items: all_items(doc),
        config: config_view(doc),
        notes: doc.notes.clone().unwrap_or_default(),
        tree_version: active_spec(doc).and_then(|spec| spec.tree_version.clone()),
        allocated_nodes: allocated_nodes(doc),
        allocation_counts,
        mastery_effects: mastery_effects(doc),
        weapon_set1_nodes: weapon_set_nodes(doc, 1),
        weapon_set2_nodes: weapon_set_nodes(doc, 2),
        jewel_sockets: jewel_sockets(doc, tree),
        jewel_items: jewel_items(doc),
        sets: set_views(doc),
        can_undo,
        can_redo,
    }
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
        let output = UnifiedCalcOutput {
            game: Game::Poe1,
            stats: BTreeMap::from([
                ("Life".to_owned(), 100.0),
                ("ChaosDotEHP".to_owned(), f64::INFINITY),
                ("Down".to_owned(), f64::NEG_INFINITY),
                ("SelfStunChance".to_owned(), f64::NAN),
            ]),
            flags: BTreeMap::new(),
            strings: BTreeMap::new(),
            warnings: Vec::new(),
        };
        let view = build_view(
            &doc,
            None,
            None,
            Some(output),
            AllocationCounts::default(),
            false,
            false,
        );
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
            build_view(
                doc,
                None,
                None,
                None,
                AllocationCounts::default(),
                false,
                false,
            )
            .tree_version
        };
        assert_eq!(version(&doc).as_deref(), Some("3_30"));
        doc.active_spec = 1;
        assert_eq!(version(&doc).as_deref(), Some("3_29"));
        doc.active_spec = 3;
        assert_eq!(version(&doc), None);
        let json = serde_json::to_value(build_view(
            &doc,
            None,
            None,
            None,
            AllocationCounts::default(),
            false,
            false,
        ))?;
        assert!(json["tree_version"].is_null());
        Ok(())
    }

    #[test]
    fn view_reports_the_weapon_set_nodes_of_the_active_spec()
    -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            "<PathOfBuilding2><Build level=\"1\" className=\"Witch\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,3,4\">\
             <WeaponSet1 nodes=\"2,3\"/><WeaponSet2 nodes=\"4\"/></Spec>\
             <Spec classId=\"1\"/></Tree></PathOfBuilding2>",
        )?;
        let view = build_view(
            &doc,
            None,
            None,
            None,
            AllocationCounts::default(),
            false,
            false,
        );
        assert_eq!(view.weapon_set1_nodes, [2, 3]);
        assert_eq!(view.weapon_set2_nodes, [4]);
        let json = serde_json::to_value(&view)?;
        assert_eq!(json["weapon_set2_nodes"], serde_json::json!([4]));

        let mut other = doc;
        other.active_spec = 2;
        let view = build_view(
            &other,
            None,
            None,
            None,
            AllocationCounts::default(),
            false,
            false,
        );
        assert!(view.weapon_set1_nodes.is_empty() && view.weapon_set2_nodes.is_empty());
        Ok(())
    }
}
