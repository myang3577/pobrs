//! Item identity, properties, and validation for structured crafting.

mod sockets;

use std::ops::Range;

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::{ItemInfluence, ParsedItem};
use pob_poe2::item::{CATALYSTS, Item, ItemState};

pub use self::sockets::SocketLimits;
use self::sockets::poe1_sockets;
use super::super::is_variant_line;
use super::super::reader::ItemReader;
use super::anoint::{enchant_limit, instill_limit, item_can_anoint};
use super::identity::{Identity, item_class_from_text, variant_base_lines};
use super::text::CraftText;
use super::{ItemCraftPatch, ItemCraftState, TaggedModLine, compute_capabilities, invalid};
use crate::AppError;

const INFLUENCES: [&str; 8] = [
    "Shaper",
    "Elder",
    "Crusader",
    "Redeemer",
    "Hunter",
    "Warlord",
    "Searing Exarch",
    "Eater of Worlds",
];

const SYNTHESISED: &str = "Synthesised Item";

/// The lines of one modifier in the item text.
#[derive(Clone)]
pub(super) struct Source {
    pub(super) lines: Range<usize>,
    pub(super) implicit: bool,
    pub(super) roll_id: Option<u32>,
    /// Whether this is an active explicit modifier of a `PoE` 1 item.
    pub(super) active_explicit: bool,
    pub(super) crucible: bool,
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
    twice_corrupted: bool,
    mirrored: bool,
    catalyst: Option<String>,
    catalyst_quality: Option<u32>,
    influences: Vec<String>,
    synthesised: bool,
    /// The `PoE` 1 socket layout. `PoE` 2 reads its socket counts in `state`.
    socket_layout: String,
    socket_limits: Option<SocketLimits>,
    rune_sockets: u32,
}

