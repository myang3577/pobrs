//! Data types for parsed `PoE` 1 items.

use std::collections::BTreeMap;

use pob_core::mod_scalability::ModScalability;
use serde::{Deserialize, Serialize};

use pob_core::item::variant::VariantSelection;

/// Item rarity. `Relic` is a foil unique.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemRarity {
    /// White item.
    Normal,
    /// Blue item.
    Magic,
    /// Yellow item.
    Rare,
    /// Unique item.
    #[default]
    Unique,
    /// Foil unique item.
    Relic,
}

impl ItemRarity {
    /// Parses a rarity name, ignoring case. Returns `None` for unknown names.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "NORMAL" => Some(Self::Normal),
            "MAGIC" => Some(Self::Magic),
            "RARE" => Some(Self::Rare),
            "UNIQUE" => Some(Self::Unique),
            "RELIC" => Some(Self::Relic),
            _ => None,
        }
    }

    /// Returns true for `Unique` and `Relic`.
    #[must_use]
    pub const fn is_unique(self) -> bool {
        matches!(self, Self::Unique | Self::Relic)
    }

    /// Returns true when the item keeps a base type line instead of a title (`Normal`, `Magic`).
    #[must_use]
    pub const fn name_is_base(self) -> bool {
        matches!(self, Self::Normal | Self::Magic)
    }
}

/// Socket color. `A` is abyssal and `D` is a delve resonator socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SocketColor {
    /// Red (strength).
    R,
    /// Green (dexterity).
    G,
    /// Blue (intelligence).
    B,
    /// White.
    W,
    /// Abyssal.
    A,
    /// Delve.
    D,
}

impl SocketColor {
    /// Parses a socket letter.
    #[must_use]
    pub const fn from_char(c: char) -> Option<Self> {
        match c {
            'R' => Some(Self::R),
            'G' => Some(Self::G),
            'B' => Some(Self::B),
            'W' => Some(Self::W),
            'A' => Some(Self::A),
            'D' => Some(Self::D),
            _ => None,
        }
    }

    /// Returns the socket letter.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::R => 'R',
            Self::G => 'G',
            Self::B => 'B',
            Self::W => 'W',
            Self::A => 'A',
            Self::D => 'D',
        }
    }
}

/// Color of the sockets of a base with these attribute requirements.
pub(crate) fn default_socket_color(str_req: u32, dex_req: u32, int_req: u32) -> SocketColor {
    let max = str_req.max(dex_req).max(int_req);
    if max == dex_req {
        SocketColor::G
    } else if max == int_req {
        SocketColor::B
    } else {
        SocketColor::R
    }
}

/// A group of linked sockets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSocketGroup {
    /// Socket colors in link order.
    pub sockets: Vec<SocketColor>,
}

/// Item influence or other item-wide modifier source shown as `<name> Item`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemInfluence {
    /// Shaper.
    Shaper,
    /// Elder.
    Elder,
    /// Crusader.
    Crusader,
    /// Redeemer (`eyrie`).
    Redeemer,
    /// Hunter (`basilisk`).
    Hunter,
    /// Warlord (`adjudicator`).
    Warlord,
    /// Searing Exarch (`cleansing`).
    SearingExarch,
    /// Eater of Worlds (`tangle`).
    EaterOfWorlds,
    /// Synthesised item.
    Synthesised,
    /// Fractured item.
    Fractured,
}

impl ItemInfluence {
    /// The six conqueror and elder influences set by "Has Elder, Shaper and all Conqueror
    /// Influences". Matches `itemLib.influenceInfo.default`.
    pub const DEFAULT: [Self; 6] = [
        Self::Shaper,
        Self::Elder,
        Self::Warlord,
        Self::Hunter,
        Self::Crusader,
        Self::Redeemer,
    ];

    /// Maps an item text line such as `Shaper Item` to an influence.
    #[must_use]
    pub fn from_item_line(line: &str) -> Option<Self> {
        match line {
            "Shaper Item" => Some(Self::Shaper),
            "Elder Item" => Some(Self::Elder),
            "Warlord Item" => Some(Self::Warlord),
            "Hunter Item" => Some(Self::Hunter),
            "Crusader Item" => Some(Self::Crusader),
            "Redeemer Item" => Some(Self::Redeemer),
            "Searing Exarch Item" => Some(Self::SearingExarch),
            "Eater of Worlds Item" => Some(Self::EaterOfWorlds),
            "Synthesised Item" => Some(Self::Synthesised),
            "Fractured Item" => Some(Self::Fractured),
            _ => None,
        }
    }
}

