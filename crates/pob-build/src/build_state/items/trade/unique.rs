//! The unique items that upstream lists under "Other trades" of the trade search: the search
//! weighs the mods of the unique, or for Megalomaniac the notables that it adds
//! (`TradeQueryGenerator:StartQuery`, `GeneratePassiveNodeWeights`, and
//! `TradeQuery:GetResultEvaluation`).

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::slot::TradeSlot;
use super::stat_weights::{TradeStatChange, TradeStatWeight, stat_changes, weighted_ratio};
use crate::build_state::edit::active_spec_mut;
use crate::build_state::items::craft::validate_cluster_destination_socket;
use crate::build_state::passive::spec_and_tree;
use crate::{BuildError, GameData, UnifiedCalcOutput, evaluate_build};

/// A unique item that the trade search can look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TradeUnique {
    /// A cluster jewel (`PoE` 1) or a Diamond (`PoE` 2) that adds notables.
    Megalomaniac,
    /// A jewel with aura mods (`PoE` 1).
    WatchersEye,
    /// A ring that grants support gems (`PoE` 1).
    PearlOfTsoatha,
    /// A Diamond with jewel mods (`PoE` 2).
    HeartOfTheWell,
    /// A Time-Lost Diamond with radius mods (`PoE` 2).
    AgainstTheDarkness,
}

/// Where the search rates a unique item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TradePlace {
    /// The build with the notables of the item allocated.
    Nodes,
    /// The build with the item in a slot or a jewel socket.
    Slot(TradeSlot),
}

impl TradeUnique {
    /// The unique items of `game`, in the order of upstream.
    #[must_use]
    pub const fn of_game(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[Self::Megalomaniac, Self::WatchersEye, Self::PearlOfTsoatha],
            Game::Poe2 => &[
                Self::Megalomaniac,
                Self::HeartOfTheWell,
                Self::AgainstTheDarkness,
            ],
        }
    }

    /// The name of the item.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Megalomaniac => "Megalomaniac",
            Self::WatchersEye => "Watcher's Eye",
            Self::PearlOfTsoatha => "Pearl of Tsoatha",
            Self::HeartOfTheWell => "Heart of the Well",
            Self::AgainstTheDarkness => "Against the Darkness",
        }
    }

    /// The query mod group of the mods of the item.
    pub(super) const fn mod_group(self, game: Game) -> &'static str {
        match (self, game) {
            (Self::Megalomaniac, Game::Poe1) => "PassiveNode",
            (Self::Megalomaniac, Game::Poe2) => "AllocatesXEnchant",
            (Self::WatchersEye, _) => "WatchersEye",
            (Self::PearlOfTsoatha, _) => "PearlOfTsoatha",
            (Self::HeartOfTheWell, _) => "HeartOfTheWell",
            (Self::AgainstTheDarkness, _) => "AgainstTheDarkness",
        }
    }

    /// The category of the value ranges of the mods.
    pub(super) const fn ranges(self) -> &'static str {
        match self {
            Self::PearlOfTsoatha => "Ring",
            _ => "AnyJewel",
        }
    }

    /// The base type that the search asks for, if the item has one base.
    pub(super) const fn base_type(self, game: Game) -> Option<&'static str> {
        match (self, game) {
            (Self::Megalomaniac, Game::Poe1) => Some("Medium Cluster Jewel"),
            (Self::Megalomaniac | Self::HeartOfTheWell, Game::Poe2) => Some("Diamond"),
            (Self::AgainstTheDarkness, _) => Some("Time-Lost Diamond"),
            _ => None,
        }
    }

    /// The `category` filter of the search: only Watcher's Eye has one.
    pub(super) const fn category(self) -> Option<&'static str> {
        match self {
            Self::WatchersEye => Some("jewel"),
            _ => None,
        }
    }

    /// The base of the item that tests the mods.
    pub(super) const fn test_base(self, game: Game) -> (&'static str, bool) {
        match (self, game) {
            (Self::PearlOfTsoatha, _) => ("Prismatic Ring", false),
            (_, Game::Poe1) => ("Prismatic Jewel", false),
            (_, Game::Poe2) => ("Time-Lost Sapphire", true),
        }
    }

    /// Where the search rates the item: a jewel goes into the first allocated jewel socket of the
    /// tree that does not hold a jewel of a notable, and Pearl of Tsoatha into the first ring.
    pub(super) fn place(
        self,
        doc: &BuildDocument,
        game_data: &GameData,
    ) -> Result<TradePlace, BuildError> {
        match self {
            Self::Megalomaniac => Ok(TradePlace::Nodes),
            Self::PearlOfTsoatha => Ok(TradePlace::Slot(TradeSlot::Slot("Ring 1".to_owned()))),
            Self::WatchersEye | Self::HeartOfTheWell | Self::AgainstTheDarkness => {
                let (spec, tree) = spec_and_tree(doc, game_data)?;
                let mut sockets: Vec<u32> = spec
                    .nodes
                    .iter()
                    .copied()
                    .filter(|id| {
                        tree.node(*id).is_some_and(|node| {
                            node.kind == NodeKind::JewelSocket && !node.contain_jewel_socket
                        })
                    })
                    .collect();
                sockets.sort_unstable();
                sockets
                    .first()
                    .map(|socket| TradePlace::Slot(TradeSlot::Socket(*socket)))
                    .ok_or_else(|| {
                        BuildError::InvalidInput(format!(
                            "searching for {} requires an allocated jewel socket",
                            self.name()
                        ))
                    })
            }
        }
    }

    /// Where Equip puts a listing of the item, if it fits somewhere without taking the place of
    /// another jewel. A `PoE` 1 Megalomaniac is a Medium Cluster Jewel, which fits only a free
    /// expansion socket that is large enough (upstream `IsItemValidForSlot`). A `PoE` 2
    /// Megalomaniac goes where a Watcher's Eye goes, and the other items where the search rated
    /// them.
    pub(super) fn equip_slot(self, doc: &BuildDocument, game_data: &GameData) -> Option<TradeSlot> {
        let place = match (self, doc.game) {
            (Self::Megalomaniac, Game::Poe1) => {
                return free_cluster_socket(doc, game_data, "Medium Cluster Jewel")
                    .map(TradeSlot::Socket);
            }
            (Self::Megalomaniac, Game::Poe2) => Self::WatchersEye.place(doc, game_data),
            _ => self.place(doc, game_data),
        };
        match place {
            Ok(TradePlace::Slot(slot)) => Some(slot),
            Ok(TradePlace::Nodes) | Err(_) => None,
        }
    }
}

