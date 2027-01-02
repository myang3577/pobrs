//! What a jewel does to one passive: it replaces it with an alternate passive or adds stats to it
//! (port of `AlternateTreeManager.cs`).

use super::alternates::{
    AlternateAddition, AlternatePassive, Alternates, Candidates, Jewel, StatRange,
};
use super::tree::{Passive, PassiveKind};
use crate::game_data::TinyMt32;

/// An addition and its stat rolls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RolledAddition<'a> {
    pub(super) addition: &'a AlternateAddition,
    pub(super) rolls: Vec<i32>,
}

/// A replacement passive, its stat rolls, and its additions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Replacement<'a> {
    pub(super) passive: &'a AlternatePassive,
    pub(super) rolls: Vec<i32>,
    pub(super) additions: Vec<RolledAddition<'a>>,
}

/// The conquest of one passive by one jewel.
pub(super) struct Conquest<'a, 'p> {
    passive: &'p Passive,
    kind: PassiveKind,
    jewel: Jewel,
    alternates: &'p Alternates<'a>,
    candidates: &'p Candidates<'a>,
}

fn roll_stat(rng: &mut TinyMt32, range: StatRange) -> i32 {
    if range.max <= range.min {
        return range.min;
    }
    // The span of a valid range fits `u32`, and the roll is below it.
    let span = range
        .max
        .wrapping_sub(range.min)
        .wrapping_add(1)
        .cast_unsigned();
    range.min.wrapping_add(rng.below(span).cast_signed())
}

impl<'a, 'p> Conquest<'a, 'p> {
    pub(super) fn new(passive: &'p Passive, jewel: Jewel, alternates: &'p Alternates<'a>) -> Self {
        let kind = passive.kind();
        Self {
            passive,
            kind,
            jewel,
            alternates,
            candidates: alternates.candidates(jewel.rules.jewel_type, kind),
        }
    }

    /// Whether the jewel has an alternate passive or addition for the passive (`CanModify`).
    pub(super) fn can_modify(&self) -> bool {
        !self.candidates.passives.is_empty() || !self.candidates.additions.is_empty()
    }

    fn rng(&self) -> TinyMt32 {
        TinyMt32::from_keys(&[self.passive.id, self.jewel.seed])
    }

    /// Whether the jewel replaces the passive (`IsPassiveSkillReplaced`).
    pub(super) fn is_replaced(&self) -> bool {
        let rules = self.jewel.rules;
        if self.kind == PassiveKind::AscendancyNotable || self.passive.keystone {
            return true;
        }
        if self.passive.notable {
            return rules.notable_replacement_weight >= 100
                || self.rng().between(0, 100) < rules.notable_replacement_weight;
        }
        if self.kind == PassiveKind::SmallAttribute {
            rules.replaces_small_attributes
        } else {
            rules.replaces_small_normals
        }
    }

    /// The replacement of the passive (`ReplacePassiveSkill`).
    pub(super) fn replace(&self) -> Result<Replacement<'a>, String> {
        if self.passive.keystone {
            let keystone = self
                .alternates
                .keystone(self.jewel.rules.jewel_type)
                .ok_or_else(|| self.error("no keystone replacement"))?;
            return Ok(Replacement {
                passive: keystone,
                rolls: vec![keystone.stats[0].min],
                additions: Vec::new(),
            });
        }
        let mut rng = self.rng();
        if self.kind == PassiveKind::Notable {
            rng.between(0, 100);
        }
        let passive = self.roll_passive(&mut rng)?;
        let rolls = passive.stats[..passive.stat_count.min(4)]
            .iter()
            .map(|range| roll_stat(&mut rng, *range))
            .collect();
        if passive.additions == [0, 0] {
            return Ok(Replacement {
                passive,
                rolls,
                additions: Vec::new(),
            });
        }
        let [min, max] = self.jewel.rules.additions;
        let additions = self.roll_additions(
            &mut rng,
            min.wrapping_add(passive.additions[0]),
            max.wrapping_add(passive.additions[1]),
        )?;
        Ok(Replacement {
            passive,
            rolls,
            additions,
        })
    }

    /// The additions of a passive that is not replaced (`AugmentPassiveSkill`).
    pub(super) fn augment(&self) -> Result<Vec<RolledAddition<'a>>, String> {
        let mut rng = self.rng();
        if self.kind == PassiveKind::Notable {
            rng.between(0, 100);
        }
        let [min, max] = self.jewel.rules.additions;
        self.roll_additions(&mut rng, min, max)
    }

    fn roll_additions(
        &self,
        rng: &mut TinyMt32,
        min: u32,
        max: u32,
    ) -> Result<Vec<RolledAddition<'a>>, String> {
        let count = if max > min {
            rng.between(min, max)
        } else {
            min
        };
        (0..count)
            .map(|_| {
                let addition = self.roll_addition(rng)?;
                let rolls = addition.stats[..addition.stat_count.min(2)]
                    .iter()
                    .map(|range| roll_stat(rng, *range))
                    .collect();
                Ok(RolledAddition { addition, rolls })
            })
            .collect()
    }

    /// One addition by weight (`RollAlternatePassiveAddition`). The weights add up to the roll
    /// bound, so a roll always finds an addition.
    fn roll_addition(&self, rng: &mut TinyMt32) -> Result<&'a AlternateAddition, String> {
        let candidates = self.candidates;
        if candidates.addition_weight == 0 {
            return Err(self.error("no addition"));
        }
        let mut roll = rng.below(candidates.addition_weight);
        for addition in &candidates.additions {
            if addition.spawn_weight > roll {
                return Ok(addition);
            }
            roll -= addition.spawn_weight;
        }
        Err(self.error("no addition for the roll"))
    }

    /// One alternate passive: each candidate in turn takes the place of the earlier pick with a
    /// chance of its weight in the weight so far (`RollAlternatePassiveSkill`).
    fn roll_passive(&self, rng: &mut TinyMt32) -> Result<&'a AlternatePassive, String> {
        let mut picked = None;
        let mut weight = 0_u32;
        for passive in &self.candidates.passives {
            weight = weight.wrapping_add(passive.spawn_weight);
            if rng.below(weight) < passive.spawn_weight {
                picked = Some(*passive);
            }
        }
        picked.ok_or_else(|| self.error("no replacement"))
    }

    fn error(&self, what: &str) -> String {
        format!(
            "jewel type {} seed {}: {what} for passive {} ({:?})",
            self.jewel.rules.jewel_type, self.jewel.seed, self.passive.id, self.kind
        )
    }
}
