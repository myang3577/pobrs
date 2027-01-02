//! What a timeless jewel seed gives, as the seed finder of both games reads it.

use super::LegionNodeDef;

/// One conqueror of a timeless jewel kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessConqueror {
    /// Conqueror name as the item shows it, for example `Doryani`.
    pub name: String,
    /// Name of the keystone that the conqueror gives, if any.
    pub keystone: Option<String>,
}

/// A Legion passive that a timeless jewel can give to a tree passive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelessModRef<'a> {
    /// The Legion passive.
    pub def: &'a LegionNodeDef,
    /// True when the passive replaces the tree passive, false when it adds stats.
    pub replaces: bool,
    /// Rolls of the first and second stat that the tree search weighs: Glorious Vanity weighs
    /// its `sortedStats`, Abyss jewels the stats with index 1 and 2. `None` for the first stat
    /// counts as a roll of 1, and `None` for the second as no second stat. Other jewels have
    /// fixed values and no rolls.
    pub rolls: [Option<f64>; 2],
}

/// How a seed changes one passive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessNodeChange {
    /// Name of the passive after the change.
    pub name: String,
    /// Stat lines that the jewel gives: all lines of a replaced passive, or the added lines.
    pub stat_lines: Vec<String>,
    /// True when the jewel replaces the passive, false when it adds stats.
    pub replaced: bool,
}

/// Legion passives that one seed gives to one tree passive.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelessSeedNode<'a> {
    /// Tree passive id.
    pub node_id: u32,
    /// The Legion passives, the replacement first.
    pub mods: Vec<TimelessModRef<'a>>,
}

/// Small passives in the radius that a scan reads (`targetSmallNodes`). Every seed of Lethal
/// Pride, Brutal Restraint, and Militant Faith adds an attribute or Devotion to them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimelessSmallPassives {
    /// Passives named `Strength`, `Dexterity`, or `Intelligence`.
    pub attribute: usize,
    /// Other small passives.
    pub other: usize,
}
