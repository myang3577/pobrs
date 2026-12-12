//! Names of the effects of a calculation, which the Calcs tab lists (`Calcs.lua` in `CALCS` mode).

use std::collections::{BTreeMap, BTreeSet};

use crate::mod_db::{EvalConfig, Mod, ModStore, ModType};

/// Names of the effects of a calculation, which the Calcs tab lists (`Calcs.lua` in `CALCS`
/// mode).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EffectNames {
    /// Buffs on the actor (`env.buffs`).
    pub buffs: BTreeSet<String>,
    /// Debuffs on the enemy with their stacks, which are zero for a debuff without stacks
    /// (`env.debuffs`).
    pub debuffs: BTreeMap<String, f64>,
    /// Curses on the enemy, in slot order (`env.curseSlots`).
    pub curses: Vec<String>,
}

impl EffectNames {
    /// The buffs in name order (`BuffList`).
    #[must_use]
    pub fn buff_list(&self) -> String {
        self.buffs
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The debuffs in name order with their stacks, then the curses (`CurseList`).
    #[must_use]
    pub fn curse_list(&self) -> String {
        let debuffs = self.debuffs.iter().map(|(name, &stacks)| {
            if stacks > 0.0 {
                let plural = if stacks > 1.0 { "s" } else { "" };
                format!("{name} ({stacks} stack{plural})")
            } else {
                name.clone()
            }
        });
        debuffs
            .chain(self.curses.iter().cloned())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Charges and other counts that the combat list shows when they are above zero, in upstream
/// order. Inspiration comes after the charges, and the counts that `PlayerCombat::used` reads
/// after the others. A count that a game does not have is never above zero.
const PLAYER_COMBAT_COUNTS: [Labels; 2] = [
    &[
        ("PowerCharges", "Power Charges"),
        ("AbsorptionCharges", "Absorption Charges"),
        ("FrenzyCharges", "Frenzy Charges"),
        ("AfflictionCharges", "Affliction Charges"),
        ("EnduranceCharges", "Endurance Charges"),
        ("BrutalCharges", "Brutal Charges"),
        ("BrineCharges", "Brine Charges"),
        ("SiphoningCharges", "Siphoning Charges"),
        ("ChallengerCharges", "Challenger Charges"),
        ("BlitzCharges", "Blitz Charges"),
    ],
    &[
        ("GhostShrouds", "Ghost Shrouds"),
        ("CrabBarriers", "Crab Barriers"),
    ],
];

/// Counts that the combat list shows when a modifier reads their multiplier: the multiplier, the
/// output, and the name. The first comes after the charges, the others after the other
/// counts.
const USED_COUNTS: [(&str, &str, &str); 4] = [
    (
        "InspirationCharge",
        "InspirationCharges",
        "Inspiration Charges",
    ),
    ("BloodCharge", "BloodCharges", "Blood Charges"),
    ("SpiritCharge", "SpiritCharges", "Spirit Charges"),
    ("SpiritInfusion", "SpiritInfusions", "Spirit Infusions"),
];

/// Outputs or flags with their names in a list.
type Labels = &'static [(&'static str, &'static str)];

/// Flags of the player that the combat list shows before the shrines, in upstream order.
const PLAYER_FLAGS: Labels = &[
    ("Fortify", "Fortify"),
    ("Onslaught", "Onslaught"),
    ("UnholyMight", "Unholy Might"),
    ("ChaoticMight", "Chaotic Might"),
    ("Tailwind", "Tailwind"),
    ("Adrenaline", "Adrenaline"),
    ("AlchemistsGenius", "Alchemist's Genius"),
    ("HerEmbrace", "Her Embrace"),
];

/// Charges and flags of a minion that its combat list shows, in upstream order.
const MINION_COMBAT_COUNTS: (Labels, Labels) = (
    &[
        ("PowerCharges", "Power Charges"),
        ("FrenzyCharges", "Frenzy Charges"),
        ("EnduranceCharges", "Endurance Charges"),
    ],
    &[
        ("Fortify", "Fortify"),
        ("Onslaught", "Onslaught"),
        ("UnholyMight", "Unholy Might"),
        ("ChaoticMight", "Chaotic Might"),
        ("Tailwind", "Tailwind"),
        ("DiamondShrine", "Diamond Shrine"),
        ("MassiveShrine", "Massive Shrine"),
    ],
);

/// What the combat list of the player reads.
pub struct PlayerCombat<'a> {
    /// The value of an output.
    pub stat: &'a dyn Fn(&str) -> f64,
    /// The multipliers that a modifier of the player reads (`multipliersUsed`).
    pub used: &'a [&'a str],
    /// Entries after the counts and before the flags, such as `Cruelty`.
    pub skill: Vec<String>,
    /// The names of the flags that the player has.
    pub flags: Vec<String>,
}

impl PlayerCombat<'_> {
    /// The multipliers whose counts the list can show.
    #[must_use]
    pub fn multipliers() -> Vec<&'static str> {
        USED_COUNTS
            .iter()
            .map(|(multiplier, _, _)| *multiplier)
            .collect()
    }

    /// The combat list (`CombatList`).
    #[must_use]
    pub fn list(self) -> String {
        let used = |&(multiplier, stat, name): &(&str, &str, &str)| {
            self.used
                .contains(&multiplier)
                .then(|| whole_entry((self.stat)(stat), name))
        };
        let counts = |list: &[(&str, &str)]| {
            list.iter()
                .filter_map(|(stat, name)| count_entry((self.stat)(stat), name))
                .collect::<Vec<_>>()
        };
        let [charges, others] = PLAYER_COMBAT_COUNTS;
        let (inspiration, rest) = USED_COUNTS.split_at(1);
        let mut combat = counts(charges);
        combat.extend(inspiration.iter().filter_map(used));
        combat.extend(counts(others));
        combat.extend(rest.iter().filter_map(used));
        combat.extend(self.skill);
        combat.extend(self.flags);
        combat.join(", ")
    }
}

