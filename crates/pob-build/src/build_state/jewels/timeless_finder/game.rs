//! The timeless jewels of each game behind one set of types, so that both games share the finder.

use std::collections::HashSet;

use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use pob_data_gen::default_tree_version;
use pob_data_gen::game_data::{
    GameDataBundle, TimelessConqueror, TimelessModRef, TimelessNodeChange, TimelessSeedNode,
    TimelessSmallPassives,
};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};
use pob_poe1::calc as poe1;
use pob_poe2::calc as poe2;

use super::militant_faith;
use super::totals::MILITANT_FAITH;
use crate::BuildError;

/// `PoE` 1 jewel types whose Legion passives have fixed values. The other `PoE` 1 jewels roll the
/// stats of their passives, so a weight measures one point of a roll (`usesVariableRolls`).
const POE1_FIXED_VALUE_TYPES: std::ops::RangeInclusive<u8> = 2..=6;

const GLORIOUS_VANITY: u8 = 1;

/// One kind of timeless jewel.
#[derive(Debug, Clone, Copy)]
pub(super) enum JewelKind {
    Poe1(&'static poe1::TimelessJewelKind),
    Poe2(&'static poe2::TimelessJewelKind),
}

impl JewelKind {
    /// The kinds of `game` in jewel type order.
    pub(super) fn all(game: Game) -> Vec<Self> {
        match game {
            Game::Poe1 => poe1::timeless_jewel_kinds()
                .iter()
                .map(Self::Poe1)
                .collect(),
            Game::Poe2 => poe2::timeless_jewel_kinds()
                .iter()
                .map(Self::Poe2)
                .collect(),
        }
    }

    pub(super) fn find(game: Game, jewel_type: u8) -> Result<Self, BuildError> {
        Self::all(game)
            .into_iter()
            .find(|kind| kind.id() == jewel_type)
            .ok_or_else(|| {
                BuildError::InvalidInput(format!(
                    "the game has no timeless jewel type {jewel_type}"
                ))
            })
    }

    pub(super) fn id(self) -> u8 {
        match self {
            Self::Poe1(kind) => kind.id,
            Self::Poe2(kind) => kind.id,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Poe1(kind) => kind.name,
            Self::Poe2(kind) => kind.name,
        }
    }

    pub(super) fn item_name(self) -> &'static str {
        match self {
            Self::Poe1(kind) => kind.item_name,
            Self::Poe2(kind) => kind.name,
        }
    }

    /// The lowest item seed, the highest one, and the difference between two.
    pub(super) fn item_seed_range(self) -> (u32, u32, u32) {
        match self {
            Self::Poe1(kind) => kind.item_seed_range(),
            Self::Poe2(kind) => (kind.seeds.0, kind.seeds.1, 1),
        }
    }

    pub(super) fn conquerors(self, data: &GameDataBundle) -> Vec<TimelessConqueror> {
        match self {
            Self::Poe1(kind) => kind.conquerors(data),
            Self::Poe2(kind) => kind.conquerors(data),
        }
    }

    pub(super) fn has_conqueror(self, name: &str) -> bool {
        match self {
            Self::Poe1(kind) => kind.has_conqueror(name),
            Self::Poe2(kind) => kind.has_conqueror(name),
        }
    }

    pub(super) fn searchable_mods(self, data: &GameDataBundle) -> Vec<TimelessModRef<'_>> {
        match self {
            Self::Poe1(kind) => kind.searchable_mods(&data.legion),
            Self::Poe2(kind) => kind.searchable_mods(data),
        }
    }

    /// Whether the finder can read what the seeds do. Only the jewels of `PoE` 1 need a table.
    pub(super) fn is_searchable(self, data: &GameDataBundle) -> bool {
        match self {
            Self::Poe1(kind) => data.timeless.has_table(kind.id),
            Self::Poe2(_) => true,
        }
    }

    /// Whether the Legion passives of the jewel have fixed values.
    pub(super) fn has_fixed_values(self) -> bool {
        match self {
            Self::Poe1(kind) => POE1_FIXED_VALUE_TYPES.contains(&kind.id),
            Self::Poe2(_) => true,
        }
    }

    /// Whether one weight scores a whole Legion passive that replaces a passive (`replaces`) or
    /// adds to it. Only the replacements of Glorious Vanity roll their stats.
    pub(super) fn has_one_weight(self, replaces: bool) -> bool {
        self.has_fixed_values()
            || matches!(self, Self::Poe1(kind) if kind.id == GLORIOUS_VANITY && !replaces)
    }

    /// Unique item text of the jewel. Only Militant Faith reads `devotion_variants`.
    pub(super) fn item_text(
        self,
        seed: u32,
        conqueror: &str,
        devotion_variants: [u32; 2],
    ) -> Result<String, BuildError> {
        match self {
            Self::Poe1(kind) if kind.id == MILITANT_FAITH => {
                militant_faith::item_text(kind, seed, conqueror, devotion_variants)
            }
            Self::Poe1(kind) => Ok(kind.item_text(seed, conqueror)),
            Self::Poe2(kind) => Ok(kind.item_text(seed, conqueror)),
        }
    }
}

/// The sockets of a tree that can hold a timeless jewel.
pub(super) enum Sockets<'a> {
    Poe1 {
        data: &'a GameDataBundle,
        tree: &'a PassiveTreeData,
        geometry: poe1::TreeGeometry,
    },
    Poe2(poe2::TimelessSockets<'a>),
}

