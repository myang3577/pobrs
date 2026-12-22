//! Item identity, properties, and validation for structured crafting.

mod sockets;

use std::ops::Range;

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::{ItemInfluence, ParsedItem};
use pob_poe2::item::{Item, ItemState};

pub use self::sockets::SocketLimits;
use self::sockets::poe1_sockets;
use super::super::is_variant_line;
use super::super::reader::ItemReader;
use super::anoint::{enchant_limit, instill_limit, item_can_anoint};
use super::catalyst::{BASE_MAX_CATALYST_QUALITY, poe2_max_catalyst_quality};
use super::identity::{Identity, item_class_from_text, variant_base_lines};
use super::text::CraftText;
use super::{ItemCraftPatch, ItemCraftState, TaggedModLine, compute_capabilities, invalid};
use crate::BuildError;

/// The influences in upstream `itemLib.influenceInfo.all` order.
pub(super) const INFLUENCES: [&str; 8] = [
    "Shaper",
    "Elder",
    "Warlord",
    "Hunter",
    "Crusader",
    "Redeemer",
    "Searing Exarch",
    "Eater of Worlds",
];

/// The influences before the eldritch ones (upstream `itemLib.influenceInfo.default`).
pub(super) const CONQUEROR_INFLUENCE_COUNT: usize = 6;

const SYNTHESIZED: &str = "Synthesised Item";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceKind {
    Implicit,
    Explicit,
    Rune,
}

impl SourceKind {
    pub(super) const fn from_implicit(implicit: bool) -> Self {
        if implicit {
            Self::Implicit
        } else {
            Self::Explicit
        }
    }
}

/// The lines of one modifier in the item text.
#[derive(Clone)]
pub(super) struct Source {
    pub(super) lines: Range<usize>,
    pub(super) kind: SourceKind,
    pub(super) roll_id: Option<u32>,
    /// Whether this is an active explicit modifier of a `PoE` 1 item.
    pub(super) active_explicit: bool,
    pub(super) crucible: bool,
}

impl Source {
    pub(super) const fn implicit(&self) -> bool {
        !matches!(self.kind, SourceKind::Explicit)
    }

    pub(super) fn editable(&self) -> bool {
        self.kind != SourceKind::Rune && self.roll_id.is_some()
    }
}

#[expect(clippy::struct_excessive_bools, reason = "independent item flags")]
pub(super) struct ParsedProperties {
    pub(super) rarity: String,
    pub(super) base_name: Option<String>,
    pub(super) enchant_limit: usize,
    /// Whether upstream crafts the item from its affixes (`Crafted: true` or advanced copy).
    pub(super) crafted: bool,
    quality: Option<u32>,
    corrupted: bool,
    sanctified: bool,
    implicit_mods_locked: bool,
    catalyst: Option<String>,
    catalyst_quality: Option<u32>,
    max_catalyst_quality: u32,
    influences: Vec<String>,
    synthesized: bool,
    /// The `PoE` 1 socket layout. `PoE` 2 reads its socket counts in `state`.
    socket_layout: String,
    socket_limits: Option<SocketLimits>,
    rune_sockets: u32,
}

/// The name of the catalyst with the `AlternateQualityTypes.Id` `id` in `data`.
fn catalyst_name(id: Option<&str>, data: Option<&GameDataBundle>) -> Option<String> {
    Some(data?.catalyst(id?)?.name.clone())
}

