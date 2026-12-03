//! Parser tests for life loss prevention wordings.

use pob_core::mod_db::{ModType, ModValue};
use pob_poe2::mod_parser::parse_mod;

#[test]
fn life_loss_prevented_then_lost_over_time_sets_prevented_and_lost_shares() {
    let line = "When taking damage from Hits, 20% of Life Loss is prevented, then 150% of Life Loss prevented this way is Lost over 4 seconds";
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None);
    let shares: Vec<_> = result
        .mods
        .iter()
        .map(|m| (m.name.as_str(), m.mod_type, m.value.clone()))
        .collect();
    assert_eq!(
        shares,
        [
            ("LifeLossPrevented", ModType::Base, ModValue::Number(20.0)),
            ("LifeLossLost", ModType::Base, ModValue::Number(150.0)),
        ]
    );
}
