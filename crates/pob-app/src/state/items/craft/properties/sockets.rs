//! The `PoE` 1 sockets that the socket colour controls edit (`ItemsTab.lua:497-545`).

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::item_socket_layout;
use pob_poe1::item::{ItemSocketGroup, ParsedItem, SocketColor};
use serde::{Deserialize, Serialize};

/// How many sockets the `PoE` 1 socket controls show and add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocketLimits {
    /// Sockets apart from the abyssal ones that the item can have (`selectableSocketCount`).
    pub selectable: u32,
    /// Abyssal sockets that the modifiers give. They come after the other sockets.
    pub abyssal: u32,
    /// The colour letter of a socket that "+" adds (`defaultSocketColor`).
    pub new_color: String,
}

/// The socket layout of a `PoE` 1 item in item text syntax, and its socket limits. Without game
/// data, the layout is the one of the text and there are no limits.
pub(in crate::state::items::craft) fn poe1_sockets(
    item: &ParsedItem,
    data: Option<&GameDataBundle>,
) -> (String, Option<SocketLimits>) {
    let Some(data) = data else {
        return (format_layout(&item.sockets), None);
    };
    let layout = item_socket_layout(item, data);
    let limits = SocketLimits {
        selectable: u32::try_from(layout.selectable).unwrap_or(u32::MAX),
        abyssal: u32::try_from(layout.abyssal).unwrap_or(u32::MAX),
        new_color: letter(layout.default_color).to_string(),
    };
    (format_layout(&layout.groups), Some(limits))
}

/// The layout of `groups`, such as `R-G-B B`.
fn format_layout(groups: &[ItemSocketGroup]) -> String {
    groups
        .iter()
        .map(|group| {
            group
                .sockets
                .iter()
                .map(|&color| letter(color).to_string())
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

const fn letter(color: SocketColor) -> char {
    match color {
        SocketColor::R => 'R',
        SocketColor::G => 'G',
        SocketColor::B => 'B',
        SocketColor::W => 'W',
        SocketColor::A => 'A',
        SocketColor::D => 'D',
    }
}
