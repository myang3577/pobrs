//! What the bench page shows.

use pob_build::crafted_mod_lines;
use pob_craft::item::{CraftItem, ItemMod, ModKind};
use pob_craft::method::{Cost, Method, MethodInfo};
use pob_craft::odds::Basis;
use pob_craft::pool::{AffixId, Slot};

use super::state::State;
use super::{Action, CraftingBench, DIVINE_ORB, Row};
use crate::crafting::pool::BaseTiers;
use crate::crafting::{CraftingGame, EstimateReason};

/// A modifier of the item.
#[derive(Debug, Clone, PartialEq)]
pub struct ModRow {
    /// Its side.
    pub slot: Slot,
    /// The modifier, or `None` before it is revealed.
    pub affix: Option<AffixId>,
    /// How it came to the item, or `None` before it is revealed.
    pub kind: Option<ModKind>,
    /// Whether no method can change it.
    pub fractured: bool,
    /// Client name, such as `Vigorous`.
    pub name: String,
    /// The lines with their values.
    pub lines: Vec<String>,
    /// The lines with the ranges of their values.
    pub ranges: Vec<String>,
    /// The position of each value in its range, from 0 to 1 ([`CraftingBench::set_roll`]).
    pub rolls: Vec<f64>,
    /// Its tier and the number of tiers. `None` when the base does not roll it.
    pub tier: Option<(usize, usize)>,
    /// Required item level.
    pub level: u16,
}

/// The modifiers that a reveal shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceView {
    /// The modifiers, in the order of [`CraftingBench::reveal`].
    pub options: Vec<ChoiceOption>,
    /// How often the player can still replace them.
    pub rerolls: u8,
}

/// One modifier of a reveal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceOption {
    /// The modifier.
    pub affix: AffixId,
    /// Its side.
    pub slot: Option<Slot>,
    /// Client name.
    pub name: String,
    /// The lines with the ranges of their values.
    pub lines: Vec<String>,
}

/// A method for the item.
#[derive(Debug, Clone, PartialEq)]
pub struct MethodRow {
    /// The method, its group, its art, and why the item cannot take it.
    pub info: MethodInfo,
    /// The name to show, without the omens of the method.
    pub name: String,
    /// What one use costs.
    pub cost: Vec<Cost>,
    /// Why its random result is an estimate. Empty when the item cannot take it.
    pub reasons: Vec<EstimateReason>,
}

/// What an action changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    /// Lines of new modifiers.
    pub added: Vec<String>,
    /// Lines of removed modifiers.
    pub removed: Vec<String>,
    /// Other changes, such as a new rarity.
    pub notes: Vec<String>,
}

/// An action of the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    /// The name of the method or edit.
    pub name: String,
    /// `BaseItemTypes.Id` of the item whose art stands for it.
    pub art: Option<String>,
    /// What it changed.
    pub change: Change,
    /// What it cost.
    pub cost: Vec<Cost>,
    /// Whether it is undone.
    pub undone: bool,
}

impl CraftingBench {
    /// The modifiers of the item, in the order of the positions that the edits take.
    #[must_use]
    pub fn mods(&self) -> Vec<ModRow> {
        let state = self.state();
        let tiers = BaseTiers::of(&self.game, &state.item);
        state
            .item
            .mods
            .iter()
            .zip(&state.rolls)
            .map(|(item_mod, rolls)| self.mod_row(*item_mod, rolls, &tiers))
            .collect()
    }

    fn mod_row(&self, item_mod: ItemMod, rolls: &[f64], tiers: &BaseTiers) -> ModRow {
        let ItemMod::Known {
            affix,
            slot,
            kind,
            fractured,
        } = item_mod
        else {
            return ModRow {
                slot: item_mod.slot(),
                affix: None,
                kind: None,
                fractured: false,
                name: String::new(),
                lines: vec!["Unrevealed Modifier".to_owned()],
                ranges: Vec::new(),
                rolls: Vec::new(),
                tier: None,
                level: 0,
            };
        };
        ModRow {
            slot,
            affix: Some(affix),
            kind: Some(kind),
            fractured,
            name: self.game.affix_def(affix).affix_name.clone(),
            lines: crafted_mod_lines(self.game.game_data(), affix, rolls),
            ranges: self.game.affix_lines(affix).to_vec(),
            rolls: rolls.to_vec(),
            tier: tiers.get(affix),
            level: self.game.engine().affix(affix).level,
        }
    }

    /// The modifiers that the player must choose from now.
    #[must_use]
    pub fn choice(&self) -> Option<ChoiceView> {
        let choice = self.state().choice.as_ref()?;
        let option = |&affix: &AffixId| ChoiceOption {
            affix,
            slot: self.game.engine().affix(affix).slot(),
            name: self.game.affix_def(affix).affix_name.clone(),
            lines: self.game.affix_lines(affix).to_vec(),
        };
        Some(ChoiceView {
            options: choice.options.iter().map(option).collect(),
            rerolls: choice.rerolls,
        })
    }

    /// Every method for the class of the item. A `PoE` 2 method has the omens of `omens` that can
    /// change it ([`pob_craft::poe2::Method::possible_omens`]). It does not list the Divine Orb
    /// ([`CraftingBench::reroll_values`]), and it lists fossils alone: join them with
    /// [`pob_craft::poe1::Method::fossils`]. It reads the steps of each method, so call it on a
    /// background thread.
    #[must_use]
    pub fn methods(&self, omens: &[String]) -> Vec<MethodRow> {
        let methods = self.game.engine().methods(self.item()).into_iter();
        methods.map(|info| self.method_row(info, omens)).collect()
    }

