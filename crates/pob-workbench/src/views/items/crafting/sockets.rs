//! The socket layouts that the socket controls of the display item edit: `R-G-B B` in `PoE` 1,
//! `S S J` in `PoE` 2.

use pob_app::SocketLimits;

/// A socket of a `PoE` 1 item: its colour and the linked group that it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Socket {
    /// The colour letter.
    pub color: String,
    /// The linked group, from 0.
    pub group: usize,
}

/// The colours of the socket drop-downs of upstream `ItemsTab` (`socketDropList`).
pub const SOCKET_COLORS: [&str; 4] = ["R", "G", "B", "W"];

/// Most sockets of a `PoE` 2 item of each kind.
pub const MAX_SOCKETS: u32 = 6;

const ABYSSAL: &str = "A";

/// The sockets of a `PoE` 1 layout such as `R-G-B B`.
#[must_use]
pub fn parse_sockets(layout: &str) -> Vec<Socket> {
    layout
        .split_whitespace()
        .enumerate()
        .flat_map(|(group, colors)| {
            colors
                .split('-')
                .filter(|color| !color.is_empty())
                .map(move |color| Socket {
                    color: color.to_uppercase(),
                    group,
                })
        })
        .collect()
}

/// The `PoE` 1 layout of `sockets`.
#[must_use]
pub fn format_sockets(sockets: &[Socket]) -> String {
    let mut groups: Vec<(usize, Vec<&str>)> = Vec::new();
    for socket in sockets {
        match groups.iter_mut().find(|(group, _)| *group == socket.group) {
            Some((_, colors)) => colors.push(&socket.color),
            None => groups.push((socket.group, vec![&socket.color])),
        }
    }
    groups
        .iter()
        .map(|(_, colors)| colors.join("-"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether the socket has a colour drop-down: abyssal sockets have none.
#[must_use]
pub fn is_colored(socket: &Socket) -> bool {
    socket.color != ABYSSAL
}

/// The positions of the sockets that have a colour drop-down, up to the selectable sockets.
#[must_use]
pub fn colored_indexes(sockets: &[Socket], selectable: u32) -> Vec<usize> {
    sockets
        .iter()
        .enumerate()
        .filter(|(index, socket)| {
            u32::try_from(*index).is_ok_and(|index| index < selectable) && is_colored(socket)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Whether the socket at `index` has a link check box to the next socket: the next socket has a
/// colour and is selectable.
#[must_use]
pub fn has_link_box(sockets: &[Socket], index: usize, selectable: u32) -> bool {
    sockets.get(index + 1).is_some_and(is_colored)
        && u32::try_from(index + 1).is_ok_and(|next| next < selectable)
}

/// Whether the socket after `index` is linked to it.
#[must_use]
pub fn linked_to_next(sockets: &[Socket], index: usize) -> bool {
    match (sockets.get(index), sockets.get(index + 1)) {
        (Some(current), Some(next)) => current.group == next.group,
        _ => false,
    }
}

/// `sockets` with the socket at `index` in `color`.
#[must_use]
pub fn with_color(sockets: &[Socket], index: usize, color: &str) -> Vec<Socket> {
    let mut next = sockets.to_vec();
    if let Some(socket) = next.get_mut(index) {
        color.clone_into(&mut socket.color);
    }
    next
}

/// `sockets` with the socket at `index` linked to the next socket, or unlinked from it.
#[must_use]
pub fn with_link(sockets: &[Socket], index: usize, linked: bool) -> Vec<Socket> {
    let mut next = sockets.to_vec();
    if index + 1 >= sockets.len() || linked_to_next(sockets, index) == linked {
        return next;
    }
    for socket in next.iter_mut().skip(index + 1) {
        if linked {
            socket.group = socket.group.saturating_sub(1);
        } else {
            socket.group += 1;
        }
    }
    next
}

/// `sockets` with a new unlinked socket of the base colour before the abyssal sockets, as the "+"
/// button adds it.
#[must_use]
pub fn with_new_socket(sockets: &[Socket], limits: &SocketLimits) -> Vec<Socket> {
    let abyssal = usize::try_from(limits.abyssal).unwrap_or(usize::MAX);
    let insert_at = sockets.len().saturating_sub(abyssal);
    let group = insert_at
        .checked_sub(1)
        .and_then(|previous| sockets.get(previous))
        .map_or(0, |previous| previous.group + 1);
    let mut next: Vec<Socket> = sockets[..insert_at].to_vec();
    next.push(Socket {
        color: limits.new_color.clone(),
        group,
    });
    next.extend(sockets[insert_at..].iter().map(|socket| Socket {
        color: socket.color.clone(),
        group: socket.group + 1,
    }));
    next
}

/// Whether the "+" button can add a socket: the item has fewer sockets than its limit.
#[must_use]
pub fn can_add_socket(sockets: &[Socket], limits: &SocketLimits) -> bool {
    u32::try_from(sockets.len()).is_ok_and(|count| count < limits.selectable + limits.abyssal)
}

/// The rune (`S`) and jewel (`J`) socket counts of a `PoE` 2 layout.
#[must_use]
pub fn socket_counts(layout: &str) -> (u32, u32) {
    let count = |letter: char| {
        let found = layout
            .chars()
            .filter(|c| c.eq_ignore_ascii_case(&letter))
            .count();
        u32::try_from(found).unwrap_or(u32::MAX)
    };
    (count('S'), count('J'))
}

/// The `PoE` 2 layout of `runes` rune sockets and `jewels` jewel sockets.
#[must_use]
pub fn format_socket_counts(runes: u32, jewels: u32) -> String {
    let runes = (0..runes).map(|_| "S");
    let jewels = (0..jewels).map(|_| "J");
    runes.chain(jewels).collect::<Vec<_>>().join(" ")
}
