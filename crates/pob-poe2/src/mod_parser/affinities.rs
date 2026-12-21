//! Lines that grant an affinity (`grants (.+ affinity)` in `ModParser.lua`). The bonuses of an
//! affinity are game data, so only [`super::parse_item_line`] reads these lines.

use std::collections::BTreeMap;

use pob_data_gen::game_data::AffinityDef;

use super::tags::at_least;
use super::{ModParser, ParseResult, scan::squash};

/// Parses a line such as `Grants Lesser Agility Affinity`. Bonus `i` of the affinity needs `i`
/// equipped items with a modifier of the affinity's tag. A bonus line that does not parse fully
/// adds nothing.
///
/// Returns `None` when the line has another wording or names an affinity that `affinities` does
/// not have.
pub(super) fn parse_affinity(
    parser: &ModParser,
    line: &str,
    affinities: &BTreeMap<String, AffinityDef>,
) -> Option<ParseResult> {
    let line = squash(&line.to_lowercase());
    let name = line.strip_prefix("grants ")?;
    if !name.ends_with(" affinity") {
        return None;
    }
    let affinity = affinities.get(name)?;
    let var = format!("AffinityItem{}", affinity.tag);
    let mut mods = Vec::new();
    for (bonus, threshold) in affinity.lines.iter().zip(1_u32..) {
        let parsed = parser.parse_shared(bonus);
        if bonus.is_empty() || !parsed.is_complete() {
            continue;
        }
        mods.extend(parsed.mods.iter().map(|m| {
            let mut m = m.clone();
            m.tags.push(at_least(&var, f64::from(threshold)));
            m
        }));
    }
    Some(ParseResult::complete(mods))
}
