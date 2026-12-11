//! Damage, critical strikes, accuracy, and speed.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::part::{Wrap, part};
use crate::mod_parser::skill_type::ATTACK;
use crate::mod_parser::tag::{mult, skill_exact, skill_type};

use super::{NameEntry, name, name_with};

pub(super) static DAMAGE_NAMES: &[NameEntry] = &[
    // Basic damage types
    name("damage", &["Damage"]),
    name("physical damage", &["PhysicalDamage"]),
    name("minimum physical damage", &["MinPhysicalDamage"]),
    name("maximum physical damage", &["MaxPhysicalDamage"]),
    name("lightning damage", &["LightningDamage"]),
    name("minimum lightning damage", &["MinLightningDamage"]),
    name("maximum lightning damage", &["MaxLightningDamage"]),
    name("cold damage", &["ColdDamage"]),
    name("minimum cold damage", &["MinColdDamage"]),
    name("maximum cold damage", &["MaxColdDamage"]),
    name("fire damage", &["FireDamage"]),
    name("minimum fire damage", &["MinFireDamage"]),
    name("maximum fire damage", &["MaxFireDamage"]),
    name("chaos damage", &["ChaosDamage"]),
    name("minimum chaos damage", &["MinChaosDamage"]),
    name("maximum chaos damage", &["MaxChaosDamage"]),
    name("non-chaos damage", &["NonChaosDamage"]),
    name("elemental damage", &["ElementalDamage"]),
    // Other damage forms
    name_with("attack damage", &["Damage"], || part().flags(MF::ATTACK)),
    name_with("attack physical damage", &["PhysicalDamage"], || {
        part().flags(MF::ATTACK)
    }),
    name_with("physical attack damage", &["PhysicalDamage"], || {
        part().flags(MF::ATTACK)
    }),
    name_with(
        "minimum physical attack damage",
        &["MinPhysicalDamage"],
        || part().tag(skill_type(ATTACK)),
    ),
    name_with(
        "maximum physical attack damage",
        &["MaxPhysicalDamage"],
        || part().tag(skill_type(ATTACK)),
    ),
    name_with("minimum attack damage", &["MinDamage"], || {
        part().tag(skill_type(ATTACK))
    }),
    name_with("maximum attack damage", &["MaxDamage"], || {
        part().tag(skill_type(ATTACK))
    }),
    name_with("physical weapon damage", &["PhysicalDamage"], || {
        part().flags(MF::WEAPON)
    }),
    name_with("physical damage with weapons", &["PhysicalDamage"], || {
        part().flags(MF::WEAPON)
    }),
    name_with("melee damage", &["Damage"], || part().flags(MF::MELEE)),
    name_with("physical melee damage", &["PhysicalDamage"], || {
        part().flags(MF::MELEE)
    }),
    name_with("melee physical damage", &["PhysicalDamage"], || {
        part().flags(MF::MELEE)
    }),
    name_with("projectile damage", &["Damage"], || {
        part().flags(MF::PROJECTILE)
    }),
    name_with("projectile attack damage", &["Damage"], || {
        part().flags(MF::PROJECTILE | MF::ATTACK)
    }),
    name_with("bow damage", &["Damage"], || {
        part().flags(MF::BOW | MF::HIT)
    }),
    name_with("damage with arrow hits", &["Damage"], || {
        part().flags(MF::HIT).keywords(KF::ARROW)
    }),
    name_with("wand damage", &["Damage"], || {
        part().flags(MF::WAND | MF::HIT)
    }),
    name_with("wand physical damage", &["PhysicalDamage"], || {
        part().flags(MF::WAND | MF::HIT)
    }),
    name_with("claw physical damage", &["PhysicalDamage"], || {
        part().flags(MF::CLAW | MF::HIT)
    }),
    name_with("sword physical damage", &["PhysicalDamage"], || {
        part().flags(MF::SWORD | MF::HIT)
    }),
    name_with("damage over time", &["Damage"], || part().flags(MF::DOT)),
    name_with("physical damage over time", &["PhysicalDamage"], || {
        part().keywords(KF::PHYSICAL_DOT)
    }),
    name_with("cold damage over time", &["ColdDamage"], || {
        part().keywords(KF::COLD_DOT)
    }),
    name_with("chaos damage over time", &["ChaosDamage"], || {
        part().keywords(KF::CHAOS_DOT)
    }),
    name_with("burning damage", &["FireDamage"], || {
        part().keywords(KF::FIRE_DOT)
    }),
    name_with("damage with ignite", &["Damage"], || {
        part().keywords(KF::IGNITE)
    }),
    name_with("damage with ignites", &["Damage"], || {
        part().keywords(KF::IGNITE)
    }),
    name_with("damage with ignites inflicted", &["Damage"], || {
        part().keywords(KF::IGNITE)
    }),
    name_with("damage with bleed", &["Damage"], || {
        part().keywords(KF::BLEED)
    }),
    name_with("damage with bleeding", &["Damage"], || {
        part().keywords(KF::BLEED)
    }),
    name_with("damage with poison", &["Damage"], || {
        part().keywords(KF::POISON)
    }),
    name_with("incinerate damage for each stage", &["Damage"], || {
        part()
            .tag(mult("IncinerateStage"))
            .tag(skill_exact("Incinerate"))
    }),
    name(
        "physical damage over time multiplier",
        &["PhysicalDotMultiplier"],
    ),
    name("fire damage over time multiplier", &["FireDotMultiplier"]),
    name("cold damage over time multiplier", &["ColdDotMultiplier"]),
    name("chaos damage over time multiplier", &["ChaosDotMultiplier"]),
    name("damage over time multiplier", &["DotMultiplier"]),
    // Crit/accuracy/speed modifiers
    name("critical strike chance", &["CritChance"]),
    name("critical hit chance", &["CritChance"]),
    name_with("attack critical strike chance", &["CritChance"], || {
        part().flags(MF::ATTACK)
    }),
    name("critical strike multiplier", &["CritMultiplier"]),
    name_with(
        "attack critical strike multiplier",
        &["CritMultiplier"],
        || part().flags(MF::ATTACK),
    ),
    name("accuracy", &["Accuracy"]),
    name("accuracy rating", &["Accuracy"]),
    name_with("minion accuracy rating", &["Accuracy"], || {
        part().wrap(Wrap::Minion)
    }),
    name_with("attack speed", &["Speed"], || part().flags(MF::ATTACK)),
    name_with("cast speed", &["Speed"], || part().flags(MF::CAST)),
    name_with("warcry speed", &["WarcrySpeed"], || {
        part().keywords(KF::WARCRY)
    }),
    name("attack and cast speed", &["Speed"]),
    name("dps", &["DPS"]),
];
