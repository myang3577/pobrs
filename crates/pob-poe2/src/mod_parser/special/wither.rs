//! Lines that let the player inflict Withered (`ModParser.lua:3266-3267` and `:4440-4447`).

use pob_core::mod_db::Mod;

use super::super::ParseResult;
use super::extra::parsed;

/// Wordings with each number replaced by `#`.
const WORDINGS: [&str; 8] = [
    "every second, inflict withered on nearby enemies for # seconds",
    "unwithered enemies are withered for # seconds when they enter your presence",
    "#% chance to inflict withered for # seconds on hit",
    "#% chance to inflict withered for # seconds on hit with this weapon",
    "#% chance to inflict withered for two seconds on hit if there are # or fewer withered debuffs on enemy",
    "inflict withered for # seconds on hit with this weapon",
    "melee weapon hits inflict # withered debuffs for # seconds",
    "minions have #% chance to inflict withered on hit",
];

pub(super) fn parse_wither(lower: &str) -> Option<ParseResult> {
    if !lower.contains("wither") {
        return None;
    }
    let mut wording = String::with_capacity(lower.len());
    for c in lower.chars() {
        if !c.is_ascii_digit() {
            wording.push(c);
        } else if !wording.ends_with('#') {
            wording.push('#');
        }
    }
    WORDINGS
        .contains(&wording.as_str())
        .then(|| parsed(vec![Mod::flag("Condition:CanWither")]))
}

#[cfg(test)]
mod tests {
    use super::parse_wither;

    #[test]
    fn only_wordings_that_inflict_withered_parse() {
        for line in [
            "25% chance to inflict withered for 4 seconds on hit",
            "melee weapon hits inflict 10 withered debuffs for 2 seconds",
        ] {
            let mods = parse_wither(line).map(|result| result.mods);
            let names = mods.iter().flatten().map(|m| m.name.as_str());
            assert!(names.eq(["Condition:CanWither"]), "{line}");
        }
        assert!(parse_wither("20% increased effect of withered").is_none());
    }
}