/// Flags, range, and variant data attached to a mod line by `{...}` prefixes and `(flag)` suffixes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream line flag set"
)]
pub struct ItemModTags {
    /// `{crafted}` or `(crafted)`.
    pub crafted: bool,
    /// `{fractured}` or `(fractured)`.
    pub fractured: bool,
    /// `{enchant}` or `(enchant)`. Also sets `crafted` and `implicit`.
    pub enchant: bool,
    /// `{implicit}` or `(implicit)`.
    pub implicit: bool,
    /// `{scourge}`.
    pub scourge: bool,
    /// `{crucible}`.
    pub crucible: bool,
    /// `{mutated}` (foulborn).
    pub mutated: bool,
    /// `{custom}`.
    pub custom: bool,
    /// `{disabled}`.
    pub disabled: bool,
    /// `{eater}`.
    pub eater: bool,
    /// `{exarch}`.
    pub exarch: bool,
    /// `{synthesis}`.
    pub synthesis: bool,
    /// `{unscalable}` or the `- Unscalable Value` suffix.
    pub unscalable: bool,
    /// `{prefix}`.
    pub prefix: bool,
    /// `{suffix}`.
    pub suffix: bool,
    /// `{unveiled}`.
    pub unveiled: bool,
    /// `{vestigial}`.
    pub vestigial: bool,
    /// Roll position from 0 to 1 (`{range:0.5}`). Parsed lines default to 0.5.
    pub range: Option<f64>,
    /// True when `range` was derived from a `value(min-max)` line.
    pub range_from_value: bool,
    /// Corrupted-item value multiplier (`{corruptedRange:1.22}`).
    pub corrupted_range: Option<f64>,
    /// Variant ids this line applies to (`{variant:1,2}`).
    pub variant: Option<Vec<u32>>,
    /// Version ids this line applies to (`{version:1}`).
    pub version: Option<Vec<u32>>,
    /// Variant group ids this line belongs to (`{group:1}`).
    pub group: Option<Vec<u32>>,
    /// Mod tag names (`{tags:life,physical_damage}`).
    pub tags: Vec<String>,
    /// Mod group name (`{modGroup:x}`).
    pub mod_group: Option<String>,
    /// Catalyst multiplier applied to the displayed values.
    pub value_scalar: Option<f64>,
    /// Advanced copy stat order used to sort explicit lines.
    pub order: Option<u32>,
}

/// One modifier line of an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemModLine {
    /// Line as written in the item text, with any section prefix and suffix applied.
    pub raw: String,
    /// Mod text without `{...}` prefixes, `(flag)` suffixes, or `value(min-max)` markers.
    /// Ranged values keep the `(min-max)` form so [`super::tools::apply_range`] can resolve them.
    pub text: String,
    /// Flags, range, and variant data.
    pub tags: ItemModTags,
    /// Index of the line in the item text. `None` for a line of the base.
    pub source: Option<usize>,
}

/// A prefix or suffix entry from `Prefix:` / `Suffix:` spec lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemAffix {
    /// Mod id (or `None`).
    pub mod_id: String,
    /// Roll positions. One value, or one per range in the line.
    pub range: Vec<f64>,
    /// True when the affix is fractured.
    pub fractured: bool,
}

