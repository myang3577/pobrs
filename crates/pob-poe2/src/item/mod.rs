//! `PoE` 2 item text parser (`Item.lua` `ParseRaw` upstream).
//!
//! The parser reads both the in-game copy format and the `PoB` export format. It uses game data
//! only to find the catalyst and the base implicits of in-game text, so it cannot resolve magic
//! item bases or rebuild rune lines. It does not find the affix of a `{ Prefix Modifier ... }`
//! header, and the lines below keep the rolled values without their ranges.
//! [`Item::resolve_values`] resolves the rolls with game data.

mod advanced_copy;
mod controls;
mod line;
mod parse;
mod range;
mod raw;
mod renamed_bases;
mod saved_order;
mod spec;
mod stage;
mod value;
mod variant;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::item::variant::VariantSelection;

pub use controls::{ItemControlMeta, RollableModLine};
pub use line::{LineFlag, ModLine, parse_id_list, parse_mod_line};
pub use parse::{parse_item, parse_item_with_data};
pub use pob_core::item::variant::VariantOption;
pub use range::{apply_corrupted_range, apply_range};
pub use raw::CraftModSource;
pub use renamed_bases::{renamed_unique_title, with_current_base_names};
pub use spec::{parse_spec, spec_damage_pairs, spec_number};

/// Item rarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rarity {
    /// White item.
    Normal,
    /// Blue item.
    Magic,
    /// Yellow item.
    Rare,
    /// Orange item. This is the default of the upstream parser.
    #[default]
    Unique,
    /// Foil unique item.
    Relic,
}

impl Rarity {
    /// Parses a rarity name, ignoring case.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.to_ascii_uppercase().as_str() {
            "NORMAL" => Self::Normal,
            "MAGIC" => Self::Magic,
            "RARE" => Self::Rare,
            "UNIQUE" => Self::Unique,
            "RELIC" => Self::Relic,
            _ => return None,
        })
    }
}

/// Level and attribute requirements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Requirements {
    /// Required character level.
    pub level: u32,
    /// Required strength.
    pub strength: u32,
    /// Required dexterity.
    pub dexterity: u32,
    /// Required intelligence.
    pub intelligence: u32,
}

/// Defense values from the item header.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Defenses {
    /// Armor.
    pub armor: Option<f64>,
    /// Evasion rating.
    pub evasion: Option<f64>,
    /// Energy shield.
    pub energy_shield: Option<f64>,
    /// Runic ward.
    pub ward: Option<f64>,
}

/// Weapon values from the item header.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeaponStats {
    /// Physical damage `(min, max)`.
    pub physical: Option<(f64, f64)>,
    /// Elemental damage `(min, max)` ranges.
    pub elemental: Vec<(f64, f64)>,
    /// Critical hit chance in percent.
    pub crit_chance: Option<f64>,
    /// Attacks per second.
    pub attacks_per_second: Option<f64>,
}

/// An affix roll from a `Prefix:` or `Suffix:` line.
#[derive(Debug, Clone, PartialEq)]
pub struct Affix {
    /// Mod id, or `None` for an empty slot.
    pub mod_id: String,
    /// First roll position from `{range:...}`.
    pub range: Option<f64>,
    /// All roll positions from `{range:a,b,...}` for multi-line affixes.
    pub ranges: Vec<f64>,
    /// The affix is fractured.
    pub fractured: bool,
    /// The affix is desecrated.
    pub desecrated: bool,
    /// The affix is crafted.
    pub crafted: bool,
}

/// State markers of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemState {
    /// `Corrupted` or `Twice Corrupted`.
    Corrupted,
    /// `Twice Corrupted`.
    DoubleCorrupted,
    /// `Mirrored`.
    Mirrored,
    /// `Sanctified`.
    Sanctified,
    /// Has a desecrated modifier.
    Desecrated,
    /// Has a fractured modifier.
    Fractured,
    /// Has a mutated modifier.
    Mutated,
    /// Has the `Crafted: true` spec.
    Crafted,
}