    fn method_row(&self, mut info: MethodInfo, omens: &[String]) -> MethodRow {
        let engine = self.game.engine();
        let name = self.game.method_name(&info.method).unwrap_or_default();
        if let Method::Poe2(method) = info.method {
            info.method = Method::Poe2(method.with_omens(engine, omens));
        }
        let steps = engine.steps(self.item(), &info.method, &self.assumptions);
        info.blocked = steps.as_ref().err().copied();
        MethodRow {
            name,
            cost: engine.cost(&info.method),
            reasons: steps.map_or_else(
                |_| Vec::new(),
                |steps| EstimateReason::of(&self.game, &steps, Basis::Exact),
            ),
            info,
        }
    }

    /// The history, the oldest action first.
    #[must_use]
    pub fn history(&self) -> Vec<HistoryRow> {
        let before = std::iter::once(&self.first).chain(self.rows.iter().map(|row| &row.state));
        self.rows
            .iter()
            .zip(before)
            .enumerate()
            .map(|(at, (row, before))| {
                let cost = self.cost_of(&row.action);
                HistoryRow {
                    name: self.action_name(&row.action),
                    art: cost.first().map(|line| line.base_id.clone()),
                    change: change(&self.game, before, &row.state),
                    cost,
                    undone: at >= self.done,
                }
            })
            .collect()
    }

    /// The methods since the last edit of the item, also those that are undone, and the number of
    /// rows before them ([`CraftingBench::go_to`]).
    #[must_use]
    pub fn last_methods(&self) -> (usize, Vec<Method>) {
        let edit = |row: &Row| matches!(row.action, Action::Edit(_));
        let first = self.rows.iter().rposition(edit).map_or(0, |last| last + 1);
        let methods = self.rows[first..].iter();
        let methods = methods.filter_map(|row| match &row.action {
            Action::Method(method) => Some(method.clone()),
            Action::Edit(_) | Action::Reveal(_) | Action::RerollChoice | Action::NewValues => None,
        });
        (first, methods.collect())
    }

    fn action_name(&self, action: &Action) -> String {
        match action {
            Action::Edit(edit) => edit.text().to_owned(),
            Action::Method(method) => self.game.method_name(method).unwrap_or_default(),
            Action::Reveal(_) => "Reveal".to_owned(),
            Action::RerollChoice => "Reroll options".to_owned(),
            Action::NewValues => self.game.item_name(DIVINE_ORB).to_owned(),
        }
    }
}

/// The lines of each modifier of `state`, with the kind when it is fractured.
fn mod_texts(game: &CraftingGame, state: &State) -> Vec<(Option<AffixId>, bool, String)> {
    let mods = state.item.mods.iter().zip(&state.rolls);
    mods.map(|(item_mod, rolls)| {
        let text = item_mod.affix().map_or_else(
            || "Unrevealed Modifier".to_owned(),
            |affix| crafted_mod_lines(game.game_data(), affix, rolls).join(", "),
        );
        (item_mod.affix(), item_mod.is_fractured(), text)
    })
    .collect()
}

fn change(game: &CraftingGame, before: &State, after: &State) -> Change {
    let mut old = mod_texts(game, before);
    let mut change = Change::default();
    for (affix, fractured, text) in mod_texts(game, after) {
        let Some(at) = old.iter().position(|(own, ..)| *own == affix) else {
            change.added.push(text);
            continue;
        };
        let (_, was_fractured, old_text) = old.remove(at);
        if fractured != was_fractured {
            let word = if fractured {
                "Fractured"
            } else {
                "Not fractured"
            };
            change.notes.push(format!("{word}: {text}"));
        } else if old_text != text {
            change.notes.push(format!("{old_text} → {text}"));
        }
    }
    change.removed = old.into_iter().map(|(.., text)| text).collect();
    change
        .notes
        .extend(item_notes(game, &before.item, &after.item));
    change
}

/// The changes of the item besides its prefixes and suffixes.
fn item_notes(game: &CraftingGame, before: &CraftItem, after: &CraftItem) -> Vec<String> {
    let mut notes = Vec::new();
    if before.base != after.base {
        notes.push(game.base_name(after).to_owned());
    }
    if before.item_level != after.item_level {
        notes.push(format!("Item Level: {}", after.item_level));
    }
    if before.rarity != after.rarity {
        notes.push(format!("Rarity: {:?}", after.rarity));
    }
    for (from, to, sign) in [(before, after, '+'), (after, before, '-')] {
        let new = |influence: &&_| !from.influences.contains(influence);
        let influences = to.influences.iter().filter(new);
        notes.extend(influences.map(|influence| format!("{sign}{} Item", influence.name())));
        let new = |affix: &&AffixId| !from.implicits.contains(affix);
        let implicits = to.implicits.iter().filter(new);
        notes
            .extend(implicits.map(|&affix| format!("{sign}{} (implicit)", game.affix_text(affix))));
    }
    if after.corrupted && !before.corrupted {
        notes.push("Corrupted".to_owned());
    }
    notes
}