impl ParsedProperties {
    pub(super) fn poe1(item: ParsedItem, data: Option<&GameDataBundle>) -> Self {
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
        let catalyst = item
            .catalyst
            .and_then(|id| id.checked_sub(1))
            .and_then(|index| ParsedItem::CATALYST_NAMES.get(index as usize))
            .map(|&name| name.to_owned());
        let influences = INFLUENCES
            .into_iter()
            .filter(|name| {
                ItemInfluence::from_item_line(&format!("{name} Item"))
                    .is_some_and(|influence| item.influences.contains(&influence))
            })
            .map(str::to_owned)
            .collect();
        let (socket_layout, socket_limits) = poe1_sockets(&item, data);
        Self {
            rarity: format!("{:?}", item.rarity).to_ascii_uppercase(),
            base_name: item.base_name,
            enchant_limit,
            crafted: item.crafted,
            quality: item.quality.and_then(|quality| u32::try_from(quality).ok()),
            corrupted: item.corrupted,
            twice_corrupted: false,
            mirrored: item.mirrored,
            catalyst_quality: catalyst
                .as_ref()
                .map(|_| item.catalyst_quality.unwrap_or(20)),
            catalyst,
            influences,
            synthesised: item.influences.contains(&ItemInfluence::Synthesised),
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
        let catalyst = item.catalyst.map(|id| CATALYSTS[id]);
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
            corrupted: item.states.contains(&ItemState::Corrupted),
            twice_corrupted: item.states.contains(&ItemState::DoubleCorrupted),
            mirrored: item.states.contains(&ItemState::Mirrored),
            catalyst: catalyst.map(|catalyst| catalyst.name.to_owned()),
            catalyst_quality: catalyst.map(|_| {
                item.catalyst_quality
                    .map_or(20, |quality| quality.max(0.0) as u32)
            }),
            influences: Vec::new(),
            synthesised: false,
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
        let capabilities = compute_capabilities(game, &identity.base, text, &sockets, &mods, data);
        let can_anoint = item_can_anoint(
            game,
            &identity.base,
            item_class_from_text(text),
            text,
            &mods,
            data,
            false,
        );
        let anoint_slots = if can_anoint { self.enchant_limit } else { 0 };
        ItemCraftState {
            rarity: self.rarity,
            name: identity.name.clone(),
            base_name: identity.base.clone(),
            base_lines: data.map_or_default(|data| variant_base_lines(text, data)),
            quality: self.quality,
            corrupted: self.corrupted,
            twice_corrupted: self.twice_corrupted,
            mirrored: self.mirrored,
            anoints,
            catalyst: self.catalyst,
            catalyst_quality: self.catalyst_quality,
            influences: self.influences,
            synthesised: game == Game::Poe1 && (self.synthesised || identity.synthesised_prefix),
            sockets,
            socket_limits: self.socket_limits,
            anoint_slots,
            foulborn: Vec::new(),
            cluster: None,
            can_catalyst: capabilities.can_catalyst,
            can_influence: capabilities.can_influence,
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
    ) -> Result<(), AppError> {
        if let Some(value) = patch.quality {
            if value > 30 {
                return Err(invalid("quality must be in 0..=30"));
            }
            self.set_properties(
                |line| same_line_field(line, "Quality"),
                [format!("Quality: +{value}%")],
            );
        }
        self.edit_flags(patch)?;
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

    fn edit_flags(&mut self, patch: &ItemCraftPatch) -> Result<(), AppError> {
        if patch.corrupted == Some(false) && patch.twice_corrupted == Some(true) {
            return Err(invalid("twice corrupted requires corruption"));
        }
        if patch.corrupted.is_some() || patch.twice_corrupted.is_some() {
            let twice = patch.corrupted != Some(false)
                && patch
                    .twice_corrupted
                    .unwrap_or(self.properties.twice_corrupted);
            let corrupted = patch.corrupted.unwrap_or(self.properties.corrupted) || twice;
            let line = if twice {
                "Twice Corrupted"
            } else {
                "Corrupted"
            };
            self.set_properties(
                |line| matches!(line, "Twice Corrupted" | "Corrupted"),
                corrupted.then(|| line.to_owned()),
            );
        }
        if patch.base_name.is_some() {
            self.set_properties(
                |line| same_line_field(line, "Base Type Id"),
                patch
                    .base_type_id
                    .as_ref()
                    .map(|id| format!("Base Type Id: {id}")),
            );
        }
        let header_rewritten = patch.base_name.is_some() || patch.rarity.is_some();
        let synthesised = patch
            .synthesised
            .or_else(|| (header_rewritten && self.properties.synthesised).then_some(true));
        for (value, name) in [(patch.mirrored, "Mirrored"), (synthesised, SYNTHESISED)] {
            if let Some(value) = value {
                self.set_properties(|line| line == name, value.then(|| name.to_owned()));
            }
        }
        Ok(())
    }
}

fn is_influence(line: &str) -> bool {
    line.strip_suffix(" Item")
        .is_some_and(|name| INFLUENCES.contains(&name))
}

fn checked_influences(influences: &[String]) -> Result<Vec<String>, AppError> {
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
fn checked_sockets(game: Game, sockets: &str) -> Result<String, AppError> {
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
    match reader.game() {
        Game::Poe1 => {
            let (parsed, sources) = ParsedItem::craft_sources(raw, reader.poe1_options());
            let sources = sources
                .into_iter()
                .map(|source| Source {
                    lines: source.line..source.line + 1,
                    implicit: source.implicit,
                    roll_id: Some(source.roll_id),
                    active_explicit: source.active_explicit,
                    crucible: source.crucible,
                })
                .collect();
            (ParsedProperties::poe1(parsed, reader.data()), sources)
        }
        Game::Poe2 => {
            let (parsed, sources) = Item::craft_sources(raw, reader.data());
            let sources = sources
                .into_iter()
                .map(|source| Source {
                    lines: source.lines,
                    implicit: source.implicit,
                    roll_id: source.roll_id,
                    active_explicit: false,
                    crucible: false,
                })
                .collect();
            (ParsedProperties::poe2(parsed, reader.data()), sources)
        }
    }
}
