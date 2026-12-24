//! The exact way against random items, for random small pools, items, steps, and targets.

use std::cell::Cell;

use pob_data_gen::game_data::AffixType::{Corrupted, Prefix, Suffix};

use super::fixtures::{
    RUN, TestAffix, TestResult, affix, assert_share, count_hits, exact, explicit, game, one_of,
};
use crate::Crafting;
use crate::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use crate::pool::{AffixId, PoolRule, Slot};
use crate::rng::Rng;
use crate::step::{CountChances, ModFilter, RollCount, Step};
use crate::target::{Requirement, Target};

const CASES: u64 = 400;
const ITEMS: u32 = 8_000;

/// Modifiers with levels, tags, linked families, changes of the slot limits, and weights that read
/// influences and the tags of other modifiers. The last two are implicit.
fn random_affixes(rng: &mut Rng) -> Vec<TestAffix> {
    let mut affixes = Vec::new();
    for _ in 0..4 + rng.below(9) {
        let kind = if rng.below(2) == 0 { Prefix } else { Suffix };
        let family = |rng: &mut Rng| format!("{kind:?}{}", rng.below(6));
        let weight = [100, 100, 200, 300][rng.below(4)];
        let mut own = affix(kind, &family(rng), weight);
        match rng.below(14) {
            0 => own.families.push(family(rng)),
            1 => own.adds = vec!["mark".to_owned()],
            2 => own.weights.insert(0, ("mark".to_owned(), 0)),
            3 => own.weights.insert(0, ("mark".to_owned(), 900)),
            4 => own.weights = vec![("ring_shaper".to_owned(), 500)],
            5 => own.families.clear(),
            6 => own.lines = vec!["+1 Prefix Modifier allowed".to_owned()],
            7 => own.lines = vec!["-1 Suffix Modifier allowed".to_owned()],
            _ => {}
        }
        own.level = [1, 20, 90][rng.below(3).min(rng.below(3))];
        for tag in ["fire", "attack"] {
            if rng.below(3) == 0 {
                own.tags.push(tag.to_owned());
            }
        }
        affixes.push(own);
    }
    affixes.push(affix(Corrupted, "Implicit1", 0));
    affixes.push(affix(Corrupted, "Implicit2", 0));
    affixes
}

struct Case<'a> {
    crafting: &'a Crafting,
    affixes: &'a [TestAffix],
    rng: Rng,
}

impl Case<'_> {
    fn steps(&mut self, max: usize) -> Vec<Step> {
        (0..=self.rng.below(max)).map(|_| self.step()).collect()
    }

    fn any_affix(&mut self) -> AffixId {
        let at = self.rng.below(self.affixes.len() - 2);
        AffixId(u32::try_from(at).unwrap_or(0))
    }

    fn implicit(&mut self) -> AffixId {
        let at = self.affixes.len() - 1 - self.rng.below(2);
        AffixId(u32::try_from(at).unwrap_or(0))
    }

    fn slot(&mut self) -> Option<Slot> {
        one_of(
            &mut self.rng,
            &[None, None, Some(Slot::Prefix), Some(Slot::Suffix)],
        )
        .flatten()
    }

    fn count(&mut self, max: usize) -> u8 {
        u8::try_from(1 + self.rng.below(max)).unwrap_or(1)
    }

    fn weights(&mut self) -> Vec<(AffixId, u32)> {
        let weight = |rng: &mut Rng| [0, 1, 2][rng.below(3)];
        (0..3)
            .map(|_| (self.any_affix(), weight(&mut self.rng)))
            .collect()
    }

    fn filter(&mut self) -> ModFilter {
        let kinds = [None, None, None, Some(ModKind::Rolled)];
        ModFilter {
            slot: self.slot(),
            kind: one_of(&mut self.rng, &kinds).flatten(),
            without_kind: one_of(&mut self.rng, &kinds).flatten(),
            tag: self.crafting.tag("fire").filter(|_| self.rng.below(4) == 0),
            known: self.rng.below(4) == 0,
            among: if self.rng.below(5) == 0 {
                (0..4).map(|_| self.any_affix()).collect()
            } else {
                Vec::new()
            },
        }
    }

    fn rule(&mut self) -> PoolRule {
        let mut rule = explicit();
        match (self.rng.below(5), self.crafting.tag("fire")) {
            (0, Some(fire)) => rule.tag_percent = vec![(fire, 250)],
            (1, Some(fire)) => rule.without_tags = vec![fire],
            (2, _) => rule.slot = self.slot(),
            (3, _) => rule.min_level = 10,
            _ => {}
        }
        rule
    }

    fn step(&mut self) -> Step {
        match self.rng.below(14) {
            0 => Step::Clear(self.filter()),
            1 | 2 => Step::Remove {
                count: self.count(2),
                filter: self.filter(),
                lowest_level: self.rng.below(2) == 0,
            },
            3 => Step::AddOneOf {
                affixes: self.weights(),
                kind: ModKind::Crafted,
                fractured: self.rng.below(4) == 0,
            },
            4 => Step::AddUnrevealed {
                count: RollCount::Add(self.count(2)),
                slot: self.slot(),
            },
            5 | 6 => Step::Reveal {
                options: self.count(3),
                guaranteed: (self.crafting.tag("fire").into_iter())
                    .filter(|_| self.rng.below(3) == 0)
                    .collect(),
                rerolls: self.count(2) - 1,
                rule: self.rule(),
                kind: ModKind::Desecrated,
            },
            7 => Step::Fracture(self.filter()),
            8 => Step::ReplaceOneOf(vec![
                (self.any_affix(), self.any_affix()),
                (self.any_affix(), self.any_affix()),
            ]),
            9 => Step::SetImplicit {
                removes: vec![self.implicit()],
                affixes: vec![(self.implicit(), 1), (self.implicit(), 2)],
            },
            10 => Step::Chance {
                percent: 30,
                steps: vec![Step::AddInfluence(Influence::Shaper), self.step()],
            },
            11 => Step::Roll {
                count: RollCount::Total(CountChances(vec![(2, 1), (4, 2), (5, 1)])),
                rule: self.rule(),
            },
            _ => Step::Roll {
                count: RollCount::Add(self.count(4)),
                rule: self.rule(),
            },
        }
    }

    fn item(&mut self) -> CraftItem {
        let mut item = CraftItem {
            rarity: Rarity::Rare,
            ..CraftItem::new(0, 86)
        };
        for _ in 0..self.rng.below(5) {
            let affix = self.any_affix();
            let Some(slot) = self.crafting.affix(affix).slot() else {
                continue;
            };
            item.mods.push(ItemMod::Known {
                affix,
                slot,
                kind: [ModKind::Rolled, ModKind::Crafted][self.rng.below(2)],
                fractured: self.rng.below(3) == 0,
            });
            if !self.crafting.is_valid(&item) {
                item.mods.pop();
            }
        }
        item
    }

    fn target(&mut self) -> Target {
        let mut required = Vec::new();
        for _ in 0..=self.rng.below(3) {
            required.push(Requirement((0..3).map(|_| self.any_affix()).collect()));
        }
        if self.rng.below(4) == 0 {
            required.push(Requirement(vec![self.implicit()]));
        }
        let mut blocked: Vec<_> = (0..self.rng.below(3)).map(|_| self.any_affix()).collect();
        if self.rng.below(4) == 0 {
            blocked.push(self.implicit());
        }
        Target {
            min_required: 1 + self.rng.below(required.len()),
            required,
            blocked,
        }
    }
}