/// A parsed `PoE` 2 item.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Item {
    /// Rarity.
    pub rarity: Rarity,
    /// Title of a rare or unique item. For a normal or magic item, the only name line.
    pub name: String,
    /// Base type name. `None` for a magic item, whose base needs game data.
    pub base_name: Option<String>,
    /// Upstream id of the base, from a `Base Type Id:` line.
    pub base_id: Option<String>,
    /// Upstream base ids by base variant id, from `Base Type Id: <variant>=<id>` lines.
    pub variant_base_ids: BTreeMap<u32, String>,
    /// Text after `Item Class:`.
    pub item_class: Option<String>,
    /// Quality in percent.
    pub quality: Option<f64>,
    /// Item level.
    pub item_level: Option<u32>,
    /// Catalyst (`AlternateQualityTypes.Id`), for example `JewelleryQualityLife`.
    pub catalyst: Option<String>,
    /// Catalyst quality in percent.
    pub catalyst_quality: Option<f64>,
    /// Level and attribute requirements.
    pub requirements: Requirements,
    /// Class restriction from `Requires Class`.
    pub class_restriction: Option<String>,
    /// Number of rune sockets.
    pub sockets: u32,
    /// Socket count inferred from `SocketCount` modifiers when the text has no `Sockets:` line.
    pub inferred_sockets: Option<u32>,
    /// Number of jewel sockets that hold a jewel (`J` in a `Sockets:` line).
    pub jewel_sockets: u32,
    /// Socketed rune and soul core names. An empty socket is `None`.
    pub runes: Vec<String>,
    /// Spirit value.
    pub spirit: Option<f64>,
    /// Charm slot count.
    pub charm_slots: Option<u32>,
    /// Defense values.
    pub defenses: Defenses,
    /// Block chance in percent.
    pub block_chance: Option<f64>,
    /// Weapon values.
    pub weapon: WeaponStats,
    /// State markers.
    pub states: BTreeSet<ItemState>,
    /// The text has the details of the modifiers, as the game copies them. Their values do not
    /// have the modifier magnitudes.
    pub advanced_copy: bool,
    /// League name.
    pub league: Option<String>,
    /// Unique id of the item.
    pub unique_id: Option<String>,
    /// Prefix affix rolls.
    pub prefixes: Vec<Affix>,
    /// Suffix affix rolls.
    pub suffixes: Vec<Affix>,
    /// Variant names, in order. Variant ids start at 1.
    pub variants: Vec<String>,
    /// Selected variant id. It is the last variant when the item gives no selection.
    pub selected_variant: Option<u32>,
    /// Alternate variant ids, from `Selected Alt Variant` to `Selected Alt Variant Five`.
    pub selected_variant_alt: [Option<u32>; 5],
    /// Which alternate variants are enabled (`Has Alt Variant` to `Has Alt Variant Five`).
    pub has_alt_variant: [bool; 5],
    /// Whether the same variant can be selected more than once (`Allow Duplicate Variants: true`).
    pub allow_duplicate_variants: bool,
    /// Version names, in order. Version ids start at 1.
    pub versions: Vec<String>,
    /// Base variant names, in order. Base variant ids start at 1.
    pub base_variants: Vec<String>,
    /// Selected base variant id.
    pub selected_base: Option<u32>,
    /// Selected version and variant groups.
    pub variant_selection: VariantSelection,
    /// Enchantment lines.
    pub enchant_lines: Vec<ModLine>,
    /// Rune and soul core lines.
    pub rune_lines: Vec<ModLine>,
    /// Implicit lines.
    pub implicit_lines: Vec<ModLine>,
    /// The base of each variant or version, for a unique whose base differs between them.
    pub base_lines: Vec<ModLine>,
    /// Explicit lines.
    pub explicit_lines: Vec<ModLine>,
    /// Legacy roll positions, keyed by mod line ID (1-based `<ModRange id>`).
    pub mod_ranges: BTreeMap<u32, f64>,
}

impl Item {
    /// Returns `true` when the item has `state`.
    #[must_use]
    pub fn is(&self, state: ItemState) -> bool {
        self.states.contains(&state)
    }

    /// Returns the base id that the item text names, for a base name that several bases share.
    #[must_use]
    pub fn saved_base_id(&self) -> Option<&str> {
        self.base_id.as_deref().or_else(|| {
            self.selected_base
                .and_then(|variant| self.variant_base_ids.get(&variant))
                .map(String::as_str)
        })
    }

    /// Rune sockets of the `Sockets:` line. Upstream rebuilds and infers runes before it infers
    /// sockets from `SocketCount` modifiers (`Item.lua:1487`, `Item.lua:3168`), so the runes of
    /// inferred sockets do not apply.
    pub(crate) fn listed_sockets(&self) -> u32 {
        if self.inferred_sockets.is_some() {
            0
        } else {
            self.sockets
        }
    }

    /// Returns the lines that the selected variant shows. The order is enchant, rune,
    /// implicit, explicit.
    #[must_use]
    pub fn active_lines(&self) -> Vec<&ModLine> {
        self.enchant_lines
            .iter()
            .chain(&self.rune_lines)
            .chain(&self.implicit_lines)
            .chain(&self.explicit_lines)
            .filter(|line| self.is_line_active(line))
            .collect()
    }
}