impl ParsedProperties {
    pub(super) fn poe1(
        item: ParsedItem,
        data: Option<&GameDataBundle>,
        parser: &pob_poe1::mod_parser::ModParser,
    ) -> Self {
        let enchant_limit = enchant_limit(
            [
                &item.enchants,
                &item.implicit_mods,
                &item.explicit_mods,
                &item.scourge_mods,
                &item.crucible_mods,
            ]
            .into_iter()
            .flatten()
            .map(|line| line.text.as_str()),
        );
        let catalyst = catalyst_name(item.catalyst.as_deref(), data);
        let influences = INFLUENCES
            .into_iter()
            .filter(|name| {
                ItemInfluence::from_item_line(&format!("{name} Item"))
                    .is_some_and(|influence| item.influences.contains(&influence))
            })
            .map(str::to_owned)
            .collect();
        let (socket_layout, socket_limits) = poe1_sockets(&item, data, parser);
        Self {
            rarity: format!("{:?}", item.rarity).to_ascii_uppercase(),
            base_name: item.base_name,
            enchant_limit,
            crafted: item.crafted,
            quality: item.quality.and_then(|quality| u32::try_from(quality).ok()),
            corrupted: item.corrupted,
            sanctified: false,
            implicit_mods_locked: item.implicit_mods_locked,
            catalyst_quality: catalyst
                .as_ref()
                .map(|_| item.catalyst_quality.unwrap_or(BASE_MAX_CATALYST_QUALITY)),
            max_catalyst_quality: BASE_MAX_CATALYST_QUALITY,
            catalyst,
            influences,
            synthesized: item.influences.contains(&ItemInfluence::Synthesized),
            socket_layout,
            socket_limits,
            rune_sockets: 0,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked nonnegative item quality in the u32 range"
    )]
    pub(super) fn poe2(item: Item, data: Option<&GameDataBundle>) -> Self {
        let catalyst = catalyst_name(item.catalyst.as_deref(), data);
        let max_catalyst_quality = poe2_max_catalyst_quality(&item);
        let enchant_limit = instill_limit(&item);
        let quality = item
            .quality
            .filter(|&quality| (0.0..=f64::from(u32::MAX)).contains(&quality))
            .map(|quality| quality.round() as u32);
        let base_name = data
            .and_then(|data| pob_poe2::calc::find_base(data, &item))
            .map(|base| base.name.clone())
            .or(item.base_name);
        Self {
            rarity: format!("{:?}", item.rarity).to_ascii_uppercase(),
            base_name,
            enchant_limit,
            crafted: item.states.contains(&ItemState::Crafted),
            quality,
            corrupted: item.states.contains(&ItemState::Corrupted)
                || item.states.contains(&ItemState::DoubleCorrupted),
            sanctified: item.states.contains(&ItemState::Sanctified),
            implicit_mods_locked: false,
            catalyst_quality: catalyst.as_ref().map(|_| {
                item.catalyst_quality
                    .map_or(BASE_MAX_CATALYST_QUALITY, |quality| quality.max(0.0) as u32)
            }),
            max_catalyst_quality,
            catalyst,
            influences: Vec::new(),
            synthesized: false,
            socket_layout: String::new(),
            socket_limits: None,
            rune_sockets: item.sockets,
        }
    }

    pub(super) fn state(
        self,
        game: Game,
        identity: &Identity,
        text: &str,
        mods: Vec<TaggedModLine>,
        anoints: Vec<String>,
        data: Option<&GameDataBundle>,
    ) -> ItemCraftState {
        let sockets = if game == Game::Poe1 {
            self.socket_layout
        } else {
            format_socket_counts(self.rune_sockets, jewel_sockets(text))
        };
        let capabilities = compute_capabilities(
            game,
            &identity.base,
            text,
            &sockets,
            &mods,
            self.sanctified,
            self.implicit_mods_locked,
            data,
        );
        let can_anoint = item_can_anoint(
            game,
            &identity.base,
            item_class_from_text(text),
            text,
            &mods,
            data,
        );
        let anoint_slots = if can_anoint { self.enchant_limit } else { 0 };
        let enchant_slots = if capabilities.dialogs.can_enchant {
            self.enchant_limit.min(2)
        } else {
            0
        };
        ItemCraftState {
            rarity: self.rarity,
            name: identity.name.clone(),
            base_name: identity.base.clone(),
            base_lines: data.map_or_default(|data| variant_base_lines(text, data)),
            quality: self.quality,
            corrupted: self.corrupted,
            anoints,
            catalyst: self.catalyst,
            catalyst_quality: self.catalyst_quality,
            max_catalyst_quality: self.max_catalyst_quality,
            influences: self.influences,
            synthesized: game == Game::Poe1 && (self.synthesized || identity.synthesized_prefix),
            sockets,
            socket_limits: self.socket_limits,
            anoint_slots,
            enchant_slots,
            can_corrupt: capabilities.dialogs.can_corrupt,
            can_add_implicit: capabilities.dialogs.can_add_implicit,
            foulborn: Vec::new(),
            cluster: None,
            cluster_notable_positions: Vec::new(),
            affix_slots: Vec::new(),
            catalyst_options: capabilities.catalyst_options,
            influence_options: capabilities.influence_options,
            can_socket: capabilities.can_socket,
            mods,
        }
    }
}

