//! Static `PoE` 1 cluster jewel expansion socket table.

/// Tree expansion jewel socket descriptor (`nodes[id].expansionJewel`).
#[derive(Debug, Clone, Copy)]
pub(super) struct ExpansionSocket {
    pub(super) id: u32,
    pub(super) size: u32,
    pub(super) index: u32,
    pub(super) parent: u32,
}

/// All 42 cluster jewel expansion sockets sorted by `id`.
pub(super) const EXPANSION_SOCKETS: &[ExpansionSocket] = &[
    ExpansionSocket {
        id: 2311,
        size: 0,
        index: 0,
        parent: 9408,
    },
    ExpansionSocket {
        id: 2491,
        size: 2,
        index: 3,
        parent: 0,
    },
    ExpansionSocket {
        id: 3109,
        size: 0,
        index: 0,
        parent: 46393,
    },
    ExpansionSocket {
        id: 6910,
        size: 1,
        index: 0,
        parent: 32763,
    },
    ExpansionSocket {
        id: 7960,
        size: 2,
        index: 0,
        parent: 0,
    },
    ExpansionSocket {
        id: 9408,
        size: 1,
        index: 2,
        parent: 7960,
    },
    ExpansionSocket {
        id: 9797,
        size: 0,
        index: 0,
        parent: 64583,
    },
    ExpansionSocket {
        id: 10532,
        size: 1,
        index: 0,
        parent: 2491,
    },
    ExpansionSocket {
        id: 11150,
        size: 0,
        index: 0,
        parent: 49684,
    },
    ExpansionSocket {
        id: 12161,
        size: 0,
        index: 0,
        parent: 40400,
    },
    ExpansionSocket {
        id: 12613,
        size: 0,
        index: 0,
        parent: 29712,
    },
    ExpansionSocket {
        id: 13170,
        size: 1,
        index: 2,
        parent: 21984,
    },
    ExpansionSocket {
        id: 14993,
        size: 0,
        index: 0,
        parent: 44169,
    },
    ExpansionSocket {
        id: 16218,
        size: 0,
        index: 0,
        parent: 48679,
    },
    ExpansionSocket {
        id: 17219,
        size: 1,
        index: 1,
        parent: 55190,
    },
    ExpansionSocket {
        id: 18436,
        size: 0,
        index: 0,
        parent: 6910,
    },
    ExpansionSocket {
        id: 21984,
        size: 2,
        index: 5,
        parent: 0,
    },
    ExpansionSocket {
        id: 22748,
        size: 0,
        index: 0,
        parent: 33753,
    },
    ExpansionSocket {
        id: 22994,
        size: 1,
        index: 0,
        parent: 46882,
    },
    ExpansionSocket {
        id: 23756,
        size: 1,
        index: 1,
        parent: 2491,
    },
    ExpansionSocket {
        id: 23984,
        size: 0,
        index: 0,
        parent: 10532,
    },
    ExpansionSocket {
        id: 24970,
        size: 0,
        index: 0,
        parent: 49080,
    },
    ExpansionSocket {
        id: 29712,
        size: 1,
        index: 0,
        parent: 7960,
    },
    ExpansionSocket {
        id: 32763,
        size: 2,
        index: 4,
        parent: 0,
    },
    ExpansionSocket {
        id: 33753,
        size: 1,
        index: 2,
        parent: 32763,
    },
    ExpansionSocket {
        id: 36931,
        size: 0,
        index: 0,
        parent: 17219,
    },
    ExpansionSocket {
        id: 40400,
        size: 1,
        index: 1,
        parent: 46882,
    },
    ExpansionSocket {
        id: 41876,
        size: 0,
        index: 0,
        parent: 61288,
    },
    ExpansionSocket {
        id: 44169,
        size: 1,
        index: 2,
        parent: 55190,
    },
    ExpansionSocket {
        id: 46393,
        size: 1,
        index: 2,
        parent: 46882,
    },
    ExpansionSocket {
        id: 46519,
        size: 1,
        index: 2,
        parent: 2491,
    },
    ExpansionSocket {
        id: 46882,
        size: 2,
        index: 1,
        parent: 0,
    },
    ExpansionSocket {
        id: 48679,
        size: 1,
        index: 1,
        parent: 7960,
    },
    ExpansionSocket {
        id: 49080,
        size: 1,
        index: 0,
        parent: 55190,
    },
    ExpansionSocket {
        id: 49684,
        size: 1,
        index: 1,
        parent: 32763,
    },
    ExpansionSocket {
        id: 51198,
        size: 0,
        index: 0,
        parent: 23756,
    },
    ExpansionSocket {
        id: 55190,
        size: 2,
        index: 2,
        parent: 0,
    },
    ExpansionSocket {
        id: 59585,
        size: 0,
        index: 0,
        parent: 13170,
    },
    ExpansionSocket {
        id: 61288,
        size: 1,
        index: 1,
        parent: 21984,
    },
    ExpansionSocket {
        id: 61305,
        size: 0,
        index: 0,
        parent: 22994,
    },
    ExpansionSocket {
        id: 61666,
        size: 0,
        index: 0,
        parent: 46519,
    },
    ExpansionSocket {
        id: 64583,
        size: 1,
        index: 0,
        parent: 21984,
    },
];

/// Returns the `EXPANSION_SOCKETS` entry for `socket_id`, if any.
pub(super) fn expansion_socket(socket_id: u32) -> Option<ExpansionSocket> {
    EXPANSION_SOCKETS
        .binary_search_by_key(&socket_id, |s| s.id)
        .ok()
        .map(|i| EXPANSION_SOCKETS[i])
}

/// Returns child expansion sockets under `parent_id` with matching `index`.
pub(super) fn child_socket(parent_id: u32, index: u32) -> Option<ExpansionSocket> {
    EXPANSION_SOCKETS
        .iter()
        .find(|s| s.parent == parent_id && s.index == index)
        .copied()
}
