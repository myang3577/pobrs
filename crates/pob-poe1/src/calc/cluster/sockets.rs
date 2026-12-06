//! Static `PoE` 1 cluster jewel expansion socket table.

/// Tree expansion jewel socket descriptor (`nodes[id].expansionJewel`).
#[derive(Debug, Clone, Copy)]
pub(super) struct ExpansionSocket {
    pub(super) id: u32,
    pub(super) size: u32,
    pub(super) index: u32,
    pub(super) parent: u32,
    /// Position proxy node id from the passive tree.
    pub(super) proxy: u32,
}

/// All 42 cluster jewel expansion sockets sorted by `id`.
pub(super) const EXPANSION_SOCKETS: &[ExpansionSocket] = &[
    ExpansionSocket {
        id: 2311,
        size: 0,
        index: 0,
        parent: 9408,
        proxy: 7956,
    },
    ExpansionSocket {
        id: 2491,
        size: 2,
        index: 3,
        parent: 0,
        proxy: 28650,
    },
    ExpansionSocket {
        id: 3109,
        size: 0,
        index: 0,
        parent: 46393,
        proxy: 37147,
    },
    ExpansionSocket {
        id: 6910,
        size: 1,
        index: 0,
        parent: 32763,
        proxy: 35926,
    },
    ExpansionSocket {
        id: 7960,
        size: 2,
        index: 0,
        parent: 0,
        proxy: 43989,
    },
    ExpansionSocket {
        id: 9408,
        size: 1,
        index: 2,
        parent: 7960,
        proxy: 13201,
    },
    ExpansionSocket {
        id: 9797,
        size: 0,
        index: 0,
        parent: 64583,
        proxy: 63754,
    },
    ExpansionSocket {
        id: 10532,
        size: 1,
        index: 0,
        parent: 2491,
        proxy: 37898,
    },
    ExpansionSocket {
        id: 11150,
        size: 0,
        index: 0,
        parent: 49684,
        proxy: 10643,
    },
    ExpansionSocket {
        id: 12161,
        size: 0,
        index: 0,
        parent: 40400,
        proxy: 44470,
    },
    ExpansionSocket {
        id: 12613,
        size: 0,
        index: 0,
        parent: 29712,
        proxy: 40114,
    },
    ExpansionSocket {
        id: 13170,
        size: 1,
        index: 2,
        parent: 21984,
        proxy: 24452,
    },
    ExpansionSocket {
        id: 14993,
        size: 0,
        index: 0,
        parent: 44169,
        proxy: 22046,
    },
    ExpansionSocket {
        id: 16218,
        size: 0,
        index: 0,
        parent: 48679,
        proxy: 18361,
    },
    ExpansionSocket {
        id: 17219,
        size: 1,
        index: 1,
        parent: 55190,
        proxy: 28018,
    },
    ExpansionSocket {
        id: 18436,
        size: 0,
        index: 0,
        parent: 6910,
        proxy: 36414,
    },
    ExpansionSocket {
        id: 21984,
        size: 2,
        index: 5,
        parent: 0,
        proxy: 18756,
    },
    ExpansionSocket {
        id: 22748,
        size: 0,
        index: 0,
        parent: 33753,
        proxy: 56439,
    },
    ExpansionSocket {
        id: 22994,
        size: 1,
        index: 0,
        parent: 46882,
        proxy: 51233,
    },
    ExpansionSocket {
        id: 23756,
        size: 1,
        index: 1,
        parent: 2491,
        proxy: 64166,
    },
    ExpansionSocket {
        id: 23984,
        size: 0,
        index: 0,
        parent: 10532,
        proxy: 48128,
    },
    ExpansionSocket {
        id: 24970,
        size: 0,
        index: 0,
        parent: 49080,
        proxy: 3854,
    },
    ExpansionSocket {
        id: 29712,
        size: 1,
        index: 0,
        parent: 7960,
        proxy: 55706,
    },
    ExpansionSocket {
        id: 32763,
        size: 2,
        index: 4,
        parent: 0,
        proxy: 48132,
    },
    ExpansionSocket {
        id: 33753,
        size: 1,
        index: 2,
        parent: 32763,
        proxy: 50179,
    },
    ExpansionSocket {
        id: 36931,
        size: 0,
        index: 0,
        parent: 17219,
        proxy: 49951,
    },
    ExpansionSocket {
        id: 40400,
        size: 1,
        index: 1,
        parent: 46882,
        proxy: 57194,
    },
    ExpansionSocket {
        id: 41876,
        size: 0,
        index: 0,
        parent: 61288,
        proxy: 54600,
    },
    ExpansionSocket {
        id: 44169,
        size: 1,
        index: 2,
        parent: 55190,
        proxy: 53203,
    },
    ExpansionSocket {
        id: 46393,
        size: 1,
        index: 2,
        parent: 46882,
        proxy: 35853,
    },
    ExpansionSocket {
        id: 46519,
        size: 1,
        index: 2,
        parent: 2491,
        proxy: 58355,
    },
    ExpansionSocket {
        id: 46882,
        size: 2,
        index: 1,
        parent: 0,
        proxy: 25134,
    },
    ExpansionSocket {
        id: 48679,
        size: 1,
        index: 1,
        parent: 7960,
        proxy: 26661,
    },
    ExpansionSocket {
        id: 49080,
        size: 1,
        index: 0,
        parent: 55190,
        proxy: 25441,
    },
    ExpansionSocket {
        id: 49684,
        size: 1,
        index: 1,
        parent: 32763,
        proxy: 33833,
    },
    ExpansionSocket {
        id: 51198,
        size: 0,
        index: 0,
        parent: 23756,
        proxy: 27475,
    },
    ExpansionSocket {
        id: 55190,
        size: 2,
        index: 2,
        parent: 0,
        proxy: 30275,
    },
    ExpansionSocket {
        id: 59585,
        size: 0,
        index: 0,
        parent: 13170,
        proxy: 27819,
    },
    ExpansionSocket {
        id: 61288,
        size: 1,
        index: 1,
        parent: 21984,
        proxy: 34013,
    },
    ExpansionSocket {
        id: 61305,
        size: 0,
        index: 0,
        parent: 22994,
        proxy: 35313,
    },
    ExpansionSocket {
        id: 61666,
        size: 0,
        index: 0,
        parent: 46519,
        proxy: 35070,
    },
    ExpansionSocket {
        id: 64583,
        size: 1,
        index: 0,
        parent: 21984,
        proxy: 58194,
    },
];