pub(super) fn is_property(line: &str) -> bool {
    let key = line.split_once(':').map_or(line, |(key, _)| key);
    is_variant_line(line)
        || line.starts_with("Requires ")
        || line.starts_with("Quality (")
        || ItemInfluence::from_item_line(line).is_some()
        || matches!(
            key,
            "Item Class"
                | "Rarity"
                | "Item Level"
                | "Quality"
                | "Sockets"
                | "Implicits"
                | "Corrupted"
                | "Twice Corrupted"
                | "Mirrored"
                | "Sanctified"
                | "Split"
                | "Requirements"
                | "Level"
                | "LevelReq"
                | "Armour"
                | "Evasion"
                | "Evasion Rating"
                | "Energy Shield"
                | "Ward"
                | "Runic Ward"
                | "Spirit"
                | "Charm Slots"
                | "Block Chance"
                | "Block chance"
                | "Chance to Block"
                | "Physical Damage"
                | "Elemental Damage"
                | "Fire Damage"
                | "Cold Damage"
                | "Lightning Damage"
                | "Chaos Damage"
                | "Critical Hit Chance"
                | "Attacks per Second"
                | "Weapon Range"
                | "Reload Time"
                | "Rune"
                | "Catalyst"
                | "CatalystQuality"
                | "Unique ID"
                | "Base Type Id"
                | "Unidentified"
                | "League"
                | "Source"
                | "Note"
                | "Upgrade"
                | "Unreleased"
                | "Crafted"
                | "Prefix"
                | "Suffix"
                | "Prefixes"
                | "Suffixes"
                | "Talisman Tier"
                | "Cluster Jewel Skill"
                | "Cluster Jewel Node Count"
                | "Synthesised Item"
                | "Allow Duplicate Variants"
                | "Limited to"
                | "Radius"
                | "Foil Unique"
                | "Memory Strands"
                | "Desecrated Prefix"
                | "Desecrated Suffix"
        )
        || line.starts_with("Foil Unique (")
}

pub(super) fn same_line_field(line: &str, key: &str) -> bool {
    line.strip_prefix(key)
        .is_some_and(|rest| rest.starts_with(':'))
}

impl CraftText {
    pub(super) fn edit_properties(
        &mut self,
        game: Game,
        patch: &ItemCraftPatch,
        data: Option<&GameDataBundle>,
    ) -> Result<(), BuildError> {
        if let Some(value) = patch.quality {
            if value > 30 {
                return Err(invalid("quality must be in 0..=30"));
            }
            self.set_properties(
                |line| same_line_field(line, "Quality"),
                [format!("Quality: +{value}%")],
            );
        }
        self.edit_flags(patch);
        if let Some(sockets) = &patch.sockets {
            let sockets = checked_sockets(game, sockets)?;
            let replacement = (!sockets.is_empty()).then(|| format!("Sockets: {sockets}"));
            self.set_properties(|line| same_line_field(line, "Sockets"), replacement);
        }
        if let Some(influences) = &patch.influences {
            let lines = checked_influences(influences)?;
            self.set_properties(is_influence, lines);
        }
        self.edit_catalyst(game, patch, data)?;
        Ok(())
    }

    fn edit_flags(&mut self, patch: &ItemCraftPatch) {
        // A new header keeps the synthesis of the item.
        if patch.rarity.is_some() && self.properties.synthesized {
            self.set_properties(|line| line == SYNTHESIZED, [SYNTHESIZED.to_owned()]);
        }
    }
}

