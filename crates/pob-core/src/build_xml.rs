//! Typed model and parser for `PoB` 1 and `PoB` 2 build XML.
//!
//! The model follows `Build:LoadDB` and `Build:SaveDB` in upstream `PoB`. Both games use the same
//! layout. The root tag selects the game: `<PathOfBuilding>` is `PoE` 1 and
//! `<PathOfBuilding2>` is `PoE` 2. The `targetVersion` attribute is kept as data. `PoB` uses
//! `3_0` for `PoE` 1 and `0_x` for `PoE` 2, but the root tag is the authority.

mod attr_text;
mod calcs_choices;
mod config;
mod config_input;
mod gem_options;
mod items;
mod minion;
mod party;
mod reader;
mod results;
mod skills;
mod timeless;
mod tree;
mod unmodelled;
mod view_state;

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

pub use self::attr_text::attribute_text;
pub use self::calcs_choices::CalcsChoices;
pub use self::config_input::ConfigInput;
pub use self::gem_options::{
    DefaultGemLevel, GemOptions, GemSortField, MAX_DEFAULT_GEM_QUALITY, SupportGemTypes,
};
pub use self::minion::{MinionChoice, MinionChoiceNames};
pub use self::party::{
    AllyBuff, AllyEffects, BuffGroup, BuffList, ExportedBuff, FormattedMod, FormattedValue,
    PartyBox, PartyBuff, PartyBuffs, PartyDestination, PartyExports, PartyImportError, PartyMember,
    PartySection, TagValue, exports_enemy_mod, exports_enemy_mod_name, format_source_mod,
    format_tag, import_party_buffs, lua_tostring,
};
use self::reader::Reader;
pub use self::results::{CalculatedResults, SavedBuffs, SavedFullDpsSkill, SavedStat};
pub use self::timeless::TimelessFinderState;
pub use self::tree::{ClusterHashFormat, OtherAttribute, VariantOverride};
pub use self::unmodelled::{CALCULATED_RESULTS, Unmodelled, XmlContent, XmlElement, part_key};
pub use self::view_state::{
    CalcsSectionState, CalcsTabState, TreeViewState, buff_mode_name, calcs_subsection_id,
};
use crate::Game;

/// Maximum number of XML nodes. It protects against node bombs. Real builds use well under 100,000.
const MAX_XML_NODES: u32 = 1_000_000;

/// Highest `PoE` 2 character level that upstream `Build.lua` accepts.
const MAX_POE2_LEVEL: u32 = 100;

/// Error returned when build XML cannot be parsed.
#[derive(Debug)]
pub enum BuildXmlError {
    /// The text is not well-formed XML.
    Xml(roxmltree::Error),
    /// The root element is not `PathOfBuilding` or `PathOfBuilding2`.
    UnexpectedRoot(String),
    /// A required child element is missing.
    MissingElement(&'static str),
    /// A required attribute is missing.
    MissingAttribute {
        /// Element name.
        element: String,
        /// Attribute name.
        attribute: &'static str,
    },
    /// An attribute value has the wrong format.
    InvalidValue {
        /// Element name.
        element: String,
        /// Attribute name.
        attribute: &'static str,
        /// The rejected value.
        value: String,
    },
    /// Elements that the model does not read are nested too deep.
    TooDeep,
}

impl fmt::Display for BuildXmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(e) => write!(f, "invalid build XML: {e}"),
            Self::UnexpectedRoot(tag) => write!(
                f,
                "unexpected root element '{tag}': expected 'PathOfBuilding' or 'PathOfBuilding2'"
            ),
            Self::MissingElement(name) => write!(f, "missing required element '{name}'"),
            Self::MissingAttribute { element, attribute } => {
                write!(f, "element '{element}' is missing attribute '{attribute}'")
            }
            Self::InvalidValue {
                element,
                attribute,
                value,
            } => write!(
                f,
                "element '{element}' has invalid '{attribute}' value '{value}'"
            ),
            Self::TooDeep => f.write_str("build XML elements are nested too deep"),
        }
    }
}

