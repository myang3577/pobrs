//! What the user wants on the item: wanted modifiers with a lowest tier, how many of them the item
//! needs, and unwanted modifiers.

use pob_craft::pool::Slot;
use pob_craft::target::{Requirement, Target};
use pob_session::crafting::calculator::TargetGroup;

/// A modifier of the goal. It has texts and not positions, because the list of modifiers changes
/// with the base, the item level, and the influences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GoalMod {
    /// Its side, or `None` for an implicit modifier.
    pub(super) slot: Option<Slot>,
    /// The lines with `#` in place of the numbers.
    pub(super) text: String,
    /// The lines of the lowest tier that counts.
    pub(super) lowest: Vec<String>,
}

impl GoalMod {
    pub(super) fn new(group: &TargetGroup, lowest: usize) -> Option<Self> {
        Some(Self {
            slot: group.slot,
            text: group.text.clone(),
            lowest: group.tiers.get(lowest)?.lines.clone(),
        })
    }

    fn is_same_mod(&self, other: &Self) -> bool {
        (self.slot, &self.text) == (other.slot, &other.text)
    }

    /// Its group in `groups` and the position of its lowest tier. `None` when no method can put
    /// this tier on the item.
    pub(super) fn find<'a>(&self, groups: &'a [TargetGroup]) -> Option<(&'a TargetGroup, usize)> {
        groups
            .iter()
            .filter(|group| (group.slot, &group.text) == (self.slot, &self.text))
            .find_map(|group| {
                let mut tiers = group.tiers.iter();
                let lowest = tiers.position(|tier| tier.lines == self.lowest)?;
                Some((group, lowest))
            })
    }

    fn requirement(&self, groups: &[TargetGroup]) -> Requirement {
        self.find(groups)
            .map_or_default(|(group, lowest)| group.requirement(lowest))
    }
}

/// The two lists of a [`Goal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Wanted,
    Unwanted,
}

/// The goal of a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Goal {
    wanted: Vec<GoalMod>,
    unwanted: Vec<GoalMod>,
    /// How many wanted modifiers the item needs. `None` needs all.
    needed: Option<usize>,
}

impl Goal {
    pub(super) const fn mods(&self, side: Side) -> &Vec<GoalMod> {
        match side {
            Side::Wanted => &self.wanted,
            Side::Unwanted => &self.unwanted,
        }
    }

    const fn mods_mut(&mut self, side: Side) -> &mut Vec<GoalMod> {
        match side {
            Side::Wanted => &mut self.wanted,
            Side::Unwanted => &mut self.unwanted,
        }
    }

    /// Whether the user asked for nothing.
    pub(super) const fn is_empty(&self) -> bool {
        self.wanted.is_empty() && self.unwanted.is_empty()
    }

    /// Adds a modifier to the list `side`, or changes its lowest tier there. It leaves the other
    /// list.
    pub(super) fn set(&mut self, side: Side, new: GoalMod) {
        let other = match side {
            Side::Wanted => Side::Unwanted,
            Side::Unwanted => Side::Wanted,
        };
        self.mods_mut(other).retain(|own| !own.is_same_mod(&new));
        let mods = self.mods_mut(side);
        match mods.iter_mut().find(|own| own.is_same_mod(&new)) {
            Some(own) => *own = new,
            None => mods.push(new),
        }
        self.set_needed(self.needed());
    }

    /// Takes the modifier at `at` out of the list `side`.
    pub(super) fn remove(&mut self, side: Side, at: usize) {
        let mods = self.mods_mut(side);
        if at < mods.len() {
            mods.remove(at);
        }
        self.set_needed(self.needed());
    }

    /// How many wanted modifiers the item needs.
    pub(super) fn needed(&self) -> usize {
        let all = self.wanted.len();
        self.needed
            .map_or(all, |needed| needed.clamp(1, all.max(1)))
    }

    /// Needs `needed` of the wanted modifiers. The number of all of them stays "all" when the user
    /// adds one.
    pub(super) fn set_needed(&mut self, needed: usize) {
        self.needed = (needed < self.wanted.len()).then_some(needed);
    }

    /// The target for the calculator with the modifiers of `groups`.
    pub(super) fn target(&self, groups: &[TargetGroup]) -> Target {
        let requirements = |mods: &[GoalMod]| -> Vec<Requirement> {
            mods.iter().map(|own| own.requirement(groups)).collect()
        };
        Target {
            required: requirements(&self.wanted),
            min_required: self.needed(),
            blocked: requirements(&self.unwanted)
                .into_iter()
                .flat_map(|need| need.0)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_session::crafting::calculator::TargetTier;

    use super::{Goal, GoalMod, Side, Slot, TargetGroup};

    fn group(text: &str, values: &[&str]) -> TargetGroup {
        let tier = |value: &&str| TargetTier {
            lines: vec![text.replace('#', value)],
            level: 1,
            affixes: Vec::new(),
        };
        TargetGroup {
            slot: Some(Slot::Prefix),
            text: text.to_owned(),
            tiers: values.iter().map(tier).collect(),
        }
    }

    fn add(goal: &mut Goal, side: Side, group: &TargetGroup, lowest: usize) {
        if let Some(new) = GoalMod::new(group, lowest) {
            goal.set(side, new);
        }
    }

    #[test]
    fn needs_all_modifiers_until_the_user_chooses_fewer() {
        let mut goal = Goal::default();
        let groups = ["# life", "# mana", "# armour"].map(|text| group(text, &["9"]));
        add(&mut goal, Side::Wanted, &groups[0], 0);
        add(&mut goal, Side::Wanted, &groups[1], 0);
        assert_eq!(goal.needed(), 2);
        add(&mut goal, Side::Wanted, &groups[2], 0);
        assert_eq!(goal.needed(), 3);
        goal.set_needed(1);
        assert_eq!(goal.target(&groups).min_required, 1);
        goal.remove(Side::Wanted, 0);
        assert_eq!(goal.needed(), 1);
        goal.remove(Side::Wanted, 0);
        goal.remove(Side::Wanted, 0);
        assert_eq!(goal.needed(), 0);
        assert!(goal.is_empty());
    }

    #[test]
    fn a_modifier_is_in_one_list_with_one_lowest_tier() {
        let mut goal = Goal::default();
        let life = group("# life", &["9", "5", "1"]);
        add(&mut goal, Side::Wanted, &life, 0);
        add(&mut goal, Side::Wanted, &life, 1);
        assert_eq!(goal.mods(Side::Wanted).len(), 1);
        assert_eq!(goal.mods(Side::Wanted)[0].lowest, ["5 life"]);
        add(&mut goal, Side::Unwanted, &life, 2);
        assert_eq!(goal.mods(Side::Wanted).as_slice(), []);
        assert_eq!(goal.mods(Side::Unwanted).len(), 1);
    }

    #[test]
    fn finds_the_lowest_tier_again_when_the_item_has_more_tiers() {
        let old = group("# life", &["5", "1"]);
        let new = group("# life", &["9", "5", "1"]);
        let own = GoalMod::new(&old, 0);
        let at = |group: &TargetGroup| {
            let groups = std::slice::from_ref(group);
            own.as_ref()?.find(groups).map(|(_, tier)| tier)
        };
        assert_eq!(at(&old), Some(0));
        assert_eq!(at(&new), Some(1));
        assert_eq!(at(&group("# life", &["1"])), None);
    }
}