/// `ClusterJewels.lua` orbit offsets by proxy and cluster size index.
const ORBIT_OFFSETS: &[(u32, &[u32])] = &[
    (3854, &[0]),
    (7956, &[3]),
    (10643, &[4]),
    (13201, &[3, 7]),
    (18361, &[2]),
    (18756, &[4, 7, 7]),
    (22046, &[2]),
    (24452, &[5, 9]),
    (25134, &[0, 11, 11]),
    (25441, &[1, 1]),
    (26661, &[3, 5]),
    (27475, &[0]),
    (27819, &[4]),
    (28018, &[2, 3]),
    (28650, &[1, 1, 1]),
    (30275, &[2, 3, 3]),
    (33833, &[5, 9]),
    (34013, &[4, 7]),
    (35070, &[1]),
    (35313, &[4]),
    (35853, &[0, 1]),
    (35926, &[4, 7]),
    (36414, &[3]),
    (37147, &[0]),
    (37898, &[5, 11]),
    (40114, &[1]),
    (43989, &[3, 5, 5]),
    (44470, &[5]),
    (48128, &[5]),
    (48132, &[5, 9, 9]),
    (49951, &[1]),
    (50179, &[5, 11]),
    (51233, &[5, 9]),
    (53203, &[3, 5]),
    (54600, &[3]),
    (55706, &[2, 3]),
    (56439, &[5]),
    (57194, &[5, 11]),
    (58194, &[3, 5]),
    (58355, &[2, 3]),
    (63754, &[2]),
    (64166, &[1, 1]),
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

/// Returns whether the socket is mounted inside another cluster jewel.
#[must_use]
pub fn is_child_expansion_socket(id: u32) -> bool {
    expansion_socket(id).is_some_and(|socket| socket.parent != 0)
}

/// Returns the maximum cluster jewel size index (`0` = Small, `1` = Medium, `2` = Large) accepted
/// by expansion socket `id`, or `None` when `id` is not an expansion jewel socket.
#[must_use]
pub fn expansion_socket_max_size(id: u32) -> Option<u32> {
    expansion_socket(id).map(|socket| socket.size)
}

/// Returns the offset in cluster template slots for this proxy and jewel size.
pub(super) fn orbit_offset(proxy: u32, size_index: usize) -> Option<u32> {
    let index = ORBIT_OFFSETS
        .binary_search_by_key(&proxy, |&(id, _)| id)
        .ok()?;
    ORBIT_OFFSETS[index].1.get(size_index).copied()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn all_expansion_socket_proxies_have_offsets_for_supported_sizes() {
        assert_eq!(EXPANSION_SOCKETS.len(), 42);
        let proxies: HashSet<_> = EXPANSION_SOCKETS
            .iter()
            .map(|socket| socket.proxy)
            .collect();
        assert_eq!(proxies.len(), 42);
        assert_eq!(ORBIT_OFFSETS.len(), proxies.len());
        for socket in EXPANSION_SOCKETS {
            for size in 0..=socket.size as usize {
                let total = if size == 0 { 6 } else { 12 };
                assert!(orbit_offset(socket.proxy, size).is_some_and(|offset| offset < total));
            }
        }
    }

    #[test]
    fn recognizes_only_child_expansion_sockets() {
        assert!(is_child_expansion_socket(29712));
        assert!(is_child_expansion_socket(12613));
        assert!(!is_child_expansion_socket(7960));
        assert!(!is_child_expansion_socket(65536));
        assert!(!is_child_expansion_socket(0));
    }
}