/// Parsed `PoE` 1 item.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the upstream item flag set"
)]
pub struct ParsedItem {
    /// Rules for the values of modifier lines.
    #[serde(skip)]
    pub(super) mod_scalability: ModScalability,
    /// Item rarity.
    pub rarity: ItemRarity,
    /// Name line of a rare or unique item. `None` for normal and magic items.
    pub title: Option<String>,
    /// Base type name.
    pub base_name: Option<String>,
    /// Display name. Rare and unique items use `title, base`.
    pub name: String,
    /// Text before the base type in a magic item name.
    pub name_prefix: String,
    /// Text after the base type in a magic item name.
    pub name_suffix: String,
    /// Item class from the `Item Class:` line.
    pub item_class: Option<String>,
    /// Unique ID.
    pub unique_id: Option<String>,
    /// Item level.
    pub item_level: Option<u32>,
    /// Quality percent. Normalised for known bases like upstream `NormaliseQuality`.
    pub quality: Option<i32>,
    /// Required level.
    pub level_req: Option<u32>,
    /// Required strength.
    pub str_req: u32,
    /// Required dexterity.
    pub dex_req: u32,
    /// Required intelligence.
    pub int_req: u32,
    /// Socket groups.
    pub sockets: Vec<ItemSocketGroup>,
    /// Corrupted flag.
    pub corrupted: bool,
    /// Mirrored flag.
    pub mirrored: bool,
    /// Split flag.
    pub split: bool,
    /// Influences, in text order.
    pub influences: Vec<ItemInfluence>,
    /// Implicit mod lines.
    pub implicit_mods: Vec<ItemModLine>,
    /// Enchant mod lines.
    pub enchants: Vec<ItemModLine>,
    /// Explicit mod lines.
    pub explicit_mods: Vec<ItemModLine>,
    /// Scourge mod lines.
    pub scourge_mods: Vec<ItemModLine>,
    /// Crucible mod lines.
    pub crucible_mods: Vec<ItemModLine>,
    /// Buff lines the base flask grants. They come from the base, not from the item text, and
    /// `ModRange` ids count them first.
    pub buff_mods: Vec<ItemModLine>,
    /// `Requires Class` lines (all variants).
    pub class_requirement_mods: Vec<ItemModLine>,
    /// Prefix entries from `Prefix:` lines.
    pub prefixes: Vec<ItemAffix>,
    /// Suffix entries from `Suffix:` lines.
    pub suffixes: Vec<ItemAffix>,
    /// Variant names from `Variant:` lines.
    pub variant_list: Vec<String>,
    /// Version names from `Version:` lines.
    pub version_list: Vec<String>,
    /// Selected variant (`Selected Variant:`), clamped to the variant list.
    pub selected_variant: Option<u32>,
    /// Selected alternate variants 1 to 5. Index 0 is `Selected Alt Variant`.
    pub selected_variant_alt: [Option<u32>; 5],
    /// Which alternate variants are enabled (`Has Alt Variant ...`).
    pub has_alt_variant: [bool; 5],
    /// Variant group and version selection state.
    pub variant_selection: VariantSelection,
    /// Roll positions for mod lines, keyed by mod line ID (1-based `<ModRange id>`).
    pub mod_ranges: BTreeMap<u32, f64>,
    /// Displayed armour.
    pub armour_base: Option<u32>,
    /// Displayed evasion.
    pub evasion_base: Option<u32>,
    /// Displayed energy shield.
    pub energy_shield_base: Option<u32>,
    /// Displayed ward.
    pub ward_base: Option<u32>,
    /// `ArmourBasePercentile`.
    pub armour_base_percentile: Option<f64>,
    /// `EvasionBasePercentile`.
    pub evasion_base_percentile: Option<f64>,
    /// `EnergyShieldBasePercentile`.
    pub energy_shield_base_percentile: Option<f64>,
    /// `WardBasePercentile`.
    pub ward_base_percentile: Option<f64>,
    /// Block chance percent.
    pub block_chance: Option<u32>,
    /// Minimum physical damage of a weapon.
    pub weapon_phys_min: Option<u32>,
    /// Maximum physical damage of a weapon.
    pub weapon_phys_max: Option<u32>,
    /// Attacks per second of a weapon.
    pub weapon_aps: Option<f64>,
    /// Critical strike chance percent of a weapon.
    pub weapon_crit: Option<f64>,
    /// Talisman tier.
    pub talisman_tier: Option<u32>,
    /// Class restriction from `Requires Class`.
    pub class_restriction: Option<String>,
    /// League tag.
    pub league: Option<String>,
    /// Source note.
    pub source: Option<String>,
    /// Free note.
    pub note: Option<String>,
    /// Jewel radius label.
    pub jewel_radius_label: Option<String>,
    /// Jewel limit (`Limited to:`).
    pub limit: Option<u32>,
    /// Catalyst index (1-based) into the catalyst list.
    pub catalyst: Option<u32>,
    /// Catalyst quality percent.
    pub catalyst_quality: Option<u32>,
    /// Foil type of a relic.
    pub foil_type: Option<String>,
    /// Item can be anointed.
    pub can_be_anointed: bool,
    /// Item can have a second enchantment.
    pub can_have_two_enchants: bool,
    /// Item can have a third enchantment.
    pub can_have_three_enchants: bool,
    /// Item can have a fourth enchantment.
    pub can_have_four_enchants: bool,
    /// Item can have only support skills in its crucible tree.
    pub can_have_only_support_skills_crucible_tree: bool,
    /// Item can have a shield crucible tree.
    pub can_have_shield_crucible_tree: bool,
    /// Item can have a two-handed sword crucible tree.
    pub can_have_two_handed_sword_crucible_tree: bool,
    /// Item can have eldritch influence.
    pub can_have_eldritch_influence: bool,
    /// Modifier tags that the item cannot roll, from `Cannot roll Caster Modifiers` and
    /// `Cannot roll Attack Modifiers` (upstream `restrictTag`).
    pub cannot_roll_tags: Vec<String>,
    /// The only damage types whose modifiers the item can roll, from `Cannot roll Modifiers of
    /// Non-Cold Damage Types` and the like (upstream `restrictDamageType`).
    pub only_damage_types: Vec<String>,
    /// Implicit modifiers cannot be changed.
    pub implicit_mods_locked: bool,
    /// Prefix limit adjustment from "+N Prefix Modifiers allowed".
    pub prefix_limit: Option<i32>,
    /// Suffix limit adjustment from "+N Suffix Modifiers allowed".
    pub suffix_limit: Option<i32>,
    /// Crafted flag from `Crafted: true` or advanced copy.
    pub crafted: bool,
    /// Unreleased flag.
    pub unreleased: bool,
    /// Foulborn flag.
    pub foulborn: bool,
    /// Veiled flag.
    pub veiled: bool,
    /// Text used advanced copy format (`{ ... }` headers or `(min-max)` ranges).
    pub advanced_copy: bool,
    /// Allow the same variant to be selected more than once.
    pub allow_duplicate_variants: bool,
    /// Memory strands.
    pub memory_strands: Option<u32>,
    /// Intangibility value.
    pub intangibility: Option<u32>,
    /// Upgrade paths.
    pub upgrade_paths: Vec<String>,
}
