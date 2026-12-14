//! Optimise Sockets of the Skills tab (`PoE` 1): rebuilds the sockets of the item that a skill
//! group is socketed in from the gems of the groups in its slot (`SkillsTab.lua`,
//! `optimiseSockets`).

use std::collections::HashMap;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, GemColor};
use pob_poe1::item::{ItemBases, ParsedItem, SocketColor};
use pob_poe1::mod_parser::parse_mod;
use serde::{Deserialize, Serialize};

use super::super::gem_skill;
use crate::state::edit::{active_skill_set_ref, not_found};
use crate::state::items::{active_item_set_ref, update_equipped_item_in_doc};
use crate::{AppError, AppState};

/// The Optimise Sockets button of a skill group (`optimiseSockets.shown` and `.enabled`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimiseSockets {
    /// The group has no slot, no item that can have sockets is in its slot, or the game has no
    /// linked sockets.
    Hidden,
    /// Each gem of the groups in the slot is in a socket of its color.
    Disabled,
    /// A gem of the groups in the slot is not in a socket of its color.
    Enabled,
}

/// The Optimise Sockets button of each group of the active skill set, in group order.
#[must_use]
pub fn optimise_sockets_states(
    doc: &BuildDocument,
    data: Option<&GameDataBundle>,
) -> Vec<OptimiseSockets> {
    let groups = active_skill_set_ref(doc).map_or(&[][..], |set| &set.groups);
    let Some(data) = data.filter(|_| doc.game == Game::Poe1) else {
        return vec![OptimiseSockets::Hidden; groups.len()];
    };
    let bases = ItemBases::from_bundle(data);
    let mut slots = HashMap::new();
    let mut state = |slot: &str| {
        *slots
            .entry(slot.to_owned())
            .or_insert_with(|| slot_state(doc, (data, &bases), groups, slot))
    };
    groups
        .iter()
        .map(|group| {
            group
                .slot
                .as_deref()
                .map_or(OptimiseSockets::Hidden, &mut state)
        })
        .collect()
}

/// Whether a gem of the groups in `slot` is not in a socket of its color, as upstream sets
/// `matchesSocket` (`SkillsTab:UpdateSocketGroups`).
fn slot_state(
    doc: &BuildDocument,
    (data, bases): (&GameDataBundle, &ItemBases),
    groups: &[SkillGroup],
    slot: &str,
) -> OptimiseSockets {
    let Some(item) = slot_item(doc, slot) else {
        return OptimiseSockets::Hidden;
    };
    let parsed = ParsedItem::from_raw_item(item, bases);
    let Some(limit) = socket_limit(data, &parsed) else {
        return OptimiseSockets::Hidden;
    };
    if colour_always_matches(&parsed) {
        return OptimiseSockets::Disabled;
    }
    let sockets: Vec<_> = parsed
        .sockets
        .iter()
        .flat_map(|link| &link.sockets)
        .collect();
    let abyssal = sockets.iter().filter(|color| ***color == SocketColor::A);
    let mut free = usize::try_from(limit)
        .unwrap_or(0)
        .saturating_sub(abyssal.count());
    let mut offset = 0;
    for group in groups.iter().filter(|g| g.slot.as_deref() == Some(slot)) {
        for (index, gem) in group.gems.iter().enumerate() {
            let Some(skill) = gem_skill(data, gem).filter(|_| free > 0) else {
                continue;
            };
            // A white gem matches no socket.
            let color = socket_color(skill.color);
            let socket = sockets.get(offset + index);
            if color.is_none() || socket.copied() != color.as_ref() {
                return OptimiseSockets::Enabled;
            }
            free -= 1;
        }
        offset += group.gems.len();
    }
    OptimiseSockets::Disabled
}

/// Whether a modifier of the item makes each socket match each gem (`colourAlwaysMatches`).
pub(super) fn colour_always_matches(item: &ParsedItem) -> bool {
    let lines = [
        &item.enchants,
        &item.implicit_mods,
        &item.explicit_mods,
        &item.scourge_mods,
        &item.crucible_mods,
    ];
    lines
        .into_iter()
        .flatten()
        .filter(|line| item.mod_line_active(&line.tags))
        .any(|line| {
            let mods = parse_mod(&item.mod_line_value(line)).mods;
            mods.iter().any(|m| m.name == "SocketAlwaysMatches")
        })
}

/// The socket of a gem color. A white gem has none.
pub(super) const fn socket_color(color: Option<GemColor>) -> Option<SocketColor> {
    match color {
        Some(GemColor::Red) => Some(SocketColor::R),
        Some(GemColor::Green) => Some(SocketColor::G),
        Some(GemColor::Blue) => Some(SocketColor::B),
        Some(GemColor::White) | None => None,
    }
}

