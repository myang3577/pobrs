//! Parser tests for damage gained as extra damage of another type.

use pob_core::mod_db::{ModTag, ModType};

use super::single;

#[test]
fn extra_damage_against_frozen_enemies_requires_the_enemy_state() {
    let m = single("Gain 25% of Cold Damage as Extra Fire Damage against Frozen Enemies");
    assert_eq!(m.name, "ColdDamageGainAsFire");
    assert_eq!(m.mod_type, ModType::Base);
    assert_eq!(
        m.tags,
        vec![ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some("Frozen".to_owned()),
            neg: false,
        }]
    );
}