/// Flags that upstream gives each actor as `FLAG` modifiers with the condition of the same name
/// (`calcs.initModDB` in `CalcSetup.lua`).
#[derive(Debug, Clone, Copy)]
pub struct ConditionFlags<'a> {
    /// Names of the flags.
    pub names: &'a [&'a str],
    /// Whether a lesser shrine also needs the condition of its shrine to be false (`PoE` 1).
    pub lesser_needs_shrine_off: bool,
}

impl ConditionFlags<'_> {
    /// Whether `db` has the flag `name`, from a modifier or from its condition.
    #[must_use]
    pub fn has(&self, db: &dyn ModStore, name: &str) -> bool {
        let cfg = EvalConfig::default();
        if db.flag(&[name], &cfg) {
            return true;
        }
        let shrine_on = name
            .strip_prefix("Lesser")
            .is_some_and(|shrine| self.lesser_needs_shrine_off && db.get_condition(shrine, &cfg));
        self.names.contains(&name) && db.get_condition(name, &cfg) && !shrine_on
    }

    /// The labels of the flags of the player that `db` has: the common flags, the `shrines` of
    /// the game, then Elusive.
    #[must_use]
    pub fn player_labels(&self, db: &dyn ModStore, shrines: &[(&str, &str)]) -> Vec<String> {
        let mut labels = self.labels(db, PLAYER_FLAGS);
        labels.extend(self.labels(db, shrines));
        labels.extend(self.labels(db, &[("Elusive", "Elusive")]));
        labels
    }

    /// The labels of the flags of `flags` that `db` has.
    #[must_use]
    fn labels(&self, db: &dyn ModStore, flags: &[(&str, &str)]) -> Vec<String> {
        flags
            .iter()
            .filter(|(flag, _)| self.has(db, flag))
            .map(|(_, label)| (*label).to_owned())
            .collect()
    }

    /// The combat list of a minion with the outputs `stat` and the modifiers `db`.
    #[must_use]
    pub fn minion_list(&self, stat: impl Fn(&str) -> f64, db: &dyn ModStore) -> String {
        let (counts, flags) = MINION_COMBAT_COUNTS;
        let counts = counts
            .iter()
            .filter_map(|(name, label)| count_entry(stat(name), label));
        counts
            .chain(self.labels(db, flags))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The stacks of the debuff `name`: the sum of its `Multiplier:<name>Stack` modifiers.
#[must_use]
pub fn stack_total(name: &str, mods: &[Mod]) -> f64 {
    let stack = format!("Multiplier:{name}Stack");
    mods.iter()
        .filter(|m| m.name == stack && m.mod_type == ModType::Base)
        .filter_map(|m| m.value.as_number())
        .sum()
}

/// An entry of the combat list for a count above zero, such as `3 Power Charges` (`%d`).
#[must_use]
fn count_entry(count: f64, name: &str) -> Option<String> {
    (count > 0.0).then(|| whole_entry(count, name))
}

/// An entry of the combat list for any count (`%d`).
fn whole_entry(count: f64, name: &str) -> String {
    format!("{} {name}", count.trunc())
}
