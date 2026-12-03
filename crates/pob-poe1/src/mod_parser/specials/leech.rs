//! Whole-line specials for leech effects that persist at a full pool.

use pob_core::mod_db::Mod;

use super::super::scan::Captures;

type Build = fn(&Captures) -> Vec<Mod>;

fn life_leech_at_full_life(_: &Captures) -> Vec<Mod> {
    vec![Mod::flag("CanLeechLifeOnFullLife")]
}

fn energy_shield_leech_at_full_energy_shield(_: &Captures) -> Vec<Mod> {
    vec![Mod::flag("CanLeechEnergyShieldOnFullEnergyShield")]
}

pub(in crate::mod_parser) const LEECH_SPECIALS: &[(&str, Build)] = &[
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
