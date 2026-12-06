//! Numeric modifier contributors to player defences.

use pob_core::BreakdownUnit::{Number, Percent};
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::{Poe1CalcOutput, defence, setup};

pub(in crate::calc) enum DefenceStage<'a> {
    Attribute(&'a str),
    Pools,
    Resistance(&'a [&'a str], &'a [&'a str]),
    Primary {
        armour_conversion: f64,
        es_conversion: f64,
    },
    AttackBlock,
    SpellBlock,
    Suppression,
    Movement,
}

pub(in crate::calc) fn capture_defence(
    b: &mut StatBreakdown,
    stage: DefenceStage<'_>,
    env: &setup::Env<'_>,
) {
    let key = b.stat_key.clone();
    let key = key.as_str();
    let cfg = EvalConfig::default();
    let db = &env.db;
    match (key, stage) {
        (_, DefenceStage::Attribute(name)) if key == name => b.add_scaled(db, &[name], &cfg),
        ("Life", DefenceStage::Pools) if db.flag(&["ChaosInoculation"], &cfg) => {
            b.set_override("Life", 1.0, "Chaos Inoculation");
        }
        ("Life" | "Mana", DefenceStage::Pools) => {
            b.add_scaled(db, &[key], &cfg);
            let conversion = if key == "Life" {
                b.add_query(db, ModType::Override, &[key], &cfg);
                "LifeConvertToEnergyShield"
            } else {
                "ManaConvertToArmour"
            };
            b.add_entries(db, ModType::Base, &[conversion], &cfg);
        }
        (_, DefenceStage::Resistance(names, caps)) if names.first() == Some(&key) => {
            b.add_scaled(db, names, &cfg);
            b.add_query(db, ModType::Override, &[key], &cfg);
            b.add_entries(db, ModType::Base, caps, &cfg);
            b.add_entries(db, ModType::Override, &caps[..1], &cfg);
        }
        (
            "EnergyShield" | "Armour" | "Evasion" | "Ward",
            DefenceStage::Primary {
                armour_conversion,
                es_conversion,
            },
        ) => {
            defence::primary_breakdown(b, env, key);
            let converted = match key {
                "Armour" => armour_conversion,
                "EnergyShield" => es_conversion,
                _ => 0.0,
            };
            b.add_post_scaling(key, converted, "Conversion");
        }
        ("BlockChance" | "SpellBlockChance", DefenceStage::AttackBlock) => {
            if key == "BlockChance" || db.flag(&["SpellBlockChanceIsBlockChance"], &cfg) {
                attack_block(b, env, &cfg);
            }
        }
        ("SpellBlockChance", DefenceStage::SpellBlock) => {
            if !db.flag(&["SpellBlockChanceIsBlockChance"], &cfg) {
                b.add_query(db, ModType::Base, &[key], &cfg);
                add_block_scale(b, db, &cfg);
                let cap = if db.flag(&["SpellBlockChanceMaxIsBlockChanceMax"], &cfg) {
                    "BlockChanceMax"
                } else {
                    "SpellBlockChanceMax"
                };
                b.add_entries(db, ModType::Base, &[cap], &cfg);
            }
        }
        ("SpellSuppressionChance", DefenceStage::Suppression) => {
            b.add_query(db, ModType::Base, &[key], &cfg);
            b.add_query(db, ModType::Override, &[key], &cfg);
        }
        ("MovementSpeedMod" | "EffectiveMovementSpeedMod", DefenceStage::Movement) => {
            let names = &["MovementSpeed"];
            b.add_base(names[0], 1.0, "Base");
            b.add_query(db, ModType::Inc, names, &cfg);
            b.add_query(db, ModType::More, names, &cfg);
            b.add_query(db, ModType::Override, names, &cfg);
            capture_action_speed(b, db, &cfg);
        }
        _ => {}
    }
}

