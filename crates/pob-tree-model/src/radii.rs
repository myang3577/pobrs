//! The radius of each node kind, which the hit test and the rings around nodes use.

use pob_core::Game;

use crate::layout::{NodeStyle, TreeKind};

/// A radius in tree units for each node kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeRadii {
    /// Ordinary small passives.
    pub normal: f64,
    /// Notables.
    pub notable: f64,
    /// Keystones.
    pub keystone: f64,
    /// Masteries.
    pub mastery: f64,
    /// Jewel sockets.
    pub socket: f64,
    /// Class and ascendancy starts.
    pub start: f64,
}

impl NodeRadii {
    /// The radii of nodes that draw as plain shapes, without sprites.
    pub const PLAIN: Self = Self {
        normal: 18.0,
        notable: 30.0,
        keystone: 42.0,
        mastery: 28.0,
        socket: 30.0,
        start: 30.0,
    };

    /// The radii of the visible frames of the nodes of a tree of `game` and `kind` that draw as
    /// sprites. The rings of the overlays draw at them, so they stay outside the art.
    #[must_use]
    pub const fn sprites(game: Game, kind: TreeKind) -> Self {
        match (game, kind) {
            (Game::Poe1, _) => Self {
                normal: 40.0,
                notable: 56.0,
                keystone: 80.0,
                mastery: 44.0,
                socket: 56.0,
                start: 40.0,
            },
            (Game::Poe2, TreeKind::Character) => Self {
                normal: 46.0,
                notable: 66.0,
                keystone: 96.0,
                mastery: 46.0,
                socket: 62.0,
                start: 40.0,
            },
            // The `PoE` 2 Atlas draws its frames at one tree unit per pixel of the art. It has
            // no masteries and no jewel sockets.
            (Game::Poe2, TreeKind::Atlas) => Self {
                normal: 42.0,
                notable: 76.0,
                keystone: 110.0,
                mastery: 42.0,
                socket: 42.0,
                start: 100.0,
            },
        }
    }

    /// The radius of `kind`.
    #[must_use]
    pub const fn of(&self, kind: NodeStyle) -> f64 {
        match kind {
            NodeStyle::Normal => self.normal,
            NodeStyle::Notable => self.notable,
            NodeStyle::Keystone => self.keystone,
            NodeStyle::Mastery => self.mastery,
            NodeStyle::Socket => self.socket,
            NodeStyle::Start => self.start,
        }
    }

    /// The largest radius.
    #[must_use]
    pub fn max(&self) -> f64 {
        [
            self.normal,
            self.notable,
            self.keystone,
            self.mastery,
            self.socket,
            self.start,
        ]
        .into_iter()
        .fold(0.0, f64::max)
    }
}
