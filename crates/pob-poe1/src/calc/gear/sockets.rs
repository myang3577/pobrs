//! Sockets of items (`Item.lua:2682-2732`).

use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::game_data::BaseItemDef;

use super::sum;
use crate::item::{ParsedItem, SocketColor, default_socket_color};

/// Colors of the sockets of an item, after the modifiers that change its sockets.
pub(super) fn item_sockets(
    item: &ParsedItem,
    mods: &[Mod],
    base: Option<&BaseItemDef>,
) -> Vec<SocketColor> {
    if mods.iter().any(|m| m.name == "NoSockets") {
        return Vec::new();
    }
    let groups = item.sockets.iter();
    let mut sockets: Vec<SocketColor> = groups.flat_map(|group| &group.sockets).copied().collect();
    let count = |name: &str| to_count(sum(mods, &[name], ModType::Base));
    let (total, abyssal) = (count("SocketCount"), count("AbyssalSocketCount"));
    if total > 0 {
        let color = base.map_or(SocketColor::R, |base| {
            default_socket_color(base.req_str, base.req_dex, base.req_int)
        });
        sockets.resize(total, color);
    } else if abyssal > 0 {
        let limit = base.and_then(|base| base.socket_limit).unwrap_or(0);
        let limit = to_count(f64::from(limit)).max(sockets.len());
        sockets.retain(|color| *color != SocketColor::A);
        sockets.truncate(limit.saturating_sub(abyssal));
        sockets.extend(std::iter::repeat_n(SocketColor::A, abyssal));
    }
    sockets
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