fn is_influence(line: &str) -> bool {
    line.strip_suffix(" Item")
        .is_some_and(|name| INFLUENCES.contains(&name))
}

fn checked_influences(influences: &[String]) -> Result<Vec<String>, BuildError> {
    if influences.len() > 2 {
        return Err(invalid("select at most two influences"));
    }
    let mut lines = Vec::new();
    for name in influences {
        let name = INFLUENCES
            .iter()
            .find(|known| known.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| invalid(format!("unknown influence '{name}'")))?;
        let line = format!("{name} Item");
        if lines.contains(&line) {
            return Err(invalid("select distinct influences"));
        }
        lines.push(line);
    }
    Ok(lines)
}

fn format_socket_counts(runes: u32, jewels: u32) -> String {
    std::iter::repeat_n("S", runes as usize)
        .chain(std::iter::repeat_n("J", jewels as usize))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Number of `PoE` 2 jewel sockets (`J`) in the `Sockets:` lines of `text`.
fn jewel_sockets(text: &str) -> u32 {
    let count = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Sockets:"))
        .map(|sockets| sockets.matches('J').count())
        .sum::<usize>();
    u32::try_from(count).unwrap_or(0)
}

/// The socket layout of a patch. A `PoE` 2 layout has up to six rune sockets (`S`) and up to six
/// jewel sockets (`J`), as the `S` and `J` boxes of upstream `ItemsTab` allow.
fn checked_sockets(game: Game, sockets: &str) -> Result<String, BuildError> {
    let groups = sockets.to_ascii_uppercase();
    if groups.trim().contains(['\r', '\n']) {
        return Err(invalid("sockets must be on one line"));
    }
    if game == Game::Poe2 {
        let runes = groups.matches('S').count();
        let jewels = groups.matches('J').count();
        if runes > 6
            || jewels > 6
            || groups
                .chars()
                .any(|c| !matches!(c, 'S' | 'J') && !c.is_ascii_whitespace())
        {
            return Err(invalid("PoE 2 accepts up to six S and six J sockets"));
        }
        return Ok(format_socket_counts(
            u32::try_from(runes).unwrap_or(0),
            u32::try_from(jewels).unwrap_or(0),
        ));
    }
    if groups
        .split_ascii_whitespace()
        .flat_map(|group| group.split('-'))
        .any(|socket| !matches!(socket, "R" | "G" | "B" | "W" | "A"))
    {
        return Err(invalid(
            "PoE 1 sockets must use R, G, B, W, or A in linked groups",
        ));
    }
    Ok(groups
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" "))
}

/// Reads the properties and the modifier lines of an item.
pub(super) fn parsed_sources(
    raw: &RawItem,
    reader: &ItemReader<'_>,
) -> (ParsedProperties, Vec<Source>) {
    match reader.mod_parser() {
        crate::GameModParser::Poe1(parser) => {
            let (parsed, sources) = ParsedItem::craft_sources(raw, reader.poe1_options(), parser);
            let sources = sources
                .into_iter()
                .map(|source| Source {
                    lines: source.line..source.line + 1,
                    kind: SourceKind::from_implicit(source.implicit),
                    roll_id: Some(source.roll_id),
                    active_explicit: source.active_explicit,
                    crucible: source.crucible,
                })
                .collect();
            (
                ParsedProperties::poe1(parsed, reader.data(), parser),
                sources,
            )
        }
        crate::GameModParser::Poe2(parser) => {
            let (parsed, sources) = Item::craft_sources(raw, reader.data(), parser);
            let sources = sources
                .into_iter()
                .map(|source| Source {
                    lines: source.lines,
                    kind: if source.rune {
                        SourceKind::Rune
                    } else {
                        SourceKind::from_implicit(source.implicit)
                    },
                    roll_id: source.roll_id,
                    active_explicit: false,
                    crucible: false,
                })
                .collect();
            (ParsedProperties::poe2(parsed, reader.data()), sources)
        }
    }
}
