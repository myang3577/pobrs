//! Life, mana, and energy shield on hit, on kill, and from leech.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::part::part;

use super::{NameEntry, name, name_with};

pub(super) static RECOVERY_NAMES: &[NameEntry] = &[
    // On hit/kill/leech effects
    name("life gained on kill", &["LifeOnKill"]),
    name("life per enemy killed", &["LifeOnKill"]),
    name("life on kill", &["LifeOnKill"]),
    name_with("life per enemy hit", &["LifeOnHit"], || {
        part().flags(MF::HIT)
    }),
    name_with("life gained for each enemy hit", &["LifeOnHit"], || {
        part().flags(MF::HIT)
    }),
    name_with("life for each enemy hit", &["LifeOnHit"], || {
        part().flags(MF::HIT)
    }),
    name("mana gained on kill", &["ManaOnKill"]),
    name("mana per enemy killed", &["ManaOnKill"]),
    name("mana on kill", &["ManaOnKill"]),
    name_with("mana per enemy hit", &["ManaOnHit"], || {
        part().flags(MF::HIT)
    }),
    name_with("mana gained for each enemy hit", &["ManaOnHit"], || {
        part().flags(MF::HIT)
    }),
    name_with("mana for each enemy hit", &["ManaOnHit"], || {
        part().flags(MF::HIT)
    }),
    name("energy shield gained on kill", &["EnergyShieldOnKill"]),
    name("energy shield per enemy killed", &["EnergyShieldOnKill"]),
    name("energy shield on kill", &["EnergyShieldOnKill"]),
    name_with(
        "energy shield per enemy hit",
        &["EnergyShieldOnHit"],
        || part().flags(MF::HIT),
    ),
    name_with(
        "energy shield gained for each enemy hit",
        &["EnergyShieldOnHit"],
        || part().flags(MF::HIT),
    ),
    name_with(
        "energy shield for each enemy hit",
        &["EnergyShieldOnHit"],
        || part().flags(MF::HIT),
    ),
    name_with(
        "life and mana gained for each enemy hit",
        &["LifeOnHit", "ManaOnHit"],
        || part().flags(MF::HIT),
    ),
    name_with(
        "life and mana for each enemy hit",
        &["LifeOnHit", "ManaOnHit"],
        || part().flags(MF::HIT),
    ),
    name("damage as life", &["DamageLifeLeech"]),
    name(
        "elemental damage as energy shield",
        &["ElementalDamageEnergyShieldLeech"],
    ),
    name("life leeched per second", &["LifeLeechRate"]),
    name("mana leeched per second", &["ManaLeechRate"]),
    name(
        "total recovery per second from life leech",
        &["LifeLeechRate"],
    ),
    name("recovery per second from life leech", &["LifeLeechRate"]),
    name(
        "total recovery per second from energy shield leech",
        &["EnergyShieldLeechRate"],
    ),
    name(
        "recovery per second from energy shield leech",
        &["EnergyShieldLeechRate"],
    ),
    name(
        "total recovery per second from mana leech",
        &["ManaLeechRate"],
    ),
    name("recovery per second from mana leech", &["ManaLeechRate"]),
    name(
        "total recovery per second from life, mana, or energy shield leech",
        &["LifeLeechRate", "ManaLeechRate", "EnergyShieldLeechRate"],
    ),
    name("maximum recovery per life leech", &["MaxLifeLeechInstance"]),
    name(
        "maximum recovery per energy shield leech",
        &["MaxEnergyShieldLeechInstance"],
    ),
    name("maximum recovery per mana leech", &["MaxManaLeechInstance"]),
    name(
        "maximum total recovery per second from life leech",
        &["MaxLifeLeechRate"],
    ),
    name(
        "maximum total life recovery per second from leech",
        &["MaxLifeLeechRate"],
    ),
    name(
        "maximum total recovery per second from energy shield leech",
        &["MaxEnergyShieldLeechRate"],
    ),
    name(
        "maximum total energy shield recovery per second from leech",
        &["MaxEnergyShieldLeechRate"],
    ),
    name(
        "maximum total recovery per second from mana leech",
        &["MaxManaLeechRate"],
    ),
    name(
        "maximum total mana recovery per second from leech",
        &["MaxManaLeechRate"],
    ),
    name(
        "maximum total life, mana and energy shield recovery per second from leech",
        &[
            "MaxLifeLeechRate",
            "MaxManaLeechRate",
            "MaxEnergyShieldLeechRate",
        ],
    ),
    name(
        "life and mana leech is instant",
        &["InstantManaLeech", "InstantLifeLeech"],
    ),
    name("life leech is instant", &["InstantLifeLeech"]),
    name("mana leech is instant", &["InstantManaLeech"]),
    name(
        "energy shield leech is instant",
        &["InstantEnergyShieldLeech"],
    ),
    name(
        "leech is instant",
        &[
            "InstantEnergyShieldLeech",
            "InstantManaLeech",
            "InstantLifeLeech",
        ],
    ),
    name("to impale enemies on hit", &["ImpaleChance"]),
    name_with("to impale on attack hit", &["ImpaleChance"], || {
        part().flags(MF::ATTACK)
    }),
    name_with("to impale on spell hit", &["ImpaleChance"], || {
        part().flags(MF::SPELL)
    }),
    name("impale effect", &["ImpaleEffect"]),
    name("effect of impales you inflict", &["ImpaleEffect"]),
    name("effects of impale inflicted", &["ImpaleEffect"]),
    // typo / old wording change
    name("effect of impales inflicted", &["ImpaleEffect"]),
    name("impale duration", &["ImpaleDuration"]),
];
