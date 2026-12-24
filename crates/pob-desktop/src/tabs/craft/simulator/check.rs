//! What an item must be: the goal of a plan, or the condition of a step. The user edits it as a
//! list of modifiers and states, and the engine reads it as one [`Condition`].

use pob_craft::item::Rarity;
use pob_craft::plan::{Cmp, Condition};
use pob_craft::pool::AffixId;
use pob_craft::target::{Requirement, Target};
use pob_session::crafting::CraftingGame;

/// The counts that the user can choose for a state.
pub(super) const COUNTS: [(Cmp, u8); 10] = [
    (Cmp::Equal, 0),
    (Cmp::AtLeast, 1),
    (Cmp::AtLeast, 2),
    (Cmp::AtLeast, 3),
    (Cmp::Equal, 1),
    (Cmp::Equal, 2),
    (Cmp::Equal, 3),
    (Cmp::AtMost, 1),
    (Cmp::AtMost, 2),
    (Cmp::AtMost, 3),
];

/// The rarities that the user can choose.
pub(super) const RARITIES: [Rarity; 3] = [Rarity::Normal, Rarity::Magic, Rarity::Rare];

/// The modifiers and the states that an item must have. All of them must hold.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Check {
    target: Target,
    states: Vec<Condition>,
}

/// The tiers of a modifier that the item must not have.
pub(super) struct Unwanted(Vec<AffixId>);

impl Unwanted {
    pub(super) fn affixes(&self) -> &[AffixId] {
        &self.0
    }
}

impl Check {
    /// Reads a condition that [`Self::condition`] made.
    pub(super) fn of(condition: Condition) -> Self {
        let parts = match condition {
            Condition::All(parts) => parts,
            other => vec![other],
        };
        let mut check = Self::default();
        for part in parts {
            match part {
                Condition::Has(target) => check.target = target,
                state => check.states.push(state),
            }
        }
        check
    }

    /// The condition for the engine.
    pub(super) fn condition(&self) -> Condition {
        let target = (self.target != Target::default()).then(|| self.target.clone());
        let target = target.map(Condition::Has).into_iter();
        Condition::All(target.chain(self.states.iter().cloned()).collect())
    }

    /// Whether every item meets it.
    pub(super) fn is_empty(&self) -> bool {
        self.target.required.is_empty() && self.target.blocked.is_empty() && self.states.is_empty()
    }

    /// The wanted modifiers.
    pub(super) fn wanted(&self) -> &[Requirement] {
        &self.target.required
    }

    /// The states.
    pub(super) fn states(&self) -> &[Condition] {
        &self.states
    }

    /// How many of the wanted modifiers the item needs.
    pub(super) const fn needed(&self) -> usize {
        self.target.min_required
    }

    /// Sets how many of the wanted modifiers the item needs.
    pub(super) fn set_needed(&mut self, count: usize) {
        self.target.min_required = count.clamp(1, self.target.required.len().max(1));
    }

    /// Adds a wanted modifier. An item that needed all of them still needs all.
    pub(super) fn add_wanted(&mut self, wanted: Requirement) {
        if self.target.required.contains(&wanted) {
            return;
        }
        let all = self.target.min_required == self.target.required.len();
        self.target.required.push(wanted);
        if all {
            self.target.min_required = self.target.required.len();
        }
    }

    pub(super) fn remove_wanted(&mut self, at: usize) {
        if at < self.target.required.len() {
            self.target.required.remove(at);
            self.target.min_required = self.target.min_required.min(self.target.required.len());
        }
    }

    /// Adds a modifier that the item must not have.
    pub(super) fn add_unwanted(&mut self, unwanted: Requirement) {
        for affix in unwanted.0 {
            if !self.target.blocked.contains(&affix) {
                self.target.blocked.push(affix);
            }
        }
    }

    /// The modifiers that the item must not have. The tiers of a modifier are one entry.
    pub(super) fn unwanted(&self, game: &CraftingGame) -> Vec<Unwanted> {
        let mut groups: Vec<(String, Vec<AffixId>)> = Vec::new();
        for &affix in &self.target.blocked {
            let text = game.tier_group_text(affix);
            match groups.iter_mut().find(|(own, _)| *own == text) {
                Some((_, affixes)) => affixes.push(affix),
                None => groups.push((text, vec![affix])),
            }
        }
        let groups = groups.into_iter();
        groups.map(|(_, affixes)| Unwanted(affixes)).collect()
    }

    pub(super) fn remove_unwanted(&mut self, unwanted: &Unwanted) {
        self.target
            .blocked
            .retain(|affix| !unwanted.0.contains(affix));
    }

    pub(super) fn add_state(&mut self, state: Condition) {
        self.states.push(state);
    }

    pub(super) fn set_state(&mut self, at: usize, state: Condition) {
        if let Some(own) = self.states.get_mut(at) {
            *own = state;
        }
    }

    pub(super) fn remove_state(&mut self, at: usize) {
        if at < self.states.len() {
            self.states.remove(at);
        }
    }
}

/// The text of the lowest accepted tier of a modifier. The tiers have the highest one first
/// ([`pob_session::crafting::calculator::TargetGroup::requirement`]).
pub(super) fn lowest_text(game: &CraftingGame, affixes: &[AffixId]) -> String {
    affixes.last().map_or_else(
        || "A modifier that the game data no longer has".to_owned(),
        |&affix| game.affix_text(affix),
    )
}

/// The text of a count: `at least 2`.
pub(super) fn count_text(cmp: Cmp, count: u8) -> String {
    match cmp {
        Cmp::Equal if count == 0 => "none".to_owned(),
        Cmp::Equal => format!("exactly {count}"),
        Cmp::AtLeast => format!("at least {count}"),
        Cmp::AtMost => format!("at most {count}"),
    }
}

/// The subject of a state and its value: `Open prefixes`, `at least 1`.
pub(super) fn state_text(state: &Condition) -> (&'static str, String) {
    match *state {
        Condition::Rarity(rarity) => ("Rarity", rarity_text(rarity).to_owned()),
        Condition::OpenPrefixes(cmp, count) => ("Open prefixes", count_text(cmp, count)),
        Condition::OpenSuffixes(cmp, count) => ("Open suffixes", count_text(cmp, count)),
        Condition::Mods(cmp, count) => ("Modifiers", count_text(cmp, count)),
        Condition::Has(_) | Condition::All(_) | Condition::Any(_) | Condition::Not(_) => {
            ("Another condition", String::new())
        }
    }
}

/// The name of a rarity.
pub(super) const fn rarity_text(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Normal => "Normal",
        Rarity::Magic => "Magic",
        Rarity::Rare => "Rare",
    }
}

/// The values that the user can choose for the subject of `state`.
pub(super) fn state_choices(state: &Condition) -> Vec<Condition> {
    let counts = |of: fn(Cmp, u8) -> Condition| COUNTS.map(|(cmp, count)| of(cmp, count)).to_vec();
    match state {
        Condition::Rarity(_) => RARITIES.map(Condition::Rarity).to_vec(),
        Condition::OpenPrefixes(..) => counts(Condition::OpenPrefixes),
        Condition::OpenSuffixes(..) => counts(Condition::OpenSuffixes),
        Condition::Mods(..) => counts(Condition::Mods),
        Condition::Has(_) | Condition::All(_) | Condition::Any(_) | Condition::Not(_) => Vec::new(),
    }
}