/// The first allocated expansion socket without a jewel that a cluster jewel of `base_name`
/// fits.
fn free_cluster_socket(doc: &BuildDocument, game_data: &GameData, base_name: &str) -> Option<u32> {
    let (spec, tree) = spec_and_tree(doc, game_data).ok()?;
    let jewel = game_data
        .data
        .cluster_jewels
        .iter()
        .find(|jewel| jewel.base_name == base_name)?;
    let mut sockets: Vec<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|id| !spec.sockets.contains_key(id))
        .filter(|id| {
            validate_cluster_destination_socket(
                doc,
                Some(tree),
                game_data.poe1_parser().ok(),
                *id,
                jewel,
            )
            .is_ok()
        })
        .collect();
    sockets.sort_unstable();
    sockets.first().copied()
}

/// The notable that a Megalomaniac mod line adds: `1 Added Passive Skill is <name>` names a
/// notable of a cluster jewel (`PoE` 1), and `Allocates <name>` a notable of the tree (`PoE` 2).
pub(super) fn added_notable<'a>(
    game: Game,
    tree: &'a PassiveTreeData,
    line: &str,
) -> Option<&'a TreeNode> {
    let line = line.trim();
    match game {
        Game::Poe1 => {
            let name = line.strip_prefix("1 Added Passive Skill is ")?;
            tree.nodes.iter().find(|node| {
                node.group_id.is_none()
                    && node.ascendancy_name.is_none()
                    && node.kind == NodeKind::Notable
                    && node.name == name
            })
        }
        Game::Poe2 => {
            let name = line.strip_prefix("Allocates ")?;
            tree.nodes
                .iter()
                .find(|node| node.kind == NodeKind::Notable && node.name.eq_ignore_ascii_case(name))
        }
    }
}

/// Calculates `doc` with the nodes `ids` allocated (`calcFunc({ addNodes })`).
pub(super) fn evaluate_with_nodes(
    doc: &BuildDocument,
    game_data: &GameData,
    ids: &[u32],
) -> Result<UnifiedCalcOutput, BuildError> {
    let mut doc = doc.clone();
    let spec = active_spec_mut(&mut doc)
        .ok_or_else(|| BuildError::InvalidInput("the build has no passive tree".to_owned()))?;
    for id in ids {
        if !spec.nodes.contains(id) {
            spec.nodes.push(*id);
        }
    }
    evaluate_build(&doc, game_data)
}

/// The weight and the stat changes of a Megalomaniac with the notables of `text`. A `PoE` 1
/// jewel can allocate 2 or 3 of its notables: the weight sums the weight per point of each
/// choice, and the changes are of the best choice. A `PoE` 2 jewel allocates all of them.
pub(super) fn rate_megalomaniac(
    doc: &BuildDocument,
    game_data: &GameData,
    baseline: &UnifiedCalcOutput,
    weights: &[TradeStatWeight],
    text: &str,
) -> Option<(f64, Vec<TradeStatChange>)> {
    let (_, tree) = spec_and_tree(doc, game_data).ok()?;
    let nodes: Vec<&TreeNode> = text
        .lines()
        .filter_map(|line| added_notable(doc.game, tree, line))
        .filter(|node| doc.game == Game::Poe1 || !node.recipe.is_empty())
        .collect();
    let ids: Vec<u32> = nodes.iter().map(|node| node.id).collect();
    // Each choice of notables, with the points that it costs with the jewel socket.
    let choices: Vec<(Vec<u32>, f64)> = match (doc.game, ids.as_slice()) {
        (Game::Poe1, &[a, b, c]) => vec![
            (vec![a, b], 4.0),
            (vec![a, c], 4.0),
            (vec![b, c], 4.0),
            (vec![a, b, c], 5.0),
        ],
        (Game::Poe1, _) | (_, []) => return None,
        (Game::Poe2, ids) => vec![(ids.to_vec(), 1.0)],
    };
    let max_increase = game_data.constants.max_stat_increase();
    let mut total = 0.0;
    let mut best: Option<(f64, Vec<TradeStatChange>)> = None;
    for (choice, points) in choices {
        let output = evaluate_with_nodes(doc, game_data, &choice).ok()?;
        let weight = weighted_ratio(baseline, &output, weights, max_increase) / points;
        total += weight;
        if best.as_ref().is_none_or(|(known, _)| weight > *known) {
            best = Some((
                weight,
                stat_changes(baseline, &output, weights, max_increase),
            ));
        }
    }
    best.map(|(_, changes)| (total, changes))
}
