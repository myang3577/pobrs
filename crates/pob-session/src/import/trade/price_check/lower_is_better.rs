//! The mods for which a lower value is better.
//!
//! The rule reads the text of the trade stat. A text such as `you take #% reduced extra damage`
//! has the words before the number, the direction, and the quantity.

use super::super::matching::StatMatch;

const UP: [&str; 3] = ["increased ", "more ", "faster"];
const DOWN: [&str; 3] = ["reduced ", "less ", "slower"];

/// The words that can be before `damage taken` when the damage hits the player.
const DAMAGE_TYPES: [&str; 10] = [
    "area",
    "attack",
    "chaos",
    "cold",
    "elemental",
    "fire",
    "lightning",
    "physical",
    "spell",
    "and",
];
/// The words that can be before `cost` or `reservation`.
const RESOURCES: [&str; 8] = [
    "to", "total", "base", "mana", "life", "rage", "energy", "shield",
];
const ATTRIBUTES: [&str; 6] = [
    "to",
    "attribute",
    "strength",
    "dexterity",
    "intelligence",
    "and",
];

/// The starts of the other quantities that are bad for the player when they are high.
const COSTS: [&str; 14] = [
    "additional enemies to be surrounded",
    "additional life loss",
    "armour break taken",
    "chance to lose",
    "charges per use",
    "charm charges used",
    "detonation time",
    "enemy stun threshold",
    "fishing pool consumption",
    "flask charges used",
    "mana burn rate",
    "movement speed penalty",
    "soul gain prevention duration",
    "souls per use",
];

/// The ends of the words before a number that the player loses or pays.
const LOSSES: [&str; 7] = [
    "lose ",
    "cost ",
    "cost an additional ",
    "cost equal to ",
    "deal you ",
    "dealing you ",
    "reserves ",
];

/// The effects on the player that are bad.
const BAD_EFFECTS: [&str; 10] = [
    "ailment", "bleed", "chill", "curse", "debuff", "freeze", "ignite", "poison", "shock", "stun",
];

/// Whether an item with a lower value of the mod in its own text is better.
pub(super) fn lower_is_better(found: &StatMatch) -> bool {
    // The text of an inverted mod has the opposite word of the trade stat.
    is_bad_when_high(&found.pattern) != found.invert
}

/// Whether a high value of the trade stat with the text `pattern` is bad for the player.
fn is_bad_when_high(pattern: &str) -> bool {
    let (before, quantity, is_up) = parts(pattern);
    let is_cost = is_cost(before, quantity)
        || is_up.is_some() && is_bad_effect(before, quantity)
        || is_of_enemies(before, quantity, is_up.is_some())
        || pattern.contains("recharge delay");
    is_cost != (is_up == Some(false))
}

/// The words before the number, the quantity, and whether the direction of the quantity is up.
/// `None` without a direction.
fn parts(pattern: &str) -> (&str, &str, Option<bool>) {
    let numbers = |mark: &'static str| {
        let found = pattern.match_indices(mark);
        found.map(move |(at, _)| (&pattern[..at], &pattern[at + mark.len()..]))
    };
    let directed = numbers("#% ").find_map(|(before, after)| {
        let after_word = |words: &[&str]| words.iter().find_map(|word| after.strip_prefix(word));
        let (quantity, is_up) = after_word(&UP)
            .map(|quantity| (quantity, true))
            .or_else(|| after_word(&DOWN).map(|quantity| (quantity, false)))?;
        // The number of `#% chance to take #% less damage` is the chance. A text such as
        // `from #% reduced to #% increased` has a range.
        let is_other = before.contains("% chance ") || quantity.starts_with("to ");
        (!is_other).then_some((before, quantity.trim_start(), Some(is_up)))
    });
    let first = || {
        let (before, after) = numbers("#").find(|(_, after)| !after.starts_with(" metre"))?;
        let quantity = after.strip_prefix('%').unwrap_or(after);
        Some((before, quantity.trim_start(), None))
    };
    directed.or_else(first).unwrap_or((pattern, "", None))
}

