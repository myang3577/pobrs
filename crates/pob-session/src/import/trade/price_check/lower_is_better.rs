//! The mods for which a lower value is better.

use super::super::matching::StatMatch;

/// Parts of the trade stats that are bad for the player when their value is high.
const COSTS: [&str; 15] = [
    "increased attribute requirements",
    "increased charges per use",
    "increased mana cost of",
    "to total mana cost",
    "skills cost #",
    "damage taken from attack hits",
    "damage taken from hits",
    "increased damage taken",
    "increased elemental damage taken",
    "increased fire damage taken",
    "increased physical damage taken",
    "increased movement speed penalty",
    "increased slowing potency of debuffs on you",
    "increased effect of curses on you",
    "increased effect of non-damaging ailments on you",
];

/// Parts of the trade stats of the bad effects on the player, which are good when `reduced`.
const EFFECTS_ON_YOU: [&str; 7] = [
    "bleed duration on you",
    "poison duration on you",
    "duration of bleeding on you",
    "duration of ailments on you",
    "effect of chill and shock on you",
    "effect of freeze on you",
    "effect of shock on you",
];

/// Whether an item with a lower value of the mod in its own text is better.
pub(super) fn lower_is_better(found: &StatMatch) -> bool {
    let has = |parts: &[&str]| parts.iter().any(|part| found.pattern.contains(part));
    let is_cost = has(&COSTS) || (has(&EFFECTS_ON_YOU) && !found.pattern.contains("reduced"));
    // The text of an inverted mod has the opposite word of the trade stat.
    is_cost != found.invert
}

#[cfg(test)]
mod tests {
    use super::{StatMatch, lower_is_better};

    #[test]
    fn a_cost_is_better_when_it_is_low() {
        for (pattern, invert, expected) in [
            ("#% increased attribute requirements", false, true),
            ("#% increased attribute requirements", true, false),
            ("#% increased movement speed", false, false),
            ("#% increased movement speed", true, true),
            ("#% increased bleed duration on you", false, true),
            ("#% reduced freeze duration on you", false, false),
            ("#% reduced freeze duration on you", true, true),
        ] {
            let found = StatMatch {
                ids: Vec::new(),
                pattern: pattern.to_owned(),
                value: Some(10.0),
                invert,
                option: None,
            };
            assert_eq!(lower_is_better(&found), expected, "{pattern} {invert}");
        }
    }
}