/// The item that the active item set equips in `slot`.
pub(super) fn slot_item<'d>(doc: &'d BuildDocument, slot: &str) -> Option<&'d RawItem> {
    active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|each| each.name == slot))
        .and_then(|assigned| doc.items.iter().find(|item| item.id == assigned.item_id))
}

/// The socket limit of the base of `item`. `None` for a base that cannot have sockets.
fn socket_limit(data: &GameDataBundle, item: &ParsedItem) -> Option<u32> {
    let base = item.base_name.as_deref()?;
    data.base_by_name(base)?.socket_limit
}

/// The socket letter of a gem color: `R`, `G`, `B`, or `W` for a gem without one color.
fn socket_letter(color: Option<GemColor>) -> char {
    match color {
        Some(GemColor::Red) => 'R',
        Some(GemColor::Green) => 'G',
        Some(GemColor::Blue) => 'B',
        Some(GemColor::White) | None => 'W',
    }
}

/// The `Sockets:` value: one linked group for each skill group in `slot`, a socket for each gem
/// of the game data up to `max_sockets`, then each abyssal socket alone.
fn sockets_value(
    data: &GameDataBundle,
    groups: &[SkillGroup],
    slot: &str,
    (mut max_sockets, abyssal): (usize, usize),
) -> String {
    let mut links: Vec<String> = Vec::new();
    for group in groups
        .iter()
        .filter(|group| group.slot.as_deref() == Some(slot))
    {
        let mut sockets = Vec::new();
        for gem in &group.gems {
            if max_sockets == 0 {
                break;
            }
            if let Some(skill) = gem_skill(data, gem) {
                sockets.push(socket_letter(skill.color).to_string());
                max_sockets -= 1;
            }
        }
        if !sockets.is_empty() {
            links.push(sockets.join("-"));
        }
    }
    links.extend(std::iter::repeat_n("A".to_owned(), abyssal));
    links.join(" ")
}

/// `text` with the `Sockets:` line set to `value`. An item without the line gets it before its
/// level requirement or implicit count, as upstream writes it.
fn with_sockets_line(text: &str, value: &str) -> String {
    let line = format!("Sockets: {value}");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if let Some(existing) = lines
        .iter_mut()
        .find(|l| l.trim_start().starts_with("Sockets:"))
    {
        *existing = line;
    } else {
        let at = lines
            .iter()
            .position(|l| l.starts_with("LevelReq:") || l.starts_with("Implicits:"))
            .unwrap_or(lines.len());
        lines.insert(at, line);
    }
    lines.join("\n")
}

/// The slot of the group and the new text of the item in it.
fn optimised_item(
    doc: &BuildDocument,
    data: &GameDataBundle,
    group_index: usize,
) -> Result<(String, String), AppError> {
    let groups = active_skill_set_ref(doc).map_or(&[][..], |set| &set.groups);
    let group = groups
        .get(group_index)
        .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
    let slot = group
        .slot
        .clone()
        .ok_or_else(|| AppError::InvalidInput("the skill group has no slot".to_owned()))?;
    let item = slot_item(doc, &slot)
        .ok_or_else(|| not_found(format_args!("equipped item in slot {slot}")))?;
    let parsed = ParsedItem::from_raw_item(item, &ItemBases::from_bundle(data));
    let limit = socket_limit(data, &parsed)
        .ok_or_else(|| AppError::InvalidInput("the item cannot have sockets".to_owned()))?;
    let sockets = parsed.sockets.iter().flat_map(|link| &link.sockets);
    let abyssal = sockets.filter(|color| **color == SocketColor::A).count();
    let max_sockets = usize::try_from(limit).unwrap_or(0).saturating_sub(abyssal);
    let value = sockets_value(data, groups, &slot, (max_sockets, abyssal));
    Ok((slot, with_sockets_line(&item.text, &value)))
}

impl AppState {
    /// Rebuilds the sockets of the item that the group at `group_index` of the active skill set
    /// is socketed in, to match the groups in its slot (Optimise Sockets, `PoE` 1).
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build with loaded game data is imported, the group does not
    /// exist or has no slot, no item is equipped in the slot, or its base cannot have sockets.
    pub fn optimise_sockets(&mut self, group_index: usize) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            if doc.game != Game::Poe1 {
                return Err(AppError::InvalidInput(
                    "only PoE 1 items have linked sockets".to_owned(),
                ));
            }
            let bundle = state
                .bundle(doc.game)
                .ok_or(AppError::BundleNotLoaded(doc.game))?;
            let (slot, text) = optimised_item(doc, &bundle.data, group_index)?;
            update_equipped_item_in_doc(state.active_build_mut()?, &slot, &text)
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use pob_core::Game;
    use serde_json::json;

    use super::{OptimiseSockets, optimise_sockets_states, with_sockets_line};
    use crate::AppState;
    use crate::state::gems::edits_tests::{active_gem, spell_skill};
    use crate::state::items::active_item_set_ref;
    use crate::tests::bundle;