/// Whether `quantity` is something that the player pays, loses, or suffers.
fn is_cost(before: &str, quantity: &str) -> bool {
    let is_damage_taken = after_words(quantity, &DAMAGE_TYPES)
        .strip_prefix("damage taken")
        .is_some_and(|rest| !rest.starts_with(" to enemies"));
    let resource = after_words(quantity, &RESOURCES);
    let is_price = ["cost", "reservation"].iter().any(|word| {
        let rest = resource.strip_prefix(word);
        rest.is_some_and(|rest| !rest.starts_with(" efficiency"))
    });
    let takes =
        before.ends_with("take ") && !before.ends_with("can take ") && !before.contains("enemies");
    let is_hit = before.contains("hits against you")
        || quantity.contains("hits against you")
        || before.ends_with("hits have ") && quantity.contains("against you");
    let is_past_shield = (quantity.contains("damage taken bypasses")
        || quantity.contains("damage taken from hits bypasses"))
        && !quantity.contains("does not bypass");
    is_damage_taken
        || is_price
        || takes
        || is_hit
        || is_past_shield
        || after_words(quantity, &ATTRIBUTES).starts_with("requirement")
        || before.is_empty() && quantity.starts_with("chance to be ")
        || before.contains("you inflict") && before.ends_with("expires ")
        || quantity.ends_with("as extra life cost")
        || COSTS.iter().any(|cost| quantity.starts_with(cost))
        || LOSSES.iter().any(|loss| before.ends_with(loss))
}

/// Whether `quantity` is the strength or the duration of a bad effect on the player.
fn is_bad_effect(before: &str, quantity: &str) -> bool {
    let end = quantity.find(" on you").filter(|at| {
        let rest = &quantity[at + " on you".len()..];
        rest.is_empty() || rest.starts_with(' ')
    });
    let effect = end.map_or("", |end| &quantity[..end]);
    let has = |words: &[&str], text: &str| words.iter().any(|word| text.contains(word));
    has(&["duration", "effect", "magnitude", "potency"], effect)
        && (has(&BAD_EFFECTS, effect)
            || has(&BAD_EFFECTS, before)
            || before.starts_with("temporal chains"))
}

/// Whether the enemies get more of `quantity`, such as a resistance.
fn is_of_enemies(before: &str, quantity: &str, has_direction: bool) -> bool {
    let clause = before.rsplit(", ").next().unwrap_or(before);
    let is_theirs = clause.starts_with("enemies") || clause.starts_with("targets cursed by you");
    let is_stat = has_direction || quantity.starts_with("to ");
    let have = is_stat && (clause.ends_with("have ") || clause.ends_with("deal "));
    let gain = clause.ends_with("gain ") && quantity.contains("as extra");
    let hindered = has_direction && before.contains("hinder") && before.ends_with(" with ");
    (is_theirs && (have || gain) || hindered) && !quantity.contains(" them")
}

/// `text` without the `words` at its start.
fn after_words<'a>(text: &'a str, words: &[&str]) -> &'a str {
    let mut rest = text;
    while let Some((word, after)) = rest.split_once(' ')
        && words.contains(&word.trim_end_matches(','))
    {
        rest = after;
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::is_bad_when_high;

    #[test]
    fn the_words_of_a_trade_stat_tell_its_direction() {
        for pattern in [
            "#% increased attribute requirements",
            "# strength requirement",
            "#% increased duration of curses on you",
            "#% increased stun duration on you",
            "#% increased cost of skills",
            "#% increased reservation of skills",
            "# to total mana cost of skills",
            "# fire damage taken from hits",
            "#% increased damage taken",
            "you take #% increased extra damage from critical strikes",
            "#% reduced elemental resistances",
            "#% reduced attack and cast speed per frenzy charge",
            "lose # life per second",
            "enemies hindered by you have #% increased life regeneration rate",
            "enemies within # metres have #% to all resistances",
        ] {
            assert!(is_bad_when_high(pattern), "{pattern}");
        }
        for pattern in [
            "#% increased movement speed",
            "#% reduced freeze duration on you",
            "#% reduced mana cost of skills",
            "#% increased mana cost efficiency",
            "#% increased reservation efficiency of skills",
            "#% increased effect of arcane surge on you",
            "#% increased damage for each poison on you up to a maximum of #%",
            "consecrated ground created during effect applies #% increased damage taken to enemies",
            "#% of damage taken from hits is leeched as life",
            "#% of armour applies to fire, cold and lightning damage taken from hits",
            "#% of damage taken recouped as life",
            "#% chance to take #% less area damage from hits",
            "enemies hindered by you take #% increased chaos damage",
            "enemies within # metres are hindered, with #% reduced movement speed",
            "socketed gems are supported by level # less duration",
            "you take #% reduced extra damage from critical strikes",
        ] {
            assert!(!is_bad_when_high(pattern), "{pattern}");
        }
    }
}
