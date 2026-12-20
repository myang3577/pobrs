//! The alternate passives that conquered passives get: the game tables `AlternatePassiveSkills`
//! and `AlternatePassiveAdditions`, and the rules of each jewel type (port of `DataManager.cs`,
//! `AlternateTreeVersion.cs`, and `TimelessJewel.cs`).

use std::collections::HashMap;

use super::tree::PassiveKind;

/// A value range of a stat, both ends included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatRange {
    /// Lowest roll.
    pub min: i32,
    /// Highest roll.
    pub max: i32,
}

/// A row of `AlternatePassiveSkills`: a passive that replaces a conquered passive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlternatePassive {
    /// The row index.
    pub index: u32,
    /// The passive id (`Id`), for example `vaal_notable_random_offense`.
    pub id: String,
    /// The passive name (`Name`), for example `Might of the Vaal`.
    pub name: String,
    /// The jewel type (the row of `AlternateTreeVersions`).
    pub jewel_type: u32,
    /// The kinds of passive it replaces (`PassiveType`).
    pub passive_kinds: Vec<i32>,
    /// The number of stats (`StatsKeys`).
    pub stat_count: usize,
    /// The ranges of the first four stats (`Stat1` to `Stat4`).
    pub stats: [StatRange; 4],
    /// The spawn weight.
    pub spawn_weight: u32,
    /// The number of additions it adds to those of the jewel type (`Random`).
    pub additions: [u32; 2],
}

/// A row of `AlternatePassiveAdditions`: stats that a conquered passive gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlternateAddition {
    /// The row index.
    pub index: u32,
    /// The addition id (`Id`), for example `vaal_small_fire_damage`.
    pub id: String,
    /// The jewel type (the row of `AlternateTreeVersions`).
    pub jewel_type: u32,
    /// The kinds of passive it applies to (`PassiveType`).
    pub passive_kinds: Vec<i32>,
    /// The number of stats (`StatsKeys`).
    pub stat_count: usize,
    /// The ranges of the first two stats (`Stat1` and `Stat2`).
    pub stats: [StatRange; 2],
    /// The spawn weight.
    pub spawn_weight: u32,
}

/// The two game tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlternateTables {
    /// `AlternatePassiveSkills`, in row order.
    pub passives: Vec<AlternatePassive>,
    /// `AlternatePassiveAdditions`, in row order.
    pub additions: Vec<AlternateAddition>,
}

/// The rules of a jewel type that the game tables do not hold the way the client reads them
/// (`AlternateTreeVersion.cs`).
#[derive(Debug, Clone, Copy)]
pub(super) struct JewelRules {
    /// The jewel type, 1 to 11.
    pub(super) jewel_type: u32,
    pub(super) replaces_small_attributes: bool,
    pub(super) replaces_small_normals: bool,
    /// The number of additions of a passive that is not replaced.
    pub(super) additions: [u32; 2],
    /// The chance in percent that a notable is replaced.
    pub(super) notable_replacement_weight: u32,
}

impl JewelRules {
    /// The rules of jewel types 1 to 11.
    pub(super) const fn of(jewel_type: u32) -> Option<Self> {
        let (small_attributes, small_normals, additions, notable_weight) = match jewel_type {
            // Glorious Vanity and Elegant Hubris.
            1 | 5 => (true, true, 0, 100),
            2 | 3 => (false, false, 1, 0),
            4 => (true, false, 1, 20),
            6 => (false, false, 1, 100),
            7..=11 => (true, true, 1, 0),
            _ => return None,
        };
        Some(Self {
            jewel_type,
            replaces_small_attributes: small_attributes,
            replaces_small_normals: small_normals,
            additions: [additions, additions],
            notable_replacement_weight: notable_weight,
        })
    }
}

/// A jewel of a type and seed (`TimelessJewel.cs`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Jewel {
    pub(super) rules: JewelRules,
    /// The seed that the conquest rolls use. Elegant Hubris divides the item seed by 20.
    pub(super) seed: u32,
}

impl Jewel {
    pub(super) fn new(jewel_type: u32, item_seed: u32) -> Result<Self, String> {
        let rules =
            JewelRules::of(jewel_type).ok_or_else(|| format!("no jewel type {jewel_type}"))?;
        let seed = if jewel_type == 5 {
            item_seed / 20
        } else {
            item_seed
        };
        Ok(Self { rules, seed })
    }
}

/// The alternate passives and additions of one jewel type and passive kind, in row order, and the
/// sum of the addition weights.
#[derive(Debug, Default)]
pub(super) struct Candidates<'a> {
    pub(super) passives: Vec<&'a AlternatePassive>,
    pub(super) additions: Vec<&'a AlternateAddition>,
    pub(super) addition_weight: u32,
}

/// The game tables with the lookups of `DataManager.cs`.
pub(super) struct Alternates<'a> {
    tables: &'a AlternateTables,
    candidates: HashMap<(u32, PassiveKind), Candidates<'a>>,
    empty: Candidates<'a>,
}

impl<'a> Alternates<'a> {
    pub(super) fn new(tables: &'a AlternateTables) -> Self {
        let mut candidates: HashMap<(u32, PassiveKind), Candidates<'a>> = HashMap::new();
        for addition in &tables.additions {
            for kind in addition
                .passive_kinds
                .iter()
                .filter_map(|kind| PassiveKind::from_table(*kind))
            {
                let entry = candidates.entry((addition.jewel_type, kind)).or_default();
                entry.additions.push(addition);
                entry.addition_weight = entry.addition_weight.wrapping_add(addition.spawn_weight);
            }
        }
        for passive in &tables.passives {
            for kind in passive
                .passive_kinds
                .iter()
                .filter_map(|kind| PassiveKind::from_table(*kind))
            {
                candidates
                    .entry((passive.jewel_type, kind))
                    .or_default()
                    .passives
                    .push(passive);
            }
        }
        Self {
            tables,
            candidates,
            empty: Candidates::default(),
        }
    }

    /// The candidates of a jewel type for a passive kind.
    pub(super) fn candidates(&self, jewel_type: u32, kind: PassiveKind) -> &Candidates<'a> {
        self.candidates
            .get(&(jewel_type, kind))
            .unwrap_or(&self.empty)
    }

    /// The passive that replaces a keystone: the first row of the jewel type, if it applies to
    /// keystones (`GetAlternatePassiveSkillKeyStone`).
    pub(super) fn keystone(&self, jewel_type: u32) -> Option<&'a AlternatePassive> {
        self.tables
            .passives
            .iter()
            .find(|passive| passive.jewel_type == jewel_type)
            .filter(|passive| {
                passive
                    .passive_kinds
                    .contains(&(PassiveKind::Keystone as i32))
            })
    }
}