impl std::error::Error for BuildXmlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Xml(e) => Some(e),
            _ => None,
        }
    }
}

/// A parsed `PoB` 1 or `PoB` 2 build file.
///
/// Active-set IDs default to 1 when the attribute is absent, as upstream does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildDocument {
    /// Game selected by the root tag.
    pub game: Game,
    /// Attributes of the `<Build>` element.
    pub meta: BuildMeta,
    /// ID of the active passive tree spec (`activeSpec`). IDs are 1-based positions.
    pub active_spec: u32,
    /// Passive tree specs in file order.
    pub specs: Vec<TreeSpec>,
    /// ID of the active skill set (`activeSkillSet`).
    pub active_skill_set: u32,
    /// Skill sets in file order.
    pub skill_sets: Vec<SkillSet>,
    /// Gem Options of the Skills tab (attributes of `<Skills>`).
    #[serde(default)]
    pub gem_options: GemOptions,
    /// ID of the active item set (`activeItemSet`).
    pub active_item_set: u32,
    /// Raw items, shared by all item sets.
    pub items: Vec<RawItem>,
    /// Item sets in file order.
    pub item_sets: Vec<ItemSet>,
    /// ID of the active config set (`activeConfigSet`).
    pub active_config_set: u32,
    /// Config sets in file order.
    pub config_sets: Vec<ConfigSet>,
    /// Text of `<Notes>`. `None` when absent or blank.
    pub notes: Option<String>,
    /// The `<Party>` section.
    pub party: PartySection,
    /// State of the Calcs tab (`<Calcs>`).
    pub calcs: CalcsTabState,
    /// View of the passive tree (`<TreeView>`).
    pub tree_view: TreeViewState,
    /// Whether item tooltips show the stat differences (`<Items showStatDifferences>`).
    pub show_item_stat_differences: bool,
    /// XML data of the root element that the model does not read. Its parts are the sections
    /// `Tree`, `Skills`, `Items`, `Config`, and `Notes`.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// Attributes and stats of the `<Build>` element.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildMeta {
    /// Character level (`level`). Defaults to 1. `PoE` 2 files clamp it to 1 to 100.
    pub level: u32,
    /// Upstream target version (`targetVersion`), for example `3_0`.
    pub target_version: Option<String>,
    /// Class name (`className`).
    pub class_name: Option<String>,
    /// Ascendancy name (`ascendClassName`).
    pub ascend_class_name: Option<String>,
    /// 1-based main skill group index (`mainSocketGroup`, or legacy `mainSkillIndex`).
    pub main_socket_group: u32,
    /// Bandit choice (`bandit`). `PoE` 1 only.
    pub bandit: Option<String>,
    /// Major pantheon god (`pantheonMajorGod`). `PoE` 1 only.
    pub pantheon_major_god: Option<String>,
    /// Minor pantheon god (`pantheonMinorGod`). `PoE` 1 only.
    pub pantheon_minor_god: Option<String>,
    /// Whether the level follows the allocated points (`characterLevelAutoMode`).
    pub character_level_auto_mode: bool,
    /// Last UI view (`viewMode`).
    pub view_mode: Option<String>,
    /// Minion types of the spectres (`<Spectre id>`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spectres: Vec<String>,
    /// Minion types of the tamed beasts (`<BeastCompanion id>`). `PoE` 2 only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beast_companions: Vec<String>,
    /// Calculated results for other tools: `<PlayerStat>`, `<FullDPSSkill>`, `<MinionStat>`, and
    /// `<Buffs>`.
    pub results: CalculatedResults,
    /// State of the timeless jewel seed finder (`<TimelessData>`).
    pub timeless: TimelessFinderState,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// One passive tree `<Spec>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeSpec {
    /// Spec title.
    pub title: Option<String>,
    /// Tree version, for example `3_28` (`treeVersion`).
    pub tree_version: Option<String>,
    /// Format of the node IDs of cluster jewel passives (`clusterHashFormatVersion`). `PoE` 1
    /// only.
    pub cluster_hash_format: ClusterHashFormat,
    /// Class ID (`classId`). Absent when only a legacy `<URL>` is present.
    pub class_id: Option<u32>,
    /// Ascendancy ID (`ascendClassId`).
    pub ascend_class_id: Option<u32>,
    /// Secondary ascendancy ID (`secondaryAscendClassId`). Defaults to 0.
    pub secondary_ascend_class_id: u32,
    /// Stable class ID (`classInternalId`). `PoE` 2 only.
    pub class_internal_id: Option<u32>,
    /// Stable ascendancy ID (`ascendancyInternalId`). `PoE` 2 only.
    pub ascendancy_internal_id: Option<String>,
    /// Allocated node hashes.
    pub nodes: Vec<u32>,
    /// Mastery selections as `(mastery node, effect)` pairs.
    pub mastery_effects: Vec<(u32, u32)>,
    /// Socketed jewels: passive socket node ID to item ID.
    pub sockets: BTreeMap<u32, u32>,
    /// Node overrides such as tattoos and runegrafts.
    pub overrides: Vec<NodeOverride>,
    /// Attribute node overrides. `PoE` 2 only.
    pub attribute_overrides: Vec<AttributeOverride>,
    /// Chosen variants of multiple-choice variant nodes (`<VariantOverride>`). `PoE` 2 only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variant_overrides: Vec<VariantOverride>,
    /// Weapon set node lists keyed by set number (`<WeaponSet1>`). `PoE` 2 only.
    pub weapon_sets: BTreeMap<u32, Vec<u32>>,
    /// Legacy passive tree URL from `<URL>`.
    pub url: Option<String>,
    /// Author notes of nodes from `<Notes><Note nodeId>`, by node ID. `PoE` 2 only.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub node_notes: BTreeMap<u32, String>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// An `<Override>` that replaces a passive node, for example a tattoo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeOverride {
    /// Replaced node hash (`nodeId`).
    pub node_id: u32,
    /// Display name (`dn`).
    pub name: Option<String>,
    /// Icon path (`icon`).
    pub icon: Option<String>,
    /// Background effect image path (`activeEffectImage`).
    pub active_effect_image: Option<String>,
    /// Modifier lines from the element text.
    pub lines: Vec<String>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// An `<AttributeOverride>` that sets the attribute of small attribute nodes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeOverride {
    /// Nodes switched to Strength.
    pub str_nodes: Vec<u32>,
    /// Nodes switched to Dexterity.
    pub dex_nodes: Vec<u32>,
    /// Nodes switched to Intelligence.
    pub int_nodes: Vec<u32>,
    /// Nodes switched to another attribute option (`<other>` children), for example `Damage`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<OtherAttribute>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// A `<SkillSet>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSet {
    /// Skill set ID.
    pub id: u32,
    /// Skill set title.
    pub title: Option<String>,
    /// Skill groups in file order.
    pub groups: Vec<SkillGroup>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// The weapon sets that a skill group uses (`set1` and `set2`). `PoE` 2 only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillWeaponSets {
    /// The weapon set that the item set selects.
    #[default]
    Both,
    /// Weapon set 1.
    Set1,
    /// Weapon set 2.
    Set2,
}