fn capture_action_speed(b: &mut StatBreakdown, db: &dyn ModStore, cfg: &EvalConfig) {
    if b.stat_key == "EffectiveMovementSpeedMod" {
        b.add_entries(
            db,
            ModType::Inc,
            &["ActionSpeed", "TemporalChainsActionSpeed"],
            cfg,
        );
        b.add_entries(db, ModType::Max, &["MinimumActionSpeed"], cfg);
    }
}

fn attack_block(b: &mut StatBreakdown, env: &setup::Env<'_>, cfg: &EvalConfig) {
    let db = &env.db;
    let replace = &["ReplaceShieldBlock"];
    b.add_entries(db, ModType::Override, replace, cfg);
    if let Some(value) = db.override_val(replace, cfg).and_then(|v| v.as_number()) {
        b.base_total += value;
    } else {
        for slot in ["Weapon 2", "Weapon 3"] {
            if let Some(defences) = env.item(slot).and_then(|item| item.defences) {
                b.add_base("BlockChance", defences.block, &item_source(env, slot));
            }
        }
    }
    b.add_query(db, ModType::Base, &["BlockChance"], cfg);
    add_block_scale(b, db, cfg);
    b.add_entries(db, ModType::Base, &["BlockChanceMax"], cfg);
}

fn add_block_scale(b: &mut StatBreakdown, db: &dyn ModStore, cfg: &EvalConfig) {
    for kind in [ModType::Inc, ModType::More] {
        b.add_query(db, kind, &["BlockChance"], cfg);
    }
}

pub(in crate::calc) fn item_source(env: &setup::Env<'_>, slot: &str) -> String {
    let name = env
        .db
        .state
        .items
        .get(slot)
        .map_or(slot, |item| item.name.as_str());
    format!("Item:{name}")
}

pub(in crate::calc) fn capture_output(b: &mut StatBreakdown, out: &Poe1CalcOutput) {
    let get = |key: &str| out.stats.get(key).copied();
    match b.stat_key.as_str() {
        "EffectiveMovementSpeedMod" => b.add_movement_components(get),
        "TotalEHP" => b.add_ehp_components(get),
        _ => {}
    }
}

pub(in crate::calc) fn capture_physical_reduction(
    b: &mut StatBreakdown,
    env: &setup::Env<'_>,
    out: &Poe1CalcOutput,
    (armour, hit, armour_reduction, additional, overwhelm): (f64, f64, f64, f64, f64),
) {
    let cfg = EvalConfig::default();
    let names = &["PhysicalDamageReduction"];
    b.add_query(&env.db, ModType::Base, names, &cfg);
    b.add_query(&env.db, ModType::Override, names, &cfg);
    b.add_entries(
        &env.db,
        ModType::Base,
        &[
            "PhysicalDamageReductionWhenHit",
            "ArmourAppliesToPhysicalDamageTaken",
        ],
        &cfg,
    );
    b.add_entries(&env.db, ModType::Max, &["ArmourDefense"], &cfg);
    b.add_components(&[
        ("Armour applied to the hit", armour, Number),
        ("Physical hit before damage reduction", hit, Number),
        ("Armour reduction", armour_reduction, Percent),
        ("Additional physical reduction", additional, Percent),
        ("Enemy overwhelm", overwhelm, Percent),
        (
            "Damage reduction cap",
            out.stat("DamageReductionMax"),
            Percent,
        ),
    ]);
}

pub(in crate::calc) fn capture_evasion(
    b: &mut StatBreakdown,
    env: &setup::Env<'_>,
    inputs: (f64, f64, f64, f64, f64, f64),
) {
    let cfg = EvalConfig::default();
    b.add_entries(&env.db, ModType::Base, &["EvadeChance"], &cfg);
    b.add_scaling_entries(&env.db, &["MeleeEvasion"], &cfg);
    b.add_scaling_entries(&env.db, &["EvadeChance", "MeleeEvadeChance"], &cfg);
    b.add_entries(&env.enemy_db, ModType::Base, &["Accuracy"], &cfg);
    b.add_scaling_entries(&env.enemy_db, &["Accuracy", "HitChance"], &cfg);
    b.add_evasion_components(inputs);
}
