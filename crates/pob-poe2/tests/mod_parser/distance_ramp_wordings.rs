//! Parser tests for projectile damage that ramps with the distance travelled.

use pob_core::mod_db::{ModFlags, ModTag, ModType, ModValue};
use pob_poe2::mod_parser::parse_mod;

#[test]
fn point_blank_wording_adds_a_distance_ramp() {
    let result = parse_mod(
        "Projectiles deal 20% more Hit damage to targets in the first 3.5 metres of their \
         movement, scaling down with distance travelled to reach 0% after 7 metres",
    );
    assert_eq!(result.unparsed_remainder, None);
    assert_eq!(result.mods.len(), 1);
    let m = &result.mods[0];
    assert_eq!(
        (m.name.as_str(), m.mod_type, &m.value),
        ("Damage", ModType::More, &ModValue::Number(100.0))
    );
    assert_eq!(m.flags, ModFlags::HIT | ModFlags::PROJECTILE);
    assert_eq!(
        m.tags,
        [ModTag::DistanceRamp {
            ramp: vec![(35.0, 0.2), (70.0, 0.0)]
        }]
    );
}

#[test]
fn scaling_up_wording_starts_from_the_first_percentage() {
    let result = parse_mod(
        "Projectiles deal 0% more Hit damage to targets in the first 3.5 metres of their \
         movement, scaling up with distance travelled to reach 20% after 7 metres",
    );
    assert_eq!(result.unparsed_remainder, None);
    assert_eq!(
        result.mods[0].tags,
        [ModTag::DistanceRamp {
            ramp: vec![(35.0, 0.0), (70.0, 0.2)]
        }]
    );
}