impl SkillWeaponSets {
    /// Returns the choice of `set1` and `set2`. A group always uses at least one set, so neither
    /// set is the same as both.
    #[must_use]
    pub const fn from_flags(set1: bool, set2: bool) -> Self {
        match (set1, set2) {
            (true, false) => Self::Set1,
            (false, true) => Self::Set2,
            _ => Self::Both,
        }
    }

    /// Returns whether the group can use weapon set 1.
    #[must_use]
    pub const fn set1(self) -> bool {
        !matches!(self, Self::Set2)
    }

    /// Returns whether the group can use weapon set 2.
    #[must_use]
    pub const fn set2(self) -> bool {
        !matches!(self, Self::Set1)
    }
}

/// A `<Skill>` socket group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillGroup {
    /// Item slot name, for example `Body Armour`.
    pub slot: Option<String>,
    /// Whether the group is enabled.
    pub enabled: bool,
    /// User label.
    pub label: Option<String>,
    /// Source of a generated group, for example `Item:10:Name`.
    pub source: Option<String>,
    /// Imbued support gem name (`imbuedSupport`, `PoE` 1).
    #[serde(default)]
    pub imbued_support: Option<String>,
    /// 1-based index of the main active skill in the group. Defaults to 1.
    pub main_active_skill: u32,
    /// The same for the Calcs tab (`mainActiveSkillCalcs`).
    pub main_active_skill_calcs: u32,
    /// Whether the group counts toward Full DPS.
    pub include_in_full_dps: bool,
    /// Socket-group skill count override (`groupCount`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_count: Option<u32>,
    /// Weapon sets that the group uses. `PoE` 2 only.
    pub weapon_sets: SkillWeaponSets,
    /// Gems in file order.
    pub gems: Vec<GemSpec>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// A `<Gem>` in a skill group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "The fields mirror the independent boolean attributes of the upstream `<Gem>` element."
)]
pub struct GemSpec {
    /// Display name (`nameSpec`).
    pub name_spec: String,
    /// Granted effect ID (`skillId`).
    pub skill_id: Option<String>,
    /// Gem metadata path (`gemId`).
    pub gem_id: Option<String>,
    /// Gem variant ID (`variantId`).
    pub variant_id: Option<String>,
    /// Gem level.
    pub level: Option<u32>,
    /// Vaal-orb corruption level delta (`corruptLevel`, `PoE` 2).
    #[serde(default)]
    pub corrupt_level: i32,
    /// Whether the gem is corrupted (`corrupted`, `PoE` 2).
    #[serde(default)]
    pub corrupted: bool,
    /// Gem quality.
    pub quality: Option<u32>,
    /// Quality variant (`qualityId`).
    pub quality_id: Option<String>,
    /// Whether the gem is enabled. Defaults to true.
    pub enabled: bool,
    /// Gem count. Defaults to 1.
    pub count: u32,
    /// First global-effect toggle (`enableGlobal1`). Defaults to true.
    pub enable_global1: bool,
    /// Second global-effect toggle (`enableGlobal2`). Defaults to false; new gems set it to true.
    pub enable_global2: bool,
    /// Selected part of a multi-part skill (`skillPart`, `PoE` 1).
    #[serde(default)]
    pub skill_part: Option<u32>,
    /// Minion that the skill summons, and the minion skill that the main output shows.
    #[serde(default, skip_serializing_if = "MinionChoice::is_empty")]
    pub minion: MinionChoice,
    /// Choices of the Calcs tab.
    #[serde(default, skip_serializing_if = "CalcsChoices::is_empty")]
    pub calcs: CalcsChoices,
    /// ID of the item set whose items a minion skill wears (`skillMinionItemSet`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_minion_item_set: Option<u32>,
    /// Active mine count (`skillMineCount`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_mine_count: Option<u32>,
    /// Active stage count for multi-stage skills (`skillStageCount`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_stage_count: Option<u32>,
    /// Selected 1-based stat set index by granted effect ID (`<StatSetIndex>`). `PoE` 2 only.
    #[serde(default)]
    pub stat_set_indexes: BTreeMap<String, u32>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// An `<Item>` with its raw item text.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RawItem {
    /// Item ID, referenced by slot assignments and sockets.
    pub id: u32,
    /// Selected variant (`variant`).
    pub variant: Option<u32>,
    /// Selected alternate variant (`variantAlt`).
    pub variant_alt: Option<u32>,
    /// Selected alternate variant 2 (`variantAlt2`).
    pub variant_alt2: Option<u32>,
    /// Selected alternate variant 3 (`variantAlt3`).
    pub variant_alt3: Option<u32>,
    /// Selected alternate variant 4 (`variantAlt4`).
    pub variant_alt4: Option<u32>,
    /// Selected alternate variant 5 (`variantAlt5`).
    pub variant_alt5: Option<u32>,
    /// Raw item text with surrounding whitespace removed.
    pub text: String,
    /// Legacy `<ModRange>` values.
    pub mod_ranges: Vec<ModRange>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// A `<ModRange>` roll value for a modifier line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModRange {
    /// Modifier line ID.
    pub id: u32,
    /// Roll position from 0 to 1.
    pub range: f64,
}

