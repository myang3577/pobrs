//! Parser tests for Arcane Surge and skill movement penalty wordings.

use super::single;
use pob_core::mod_db::{ModType, ModValue};

#[test]
fn arcane_surge_can_grant_life_regeneration_instead_of_mana_regeneration() {
    let line = "Arcane Surge grants more Life Regeneration Rate instead of Mana Regeneration Rate";
    assert_eq!(single(line).name, "ArcaneSurgeLifeRegen");
}

#[test]
fn movement_speed_penalty_wordings_split_reduced_and_less() {
    let reduced = single("5% reduced Movement Speed Penalty from using Skills while moving");
    assert_eq!(reduced.name, "MovementSpeedPenalty");
    assert_eq!(reduced.mod_type, ModType::Inc);
    assert_eq!(reduced.value, ModValue::Number(-5.0));
    let less = single("30% less Movement Speed Penalty from using Skills while moving");
    assert_eq!(less.mod_type, ModType::More);
    assert_eq!(less.value, ModValue::Number(-30.0));
}