/// Runs `check` with the random case of each seed from `first` on.
fn for_each_case(first: u64, check: impl Fn(&mut Case<'_>, &str) -> TestResult) -> TestResult {
    for seed in first..first + CASES {
        let mut rng = Rng::new(seed);
        let affixes = random_affixes(&mut rng);
        let crafting = game(&affixes)?;
        let mut case = Case {
            crafting: &crafting,
            affixes: &affixes,
            rng,
        };
        check(&mut case, &format!("seed {seed}"))?;
    }
    Ok(())
}

#[test]
fn exact_chances_agree_with_random_items() -> TestResult {
    let between = Cell::new(0);
    for_each_case(0, |case, seed| {
        let (item, steps, target) = (case.item(), case.steps(4), case.target());
        let chance = exact(case.crafting, &item, &steps, &target)?;
        let mut hits = 0;
        count_hits(case.crafting, (&item, &steps, &target), ITEMS, |item| {
            hits += u32::from(target.met(item));
        });
        let text = format!("{seed}: {item:?} {steps:?} {target:?}");
        assert_share(hits, ITEMS, chance, 4.0, &text);
        between.set(between.get() + u32::from(chance > 0.01 && chance < 0.99));
        Ok(())
    })?;
    // Enough cases have a chance that a wrong rule would change.
    assert!(between.get() > 50, "{between:?}");
    Ok(())
}

#[test]
fn the_list_of_chances_agrees_with_random_items() -> TestResult {
    for_each_case(1000, |case, seed| {
        let (item, steps) = (case.item(), case.steps(3));
        let list = case.crafting.chance_by_affix(&item, &steps, &RUN);
        let list = list.ok_or("cancelled")?;
        let mut hits = vec![0; case.affixes.len()];
        let any = Target::default();
        count_hits(case.crafting, (&item, &steps, &any), ITEMS, |item| {
            for affix in item.affixes().chain(item.implicits.iter().copied()) {
                hits[affix.index()] += 1;
            }
        });
        for (id, hits) in (0..).map(AffixId).zip(hits) {
            // A modifier without a family can be on an item twice.
            if case.affixes[id.index()].families.is_empty() {
                continue;
            }
            let chance = list
                .iter()
                .find(|(affix, _)| *affix == id)
                .map_or(0.0, |(_, odds)| odds.chance);
            let text = format!("{seed}: {id:?} {item:?} {steps:?}");
            assert_share(hits, ITEMS, chance, 5.0, &text);
        }
        Ok(())
    })
}
