//! Sockets of items (`Item.lua:2682-2732`).

use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use super::{item_mods_for, item_source, sum};
use crate::item::{ItemSocketGroup, ParsedItem, SocketColor, default_socket_color};
use crate::mod_parser::ModParser;

/// The sockets of an item after the modifiers that change them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketLayout {
    /// Linked socket groups in item order. Abyssal sockets come last.
    pub groups: Vec<ItemSocketGroup>,
    /// How many sockets apart from the abyssal ones the item can have (`selectableSocketCount`).
    pub selectable: usize,
    /// Abyssal sockets that the modifiers give (`abyssalSocketCount`).
    pub abyssal: usize,
    /// The color of a new socket: the color of the highest attribute requirement of the base.
    pub default_color: SocketColor,
}

/// The sockets of `item` after its modifiers, which the socket controls of upstream `ItemsTab`
/// edit.
#[must_use]
pub fn item_socket_layout(
    item: &ParsedItem,
    data: &GameDataBundle,
    parser: &ModParser,
) -> SocketLayout {
    let base = item
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    let mods = item_mods_for(item, &item_source(0, item), parser);
    socket_layout(item, &mods, base)
}

/// Colors of the sockets of an item, after the modifiers that change its sockets.
pub(super) fn item_sockets(
    item: &ParsedItem,
    mods: &[Mod],
    base: Option<&BaseItemDef>,
) -> Vec<SocketColor> {
    socket_layout(item, mods, base)
        .groups
        .into_iter()
        .flat_map(|group| group.sockets)
        .collect()
}

/// Applies `NoSockets`, `SocketCount`, and `AbyssalSocketCount` (`Item.lua:2681-2727`).
fn socket_layout(item: &ParsedItem, mods: &[Mod], base: Option<&BaseItemDef>) -> SocketLayout {
    let default_color = base.map_or(SocketColor::R, |base| {
        default_socket_color(base.req_str, base.req_dex, base.req_int)
    });
    let mut sockets: Vec<(SocketColor, usize)> = item
        .sockets
        .iter()
        .enumerate()
        .flat_map(|(group, linked)| linked.sockets.iter().map(move |&color| (color, group)))
        .collect();
    if mods.iter().any(|m| m.name == "NoSockets") {
        return SocketLayout {
            groups: Vec::new(),
            selectable: 0,
            abyssal: 0,
            default_color,
        };
    }
    let count = |name: &str| to_count(sum(mods, &[name], ModType::Base));
    let (total, abyssal) = (count("SocketCount"), count("AbyssalSocketCount"));
    let limit = base.and_then(|base| base.socket_limit).unwrap_or(0);
    let mut selectable = to_count(f64::from(limit))
        .max(sockets.len())
        .saturating_sub(abyssal);
    if total > 0 {
        selectable = total;
        sockets.truncate(total);
        while sockets.len() < total {
            let group = sockets.last().map_or(0, |&(_, group)| group);
            sockets.push((default_color, group));
        }
    } else if abyssal > 0 {
        sockets.retain(|&(color, _)| color != SocketColor::A);
        sockets.truncate(selectable);
        let mut group = sockets.last().map_or(0, |&(_, group)| group);
        for _ in 0..abyssal {
            group += 1;
            sockets.push((SocketColor::A, group));
        }
    }
    SocketLayout {
        groups: linked_groups(&sockets),
        selectable,
        abyssal,
        default_color,
    }
}

/// The groups of sockets that link each socket to the next socket of its group.
fn linked_groups(sockets: &[(SocketColor, usize)]) -> Vec<ItemSocketGroup> {
    sockets
        .chunk_by(|(_, left), (_, right)| left == right)
        .map(|chunk| ItemSocketGroup {
            sockets: chunk.iter().map(|&(color, _)| color).collect(),
        })
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Socket counts are small and not negative."
)]
fn to_count(value: f64) -> usize {
    value.clamp(0.0, 100.0) as usize
}

/// Whether a gem can be in the socket.
pub(in crate::calc) const fn holds_gem(color: SocketColor) -> bool {
    !matches!(color, SocketColor::A | SocketColor::D)
}

/// The letter of a socket that gems can be in.
pub(in crate::calc) const fn letter(color: SocketColor) -> Option<&'static str> {
    match color {
        SocketColor::R => Some("R"),
        SocketColor::G => Some("G"),
        SocketColor::B => Some("B"),
        SocketColor::W => Some("W"),
        SocketColor::A | SocketColor::D => None,
    }
}
