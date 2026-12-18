//! The `PoE` 2 weapon sets of the passive tree.

use crate::color::Rgba;
use crate::scene::NodeSet;

/// A passive tree weapon set of `PoE` 2, numbered as in the build file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeaponSet {
    /// Weapon set 1.
    First,
    /// Weapon set 2.
    Second,
    /// Weapon set 3.
    Third,
}

impl WeaponSet {
    /// The color of an allocated edge of the set, and of the ring around its sprite nodes.
    #[must_use]
    pub const fn edge_color(self) -> Rgba {
        match self {
            Self::First => Rgba::rgb(0xe8, 0x6a, 0x4a),
            Self::Second => Rgba::rgb(0x4a, 0xd6, 0x9d),
            Self::Third => Rgba::rgb(0x40, 0xa0, 0xff),
        }
    }

    /// The color of an allocated plain node of the set.
    #[must_use]
    pub const fn node_color(self) -> Rgba {
        match self {
            Self::First => Rgba::rgb(0xff, 0x9a, 0x7a),
            Self::Second => Rgba::rgb(0x8c, 0xf0, 0xc6),
            Self::Third => Rgba::rgb(0x80, 0xc4, 0xff),
        }
    }
}

/// The nodes allocated for each weapon set. A node outside all sets belongs to the main tree.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeaponSetNodes {
    /// The nodes of weapon set 1.
    pub first: NodeSet,
    /// The nodes of weapon set 2.
    pub second: NodeSet,
    /// The nodes of weapon set 3.
    pub third: NodeSet,
}

impl WeaponSetNodes {
    /// The weapon set that holds the node. The lowest set wins if more than one lists it.
    #[must_use]
    pub fn set_of(&self, id: u32) -> Option<WeaponSet> {
        if self.first.contains(&id) {
            Some(WeaponSet::First)
        } else if self.second.contains(&id) {
            Some(WeaponSet::Second)
        } else if self.third.contains(&id) {
            Some(WeaponSet::Third)
        } else {
            None
        }
    }

    /// The weapon set of an allocated edge. An edge between a weapon set node and a main tree
    /// node takes the set of the weapon set node, because the set path hangs off the main tree.
    #[must_use]
    pub fn edge_set(&self, from: u32, to: u32) -> Option<WeaponSet> {
        self.set_of(from).or_else(|| self.set_of(to))
    }
}

#[cfg(test)]
mod tests {
    use super::{WeaponSet, WeaponSetNodes};

    #[test]
    fn picks_the_lowest_set_and_the_set_end_of_an_edge() {
        let sets = WeaponSetNodes {
            first: [1].into_iter().collect(),
            second: [1, 2].into_iter().collect(),
            third: [3].into_iter().collect(),
        };
        assert_eq!(sets.set_of(1), Some(WeaponSet::First));
        assert_eq!(sets.set_of(2), Some(WeaponSet::Second));
        assert_eq!(sets.set_of(4), None);
        assert_eq!(sets.edge_set(4, 3), Some(WeaponSet::Third));
        assert_eq!(sets.edge_set(4, 5), None);
    }
}