impl<'a> Sockets<'a> {
    pub(super) fn new(game: Game, data: &'a GameDataBundle, tree: &'a PassiveTreeData) -> Self {
        match game {
            Game::Poe1 => Self::Poe1 {
                data,
                tree,
                geometry: poe1::TreeGeometry::new(tree),
            },
            Game::Poe2 => Self::Poe2(poe2::TimelessSockets::new(data, tree)),
        }
    }

    /// Whether the passive is a socket that can hold a timeless jewel.
    pub(super) fn accepts(game: Game, data: &GameDataBundle, node: &TreeNode) -> bool {
        match game {
            Game::Poe1 => {
                node.kind == NodeKind::JewelSocket
                    && node.ascendancy_name.is_none()
                    && !poe1::is_child_expansion_socket(node.id)
            }
            Game::Poe2 => poe2::TimelessSockets::accepts(data, node),
        }
    }

    /// The passives in the radius of a timeless jewel in `socket`.
    fn radius_nodes(&self, socket: u32) -> Vec<&'a TreeNode> {
        match self {
            Self::Poe1 {
                data,
                tree,
                geometry,
            } => poe1::timeless_radius_nodes_with(geometry, (data, tree), socket)
                .into_iter()
                .filter_map(|id| tree.node(id))
                .collect(),
            Self::Poe2(sockets) => sockets.radius_nodes(socket),
        }
    }

    /// The notables in the radius of a timeless jewel in `socket`.
    pub(super) fn notables(&self, socket: u32) -> Vec<u32> {
        let nodes = self.radius_nodes(socket).into_iter();
        nodes
            .filter(|node| node.kind == NodeKind::Notable)
            .map(|node| node.id)
            .collect()
    }

    /// The name of the area around `socket`. In `PoE` 1, three sockets have a fixed name, and
    /// the others take the nearest keystone (`TreeTab.lua:1325-1345`).
    pub(super) fn area_name(&self, socket: u32) -> Option<&'a str> {
        let geometry = match self {
            Self::Poe1 { geometry, .. } => geometry,
            Self::Poe2(sockets) => return sockets.area_name(socket),
        };
        let fixed = match socket {
            26725 => Some("Marauder"),
            54127 => Some("Duelist"),
            7960 => Some("Templar/Witch"),
            _ => None,
        };
        fixed.or_else(|| {
            self.radius_nodes(socket)
                .iter()
                .filter(|node| node.kind == NodeKind::Keystone)
                .filter_map(|node| Some((geometry.distance_squared(socket, node.id)?, node)))
                .min_by(|(da, a), (db, b)| da.total_cmp(db).then_with(|| a.id.cmp(&b.id)))
                .map(|(_, node)| node.name.as_str())
        })
    }
}

/// Seed scan of one kind of timeless jewel in one socket.
pub(super) enum SeedScan<'a> {
    Poe1(Box<poe1::TimelessSeedScan<'a>>),
    Poe2(poe2::TimelessSeedScan<'a>),
}

impl<'a> SeedScan<'a> {
    /// Prepares a scan of `kind` in `socket`. With `only`, it reads only those passives.
    pub(super) fn new(
        kind: JewelKind,
        (data, tree, spec): (&'a GameDataBundle, &'a PassiveTreeData, &TreeSpec),
        socket: u32,
        only: Option<&HashSet<u32>>,
    ) -> Result<Self, BuildError> {
        match kind {
            JewelKind::Poe1(kind) => {
                poe1::TimelessSeedScan::new(data, tree, spec, kind.id, socket, only)
                    .map(|scan| Self::Poe1(Box::new(scan)))
                    .map_err(|err| match err {
                        poe1::TimelessScanError::Table(message) => BuildError::GameData(message),
                        err => BuildError::InvalidInput(err.to_string()),
                    })
            }
            JewelKind::Poe2(_) if tree.tree_version != default_tree_version(Game::Poe2) => {
                Err(BuildError::InvalidInput(
                    "Convert the build to the latest passive tree to search for seeds.".to_owned(),
                ))
            }
            JewelKind::Poe2(kind) => poe2::TimelessSeedScan::new(data, tree, kind, socket, only)
                .map(Self::Poe2)
                .ok_or_else(|| not_a_socket(socket)),
        }
    }

    pub(super) fn seeds(&self) -> Vec<u32> {
        match self {
            Self::Poe1(scan) => scan.seeds(),
            Self::Poe2(scan) => scan.seeds(),
        }
    }

    pub(super) fn seed_nodes(&self, seed: u32) -> Vec<TimelessSeedNode<'a>> {
        match self {
            Self::Poe1(scan) => scan.seed_nodes(seed),
            Self::Poe2(scan) => scan.seed_nodes(seed),
        }
    }

    pub(super) fn node_change(&self, seed: u32, node: u32) -> Option<TimelessNodeChange> {
        match self {
            Self::Poe1(scan) => scan.node_change(seed, node),
            Self::Poe2(scan) => scan.node_change(seed, node),
        }
    }

    /// The small passives that the scan reads. Only total filters of `PoE` 1 use them.
    pub(super) fn small_passives(&self) -> TimelessSmallPassives {
        match self {
            Self::Poe1(scan) => scan.small_passives(),
            Self::Poe2(_) => TimelessSmallPassives::default(),
        }
    }
}

pub(super) fn not_a_socket(node: u32) -> BuildError {
    BuildError::InvalidInput(format!("node {node} is not a base-tree jewel socket"))
}
