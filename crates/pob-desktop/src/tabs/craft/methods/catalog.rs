//! The methods for the item with what a tile and its tooltip show, read in the background.

use std::collections::BTreeSet;

use pob_craft::method::{Cost, Method, MethodGroup, NotUsable};
use pob_craft::{poe1, poe2};
use pob_data_gen::crafting::OmenDef;
use pob_session::crafting::EstimateReason;
use pob_session::crafting::bench::{CraftingBench, DIVINE_ORB, MethodRow};

use super::Craft;

/// A method.
pub(super) struct Entry {
    pub(super) craft: Craft,
    pub(super) group: MethodGroup,
    pub(super) name: String,
    /// Client description. Empty when the client has none.
    pub(super) description: String,
    /// `BaseItemTypes.Id` of the art.
    pub(super) art: Option<String>,
    pub(super) cost: Vec<Cost>,
    pub(super) cost_text: String,
    pub(super) blocked: Option<NotUsable>,
    pub(super) reasons: Vec<EstimateReason>,
}

/// An omen that can change a method of the item.
pub(super) struct Omen {
    pub(super) def: OmenDef,
    /// The groups of the methods that it can change.
    pub(super) groups: BTreeSet<MethodGroup>,
}

/// The chosen fossils in a resonator.
pub(super) struct FossilMix {
    /// `None` when no resonator has a socket for each.
    pub(super) method: Option<Method>,
    pub(super) cost_text: String,
    pub(super) blocked: Option<NotUsable>,
}

/// Everything that the list shows for one item.
#[derive(Default)]
pub(super) struct Catalog {
    pub(super) entries: Vec<Entry>,
    pub(super) omens: Vec<Omen>,
    pub(super) fossils: Option<FossilMix>,
    /// Why the results of the methods that the item can take are estimates.
    pub(super) reasons: Vec<EstimateReason>,
}

impl Entry {
    fn of(bench: &CraftingBench, row: MethodRow) -> Self {
        let MethodRow {
            info,
            name,
            cost,
            reasons,
        } = row;
        // A Harvest craft has its description as its name.
        let description = if info.description == name {
            String::new()
        } else {
            info.description
        };
        Self {
            craft: Craft::Method(info.method),
            group: info.group,
            name,
            description,
            art: info.art,
            cost_text: bench.game().cost_text(&cost),
            cost,
            blocked: info.blocked,
            reasons,
        }
    }

    /// The Divine Orb, which the engine does not list because it changes only values.
    fn divine_orb(bench: &CraftingBench) -> Self {
        let game = bench.game();
        let defs = &game.engine().data().currencies;
        let def = defs.iter().find(|def| def.base_id == DIVINE_ORB);
        let cost = vec![Cost {
            base_id: DIVINE_ORB.to_owned(),
            count: 1,
        }];
        Self {
            craft: Craft::NewValues,
            group: MethodGroup::Currency,
            name: game.item_name(DIVINE_ORB).to_owned(),
            description: def.map_or_default(|def| def.description.clone()),
            art: Some(DIVINE_ORB.to_owned()),
            cost_text: game.cost_text(&cost),
            cost,
            blocked: bench.reroll_values_blocked(),
            reasons: Vec::new(),
        }
    }

    /// `BaseItemTypes.Id` of a fossil, which joins others before its use.
    pub(super) fn fossil(&self) -> Option<&str> {
        match &self.craft {
            Craft::Method(Method::Poe1(poe1::Method::Fossils { fossils, .. })) => {
                fossils.first().map(String::as_str)
            }
            _ => None,
        }
    }

    fn matches(&self, words: &[&str]) -> bool {
        let text = format!("{} {} {}", self.name, self.description, self.cost_text).to_lowercase();
        words.iter().all(|word| text.contains(word))
    }
}

impl Catalog {
    /// The methods for the item of `bench` with the chosen `fossils` and `omens`.
    pub(super) fn read(bench: &CraftingBench, fossils: &[String], omens: &[String]) -> Self {
        let rows = bench.methods(omens);
        let omens = possible_omens(bench, &rows);
        let mut entries: Vec<Entry> = rows.into_iter().map(|row| Entry::of(bench, row)).collect();
        entries.push(Entry::divine_orb(bench));
        let mut reasons = Vec::new();
        for reason in entries.iter().flat_map(|entry| &entry.reasons) {
            // One outcome is about a single method, whose tooltip says it.
            if *reason != EstimateReason::OneOutcome && !reasons.contains(reason) {
                reasons.push(*reason);
            }
        }
        Self {
            entries,
            omens,
            fossils: (!fossils.is_empty()).then(|| FossilMix::of(bench, fossils)),
            reasons,
        }
    }

    /// The methods for a step of a plan, whose item is not known yet: no method is blocked, and the
    /// Divine Orb is not there, because a plan does not have values.
    pub(super) fn for_plan(mut self) -> Self {
        self.entries.retain(|entry| entry.craft != Craft::NewValues);
        for entry in &mut self.entries {
            entry.blocked = None;
        }
        if let Some(mix) = &mut self.fossils
            && mix.method.is_some()
        {
            mix.blocked = None;
        }
        self
    }

    /// The groups that have methods, in the order of the engine.
    pub(super) fn groups(&self) -> Vec<MethodGroup> {
        let groups: BTreeSet<_> = self.entries.iter().map(|entry| entry.group).collect();
        groups.into_iter().collect()
    }

    /// The positions of the methods of `group` that have each word of `words` in their texts. The
    /// methods that the item can take come first.
    pub(super) fn matches(
        &self,
        group: MethodGroup,
        words: &[&str],
    ) -> impl Iterator<Item = usize> {
        let entries = self.entries.iter().enumerate();
        let (usable, blocked): (Vec<_>, Vec<_>) = entries
            .filter(|(_, entry)| entry.group == group && entry.matches(words))
            .partition(|(_, entry)| entry.blocked.is_none());
        usable.into_iter().chain(blocked).map(|(at, _)| at)
    }
}

impl FossilMix {
    fn of(bench: &CraftingBench, fossils: &[String]) -> Self {
        let engine = bench.game().engine();
        let method = poe1::Method::fossils(engine, bench.item(), fossils.to_vec());
        let Some(method) = method.map(Method::Poe1) else {
            return Self {
                method: None,
                cost_text: String::new(),
                blocked: Some(NotUsable::Unknown),
            };
        };
        Self {
            cost_text: bench.game().cost_text(&engine.cost(&method)),
            blocked: engine
                .steps(bench.item(), &method, bench.assumptions())
                .err(),
            method: Some(method),
        }
    }
}

/// The omens that can change a method of `rows`, in the order of the data.
fn possible_omens(bench: &CraftingBench, rows: &[MethodRow]) -> Vec<Omen> {
    let engine = bench.game().engine();
    let mut omens: Vec<Omen> = Vec::new();
    for row in rows {
        let Method::Poe2(method) = &row.info.method else {
            continue;
        };
        for def in poe2::Method::possible_omens(method, engine) {
            let known = omens
                .iter_mut()
                .find(|omen| omen.def.base_id == def.base_id);
            if let Some(omen) = known {
                omen.groups.insert(row.info.group);
            } else {
                omens.push(Omen {
                    def: def.clone(),
                    groups: BTreeSet::from([row.info.group]),
                });
            }
        }
    }
    omens
}