/// An `<ItemSet>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSet {
    /// Item set ID.
    pub id: u32,
    /// Item set title.
    pub title: Option<String>,
    /// Whether the second weapon set is selected.
    pub use_second_weapon_set: bool,
    /// Slot assignments in file order.
    pub slots: Vec<SlotAssignment>,
    /// Runes on the character in file order (`PoE` 2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub character_runes: Vec<CharacterRune>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// A `<RuneSlot>` of an item set: a rune on the character, without an item (`PoE` 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterRune {
    /// Slot name, for example `Body Armour Rune #1`.
    pub slot: String,
    /// Rune name. `None` is the name of an empty slot.
    pub rune: String,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// A `<Slot>` assignment in an item set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotAssignment {
    /// Slot name, for example `Weapon 1`.
    pub name: String,
    /// Assigned item ID. 0 means empty.
    pub item_id: u32,
    /// Whether the slot is active (for example, a swap slot).
    pub active: bool,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// A `<ConfigSet>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigSet {
    /// Config set ID.
    pub id: u32,
    /// Config set title.
    pub title: Option<String>,
    /// Saved `<Input>` values.
    pub inputs: Vec<ConfigInput>,
    /// Saved `<Placeholder>` values.
    pub placeholders: Vec<ConfigInput>,
    /// Saved `<CustomModifierBlock>` groups in file order.
    pub custom_modifier_blocks: Vec<CustomModifierBlock>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

