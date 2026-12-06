//! Whole-line specials for leech effects that persist at a full pool.

use pob_core::mod_db::{Mod, ModTag, ModType};

use super::super::scan::Captures;
use super::super::special::Build;

fn life_leech_at_full_life(_: &Captures) -> Vec<Mod> {
    vec![Mod::flag("CanLeechLifeOnFullLife")]
}

fn energy_shield_leech_at_full_energy_shield(_: &Captures) -> Vec<Mod> {
    vec![Mod::flag("CanLeechEnergyShieldOnFullEnergyShield")]
}

fn doubled_es_leech_instance(_: &Captures) -> Vec<Mod> {
    vec![
        Mod::number("MaxEnergyShieldLeechInstance", ModType::More, 100.0).with_tag(
            ModTag::GlobalLimit {
                limit: 100.0,
                key: "MaxEnergyShieldLeechInstanceDoubledLimit".to_owned(),
            },
        ),
    ]
}

pub(in crate::mod_parser) const LEECH_SPECIALS: &[(&str, Build)] = &[
    (
        "maximum recovery per energy shield leech is doubled",
        doubled_es_leech_instance,
    ),
    (
        "life leech effects are not removed at full life",
        life_leech_at_full_life,
    ),
    (
        "life leech effects are not removed when unreserved life is filled",
        life_leech_at_full_life,
    ),
    (
        "energy shield leech effects from attacks are not removed at full energy shield",
        energy_shield_leech_at_full_energy_shield,
    ),
    (
        "energy shield leech effects are not removed when energy shield is filled",
        energy_shield_leech_at_full_energy_shield,
    ),
];