    type Failure = Box<dyn std::error::Error>;

    /// A build whose helmet has 4 sockets, one abyssal, and two groups socketed in it.
    pub(in crate::state::gems) fn state() -> Result<AppState, Failure> {
        let mut gems = Vec::new();
        let mut skills = Vec::new();
        for (name, color) in [("Red", "red"), ("Green", "green"), ("Blue", "blue")] {
            let mut gem = active_gem(name, name);
            // Socket colours come from the granted effects, even when gem requirements differ.
            gem["req_str"] = json!(100);
            gems.push(gem);
            let mut skill = spell_skill(name, 1.0, &[], &json!([]));
            skill["color"] = json!(color);
            skills.push(skill);
        }
        let helmet = json!({"implicit_mod_types": [], "name": "Iron Hat", "base_id": null,
            "item_type": "Helmet", "sub_type": null, "socket_limit": 4, "tags": ["helmet"],
            "influence_tags": {}, "implicit": null, "req_level": 1, "req_str": 0, "req_dex": 0,
            "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null, "flask": null,
            "charm": null, "tincture": null});
        let mut game_bundle = bundle(Game::Poe1)?;
        game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe1", "upstream_commit": "test", "gems": gems, "skills": skills,
            "bases": [helmet],
        })))?;
        let mut state = AppState::new();
        state.load_bundle(game_bundle);
        state.import_build(
            "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
             <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nIron Hat\n\
             Sockets: R R A R</Item><ItemSet id=\"1\"><Slot name=\"Helmet\" itemId=\"1\"/>\
             </ItemSet></Items><Skills activeSkillSet=\"1\"><SkillSet id=\"1\">\
             <Skill slot=\"Helmet\" enabled=\"true\"><Gem nameSpec=\"Blue\"/><Gem nameSpec=\"Red\"/></Skill>\
             <Skill slot=\"Gloves\" enabled=\"true\"><Gem nameSpec=\"Red\"/></Skill>\
             <Skill slot=\"Helmet\" enabled=\"true\"><Gem nameSpec=\"Green\"/><Gem nameSpec=\"Gone\"/>\
             <Gem nameSpec=\"Blue\"/></Skill></SkillSet></Skills></PathOfBuilding>",
        )?;
        Ok(state)
    }

    #[test]
    fn links_the_gems_of_each_group_in_the_slot_up_to_the_socket_limit() -> Result<(), Failure> {
        let mut state = state()?;
        state.optimise_sockets(0)?;
        let doc = state.active_build_ref()?;
        let item_id = active_item_set_ref(doc).ok_or("no set")?.slots[0].item_id;
        let item = doc
            .items
            .iter()
            .find(|item| item.id == item_id)
            .ok_or("no item")?;
        // 4 sockets less the abyssal one: B-R, then G. `Gone` is not a gem of the game data.
        assert!(item.text.contains("Sockets: B-R G A"), "{}", item.text);
        state.undo()?;
        let doc = state.active_build_ref()?;
        assert!(doc.items[0].text.contains("Sockets: R R A R"));
        Ok(())
    }

    /// `optimiseSockets.enabled` is false when each gem of the slot is in a socket of its color.
    #[test]
    fn the_button_is_off_when_the_socket_colors_match() -> Result<(), Failure> {
        use OptimiseSockets::{Disabled, Enabled, Hidden};
        let states = |state: &AppState| -> Result<Vec<OptimiseSockets>, Failure> {
            let doc = state.active_build_ref()?;
            let data = state.bundle(doc.game).map(|bundle| &bundle.data);
            Ok(optimise_sockets_states(doc, data))
        };
        let mut state = state()?;
        // The Blue gem is in a red socket. The Gloves slot has no item.
        assert_eq!(states(&state)?, [Enabled, Hidden, Enabled]);
        state.optimise_sockets(0)?;
        assert_eq!(states(&state)?, [Disabled, Hidden, Disabled]);
        Ok(())
    }

    #[test]
    fn rejects_a_group_without_a_slot_item() -> Result<(), Failure> {
        let mut state = state()?;
        assert!(state.optimise_sockets(1).is_err());
        assert!(!state.can_undo());
        Ok(())
    }

    #[test]
    fn replaces_or_adds_the_sockets_line() {
        let text = "Rarity: RARE\nDoom Shell\nAstral Plate\nSockets: R R\nImplicits: 0";
        assert_eq!(
            with_sockets_line(text, "R-G-B A"),
            "Rarity: RARE\nDoom Shell\nAstral Plate\nSockets: R-G-B A\nImplicits: 0"
        );
        let bare = "Rarity: NORMAL\nIron Hat\nImplicits: 0";
        assert_eq!(
            with_sockets_line(bare, "B"),
            "Rarity: NORMAL\nIron Hat\nSockets: B\nImplicits: 0"
        );
    }
}
