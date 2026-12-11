//! Item identity, properties, and validation for structured crafting.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::{ItemInfluence, ParsedItem};
use pob_poe2::item::{Item, ItemState};

use super::super::is_variant_line;
use super::identity::{Identity, resolve_base};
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

#[expect(clippy::struct_excessive_bools, reason = "independent item flags")]
pub(super) struct ParsedProperties {
    pub(super) rarity: String,
    pub(super) base_name: Option<String>,
    quality: Option<u32>,
    corrupted: bool,
    twice_corrupted: bool,
    mirrored: bool,
    catalyst: Option<String>,
    catalyst_quality: Option<u32>,
    influences: Vec<String>,
    synthesised: bool,
    rune_sockets: u32,
}

impl ParsedProperties {
    pub(super) fn poe1(item: ParsedItem) -> Self {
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
        Self {
            rarity: format!("{:?}", item.rarity).to_ascii_uppercase(),
            base_name: item.base_name,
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
            rune_sockets: 0,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked nonnegative item quality in the u32 range"
    )]
    pub(super) fn poe2(item: Item, data: Option<&GameDataBundle>) -> Self {
        let quality = item
            .quality
            .filter(|&quality| (0.0..=f64::from(u32::MAX)).contains(&quality))
            .map(|quality| quality.round() as u32);
        let base_name = item.base_name.or_else(|| {
            data?
                .bases
                .iter()
                .filter(|base| item.name.contains(&base.name))
                .max_by_key(|base| base.name.len())
                .map(|base| base.name.clone())
        });
        Self {
            rarity: format!("{:?}", item.rarity).to_ascii_uppercase(),
            base_name,
            quality,
            corrupted: item.states.contains(&ItemState::Corrupted),
            twice_corrupted: item.states.contains(&ItemState::DoubleCorrupted),
            mirrored: item.states.contains(&ItemState::Mirrored),
            catalyst: None,
            catalyst_quality: None,
            influences: Vec::new(),
            synthesised: false,
            rune_sockets: item.sockets,
        }
    }

    pub(super) fn state(
        self,
        game: Game,
        identity: &Identity,
        text: &str,
        mods: Vec<TaggedModLine>,
        anoint: Option<String>,
        data: Option<&GameDataBundle>,
    ) -> ItemCraftState {
        let sockets = if game == Game::Poe1 {
            text.lines()
                .filter_map(|line| line.trim().strip_prefix("Sockets:"))
                .next_back()
                .unwrap_or_default()
                .trim()
                .to_owned()
        } else {
            format_socket_counts(self.rune_sockets, 0)
        };
        let capabilities = compute_capabilities(game, &identity.base, text, &sockets, &mods, data);
        ItemCraftState {
            rarity: self.rarity,
            name: identity.name.clone(),
            base_name: identity.base.clone(),
            quality: self.quality,
            corrupted: self.corrupted,
            twice_corrupted: self.twice_corrupted,
            mirrored: self.mirrored,
            anoint,
            catalyst: self.catalyst,
            catalyst_quality: self.catalyst_quality,
            influences: self.influences,
            synthesised: game == Game::Poe1 && (self.synthesised || identity.synthesised_prefix),
            sockets,
            can_anoint: capabilities.can_anoint,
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

fn same_line_field(line: &str, key: &str) -> bool {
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
            let sockets = checked_sockets(game, sockets, self.item_jewel_sockets())?;
            let replacement = (!sockets.is_empty()).then(|| format!("Sockets: {sockets}"));
            self.set_properties(|line| same_line_field(line, "Sockets"), replacement);
        }
        if let Some(influences) = &patch.influences {
            let lines = checked_influences(influences)?;
            self.set_properties(is_influence, lines);
        }
        self.edit_catalyst(patch, data)?;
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

    fn edit_catalyst(
        &mut self,
        patch: &ItemCraftPatch,
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
        if patch.catalyst.is_none() && patch.catalyst_quality.is_none() {
            return Ok(());
        }
        let catalyst = match &patch.catalyst {
            Some(catalyst) => catalyst.as_deref(),
            None => self.properties.catalyst.as_deref(),
        };
        let base_name = patch
            .base_name
            .as_deref()
            .unwrap_or(&self.properties.base_name);
        let item_class = patch
            .base_name
            .is_none()
            .then(|| self.item_class())
            .flatten();
        let jewellery = is_jewellery_base(base_name, item_class, data);
        if (catalyst.is_some() || patch.catalyst_quality.is_some()) && !jewellery {
            return Err(invalid("catalysts require a jewellery base"));
        }
        let quality = patch.catalyst_quality.or(self.properties.catalyst_quality);
        let mut lines = Vec::new();
        if let Some(name) = catalyst {
            let name = ParsedItem::CATALYST_NAMES
                .iter()
                .find(|known| known.eq_ignore_ascii_case(name.trim()))
                .ok_or_else(|| invalid(format!("unknown catalyst '{name}'")))?;
            lines.push(format!("Catalyst: {name}"));
            if let Some(quality) = quality {
                if quality > 20 {
                    return Err(invalid("catalyst quality must be in 0..=20"));
                }
                lines.push(format!("CatalystQuality: {quality}"));
            }
        } else if patch.catalyst_quality.is_some() {
            return Err(invalid("catalyst quality requires a catalyst"));
        }
        self.set_properties(
            |line| {
                same_line_field(line, "Catalyst")
                    || same_line_field(line, "CatalystQuality")
                    || line.starts_with("Quality (") && line.contains(" Modifiers):")
            },
            lines,
        );
        Ok(())
    }
}

fn is_jewellery_base(
    base_name: &str,
    item_class: Option<&str>,
    data: Option<&GameDataBundle>,
) -> bool {
    if let Some(base) = data.and_then(|data| resolve_base(base_name, data)) {
        return matches!(base.item_type.as_str(), "Ring" | "Amulet" | "Belt");
    }
    if item_class.is_some_and(|class| {
        matches!(
            class.to_ascii_lowercase().as_str(),
            "rings" | "amulets" | "belts" | "ring" | "amulet" | "belt"
        )
    }) {
        return true;
    }
    let lower = base_name.to_ascii_lowercase();
    [
        "ring", "amulet", "belt", "talisman", "vise", "sash", "obi", "hoop",
    ]
    .into_iter()
    .any(|kind| {
        lower
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|word| word == kind)
    })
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

fn checked_sockets(game: Game, sockets: &str, jewels: u32) -> Result<String, AppError> {
    let groups = sockets.to_ascii_uppercase();
    if groups.trim().contains(['\r', '\n']) {
        return Err(invalid("sockets must be on one line"));
    }
    if game == Game::Poe2 {
        let runes = groups.matches('S').count();
        if runes > 3 || groups.chars().any(|c| c != 'S' && !c.is_ascii_whitespace()) {
            return Err(invalid("PoE 2 accepts up to three S sockets"));
        }
        return Ok(format_socket_counts(
            u32::try_from(runes).unwrap_or(0),
            jewels,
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
