//! The item sockets of the slot of each skill group and whether each gem is in a socket of its
//! color (`PoE` 1, `SkillsTab.lua` `socketsLabel` and `UpdateSocketGroups`).

use std::collections::HashMap;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::{ItemBases, ParsedItem, SocketColor};
use serde::{Deserialize, Serialize};

use super::super::gem_skill;
use super::sockets::{colour_always_matches, slot_item, socket_color};
use crate::state::edit::active_skill_set_ref;

/// The sockets of the item in the slot of a skill group (`Item sockets:`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemSockets {
    /// The base of the item cannot have sockets.
    CannotHaveSockets,
    /// The sockets as upstream `GetSocketDescriptionLine` writes them: `=` joins linked sockets
    /// and two spaces separate the links, for example `R=G=B  B`.
    Sockets {
        /// The socket letters.
        line: String,
    },
}

/// The item sockets of the slot of a skill group and the gems that are in a socket of their color.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupSockets {
    /// `None` when the group has no slot or no item is in the slot.
    pub item_sockets: Option<ItemSockets>,
    /// Whether each gem is in a socket of its color (`matchesSocket`), in gem order.
    pub matches: Vec<bool>,
}

const fn socket_letter(color: SocketColor) -> char {
    match color {
        SocketColor::R => 'R',
        SocketColor::G => 'G',
        SocketColor::B => 'B',
        SocketColor::W => 'W',
        SocketColor::A => 'A',
        SocketColor::D => 'D',
    }
}

fn item_sockets(data: &GameDataBundle, item: &ParsedItem) -> ItemSockets {
    let base = item
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    if base.is_some_and(|base| base.socket_limit.is_none()) {
        return ItemSockets::CannotHaveSockets;
    }
    let links: Vec<String> = item
        .sockets
        .iter()
        .map(|link| {
            let letters: Vec<String> = link
                .sockets
                .iter()
                .map(|color| socket_letter(*color).to_string())
                .collect();
            letters.join("=")
        })
        .collect();
    ItemSockets::Sockets {
        line: links.join("  "),
    }
}

/// The item sockets and the socket matches of each group of the active skill set, in group order.
/// Each group has no item sockets and no matches in `PoE` 2 or without game data.
#[must_use]
pub fn group_sockets(doc: &BuildDocument, data: Option<&GameDataBundle>) -> Vec<GroupSockets> {
    let groups = active_skill_set_ref(doc).map_or(&[][..], |set| &set.groups);
    let Some(data) = data.filter(|_| doc.game == Game::Poe1) else {
        return groups
            .iter()
            .map(|group| GroupSockets {
                item_sockets: None,
                matches: vec![false; group.gems.len()],
            })
            .collect();
    };
    let bases = ItemBases::from_bundle(data);
    let mut items: HashMap<&str, Option<ParsedItem>> = HashMap::new();
    // Groups in one slot continue from the socket where the last group ended.
    let mut offsets: HashMap<&str, usize> = HashMap::new();
    groups
        .iter()
        .map(|group| {
            let Some(slot) = group.slot.as_deref() else {
                return GroupSockets {
                    item_sockets: None,
                    matches: vec![false; group.gems.len()],
                };
            };
            let item = items.entry(slot).or_insert_with(|| {
                slot_item(doc, slot).map(|raw| ParsedItem::from_raw_item(raw, &bases))
            });
            let offset = offsets.entry(slot).or_insert(0);
            let item = item.as_ref();
            let sockets: Vec<SocketColor> = item.map_or_default(|item| {
                item.sockets
                    .iter()
                    .flat_map(|link| link.sockets.clone())
                    .collect()
            });
            let always = item.is_some_and(colour_always_matches);
            let matches = group
                .gems
                .iter()
                .enumerate()
                .map(|(index, gem)| {
                    let Some(skill) = gem_skill(data, gem) else {
                        return false;
                    };
                    item.is_some()
                        && (always
                            || socket_color(skill.color)
                                .is_some_and(|color| sockets.get(*offset + index) == Some(&color)))
                })
                .collect();
            *offset += group.gems.len();
            GroupSockets {
                item_sockets: item.map(|item| item_sockets(data, item)),
                matches,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::sockets::tests::state;
    use super::{GroupSockets, ItemSockets, group_sockets};

    type Failure = Box<dyn std::error::Error>;

    #[test]
    fn describes_the_item_sockets_and_the_gems_in_sockets_of_their_color() -> Result<(), Failure> {
        let mut state = state()?;
        let sockets = |state: &crate::AppState| -> Result<Vec<GroupSockets>, Failure> {
            let doc = state.active_build_ref()?;
            Ok(group_sockets(doc, state.bundle(doc.game).map(|b| &b.data)))
        };
        let line = |line: &str| {
            Some(ItemSockets::Sockets {
                line: line.to_owned(),
            })
        };
        let before = sockets(&state)?;
        assert_eq!(before[0].item_sockets, line("R  R  A  R"));
        // Blue is in a red socket, Red in a red socket.
        assert_eq!(before[0].matches, [false, true]);
        // The Gloves slot has no item.
        assert_eq!(before[1].item_sockets, None);
        assert_eq!(before[1].matches, [false]);
        // The second Helmet group starts at the third socket. `Gone` is not a gem of the data.
        assert_eq!(before[2].matches, [false, false, false]);
        state.optimise_sockets(0)?;
        let after = sockets(&state)?;
        assert_eq!(after[0].item_sockets, line("B=R  G  A"));
        assert_eq!(after[0].matches, [true, true]);
        assert_eq!(after[2].matches, [true, false, false]);
        Ok(())
    }
}