impl ConfigSet {
    /// Custom modifier text that calculations use (`ConfigTab` custom modifier groups).
    ///
    /// When the set has blocks other than a single empty block, this is the text of all enabled
    /// blocks with text, joined with a newline. When there are no blocks, or only a single empty
    /// block (regardless of `enabled`), it falls back to a non-empty legacy `customMods` input if
    /// present.
    #[must_use]
    pub fn effective_custom_mods(&self) -> Option<String> {
        let single_empty = matches!(
            self.custom_modifier_blocks.as_slice(),
            [block] if block.text.is_empty()
        );
        if self.custom_modifier_blocks.is_empty() || single_empty {
            let legacy = self.inputs.iter().find_map(|input| match input {
                ConfigInput::Text { name, value } if name == "customMods" => Some(value.clone()),
                _ => None,
            });
            if legacy.as_deref().is_some_and(|text| !text.is_empty())
                || self.custom_modifier_blocks.is_empty()
            {
                return legacy;
            }
            return Some(String::new());
        }
        Some(
            self.custom_modifier_blocks
                .iter()
                .filter(|block| block.enabled && !block.text.is_empty())
                .map(|block| block.text.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}

/// A `<CustomModifierBlock>` group of custom modifier lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomModifierBlock {
    /// Group title. Upstream defaults it to `Default`.
    pub title: String,
    /// Whether calculations use the group. Upstream defaults it to true.
    pub enabled: bool,
    /// Modifier lines, separated by newlines.
    pub text: String,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

impl BuildDocument {
    /// Parses `PoB` 1 or `PoB` 2 build XML.
    ///
    /// # Errors
    ///
    /// Returns [`BuildXmlError`] if the XML is malformed, the root element is unknown, the
    /// `<Build>` element is missing, or a required attribute is missing or invalid.
    pub fn parse(xml: &str) -> Result<Self, BuildXmlError> {
        let options = roxmltree::ParsingOptions {
            nodes_limit: MAX_XML_NODES,
            ..roxmltree::ParsingOptions::default()
        };
        let doc =
            roxmltree::Document::parse_with_options(xml, options).map_err(BuildXmlError::Xml)?;
        let root = doc.root_element();
        let game = match root.tag_name().name() {
            "PathOfBuilding" => Game::Poe1,
            "PathOfBuilding2" => Game::Poe2,
            other => return Err(BuildXmlError::UnexpectedRoot(other.to_owned())),
        };
        read_document(Reader::new(root), game)
    }
}

fn read_document(mut root: Reader<'_, '_>, game: Game) -> Result<BuildDocument, BuildXmlError> {
    let build = root
        .child("Build")
        .ok_or(BuildXmlError::MissingElement("Build"))?;
    let meta = read_meta(build, game)?;
    let mut parts = Unmodelled::default();
    let (active_spec, specs) = match root.child("Tree") {
        Some(mut node) => {
            let section = (
                node.parse_or("activeSpec", 1)?,
                tree::read_specs(&mut node)?,
            );
            parts.add_part("Tree", node.unmodelled()?);
            section
        }
        None => (1, Vec::new()),
    };
    let (active_skill_set, skill_sets, gem_options) = match root.child("Skills") {
        Some(mut node) => {
            let (active, sets) = skills::read_skills(&mut node)?;
            let options = gem_options::read_gem_options(&mut node, game);
            parts.add_part("Skills", node.unmodelled()?);
            (active, sets, options)
        }
        None => (1, Vec::new(), GemOptions::default()),
    };
    let (active_item_set, items, item_sets, show_item_stat_differences) = match root.child("Items")
    {
        Some(mut node) => {
            let (active, items, sets) = items::read_items(&mut node)?;
            let show_differences = node.flag("showStatDifferences", true);
            parts.add_part("Items", node.unmodelled()?);
            (active, items, sets, show_differences)
        }
        None => (1, Vec::new(), Vec::new(), true),
    };
    let calcs = root
        .child("Calcs")
        .map(CalcsTabState::read)
        .transpose()?
        .unwrap_or_default();
    let tree_view = root
        .child("TreeView")
        .map(TreeViewState::read)
        .transpose()?
        .unwrap_or_default();
    let (active_config_set, config_sets) = match root.child("Config") {
        Some(mut node) => {
            let section = config::read_config(&mut node)?;
            parts.add_part("Config", node.unmodelled()?);
            section
        }
        None => (1, Vec::new()),
    };
    let party_section = party::read_section(&mut root)?;
    let notes = match root.child("Notes") {
        Some(node) => {
            let text = node.own_text();
            parts.add_part("Notes", node.unmodelled()?);
            (!text.trim().is_empty()).then_some(text)
        }
        None => None,
    };
    Ok(BuildDocument {
        game,
        meta,
        active_spec,
        specs,
        active_skill_set,
        skill_sets,
        gem_options,
        active_item_set,
        items,
        item_sets,
        active_config_set,
        config_sets,
        notes,
        party: party_section,
        calcs,
        tree_view,
        show_item_stat_differences,
        unmodelled: Unmodelled {
            parts: parts.parts,
            ..root.unmodelled()?
        },
    })
}

fn read_meta(mut build: Reader<'_, '_>, game: Game) -> Result<BuildMeta, BuildXmlError> {
    let legacy_main_group = build.parse("mainSkillIndex")?;
    let main_group = build.parse("mainSocketGroup")?;
    let level = build.parse_or("level", 1)?;
    Ok(BuildMeta {
        // Only upstream `PoB` 2 clamps the level while loading (`Build.lua`).
        level: if game == Game::Poe2 {
            level.clamp(1, MAX_POE2_LEVEL)
        } else {
            level
        },
        target_version: build.text("targetVersion"),
        class_name: build.text("className"),
        ascend_class_name: build.text("ascendClassName"),
        main_socket_group: legacy_main_group.or(main_group).unwrap_or(1),
        bandit: build.text("bandit"),
        pantheon_major_god: build.text("pantheonMajorGod"),
        pantheon_minor_god: build.text("pantheonMinorGod"),
        character_level_auto_mode: build.flag("characterLevelAutoMode", false),
        view_mode: build.text("viewMode"),
        spectres: minion::read_minion_types(&mut build, "Spectre"),
        beast_companions: minion::read_minion_types(&mut build, "BeastCompanion"),
        results: CalculatedResults::read(&mut build),
        timeless: build
            .child("TimelessData")
            .map(TimelessFinderState::read)
            .transpose()?
            .unwrap_or_default(),
        unmodelled: build.unmodelled()?,
    })
}
