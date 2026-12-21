//! Numeric modifier contributors to player defenses.

use pob_core::BreakdownUnit::{Number, Percent};
use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::conversion::{self, Resource};
use crate::calc::items;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

pub(in crate::calc) fn capture_pool(b: &mut StatBreakdown, env: &Env, key: &str, cfg: &EvalConfig) {
    let db = &env.db;
    if key == "Life" && db.flag(&["ChaosInoculation"], cfg) {
        b.set_override("Life", 1.0, "Chaos Inoculation");
        return;
    }
    b.add_scaled(db, &[key], cfg);
    b.add_query(db, ModType::Override, &[key], cfg);
    b.add_query(db, ModType::Base, &[&format!("Extra{key}")], cfg);
    let total_name = format!("{key}Total");
    let total = &[total_name.as_str()];
    b.add_entries(db, ModType::Base, total, cfg);
    b.post_scaling_total = db.sum(ModType::Base, total, cfg);
    b.add_entries(
        db,
        ModType::Base,
        &[
            &format!("{key}ConvertToEnergyShield"),
            &format!("{key}ConvertToArmour"),
            &format!("{key}ConvertToEvasion"),
        ],
        cfg,
    );
}

pub(in crate::calc) fn capture_deflection(b: &mut StatBreakdown, env: &Env) {
    if b.stat_key != "DeflectChance" {
        return;
    }
    let cfg = EvalConfig::default();
    let db = &env.db;
    b.add_scaled(db, &["DeflectionRating"], &cfg);
    b.add_entries(
        db,
        ModType::Base,
        &["EvasionGainAsDeflection", "ArmourGainAsDeflection"],
        &cfg,
    );
    for kind in [
        ModType::Base,
        ModType::Inc,
        ModType::More,
        ModType::Override,
    ] {
        b.add_entries(&env.enemy_db, kind, &["Accuracy"], &cfg);
    }
}

pub(in crate::calc) fn capture_rating(
    b: &mut StatBreakdown,
    env: &Env,
    doc: &BuildDocument,
    converted: &[Resource],
) {
    let key = match b.stat_key.as_str() {
        "Armour" => "Armour",
        "Evasion" => "Evasion",
        "EnergyShield" => "EnergyShield",
        "Ward" => "Ward",
        _ => return,
    };
    let Some(resource) = conversion::find(converted, key) else {
        return;
    };
    let db = &env.db;
    let cfg = EvalConfig::default();
    if key == "EnergyShield" && db.flag(&["CannotHaveES"], &cfg) {
        b.set_override(key, 0.0, "Cannot have Energy Shield");
        return;
    }
    let more = conversion::mod_names(key);
    let mut inc = more.to_vec();
    if key == "Ward" && db.flag(&["EnergyShieldToWard"], &cfg) {
        inc.push("EnergyShield");
    }
    b.add_entries(db, ModType::Base, more, &cfg);
    b.add_base(key, resource.global, "Global");
    b.add_query(db, ModType::Inc, &inc, &cfg);
    b.add_query(db, ModType::More, more, &cfg);
    if key == "EnergyShield" {
        b.add_query(db, ModType::Override, &[key], &cfg);
    } else {
        b.add_entries(db, ModType::Override, more, &cfg);
    }
    b.add_entries(db, ModType::Base, &[&format!("{key}Total")], &cfg);
    b.post_scaling_total = resource.total;
    for (slot, &value) in env.gear.slots.iter().zip(&resource.per_slot) {
        if value == 0.0 {
            continue;
        }
        b.add_base(
            key,
            value,
            &items::breakdown_item_source(doc, &slot.slot, env.weapon_set, &env.parser),
        );
        let slot_cfg = EvalConfig {
            slot_name: Some(slot.slot.clone()),
            ..EvalConfig::default()
        };
        b.add_entries(db, ModType::Inc, &inc, &slot_cfg);
        b.add_entries(db, ModType::More, more, &slot_cfg);
    }
    let conversion = ["Life", "Mana", "Armour", "Evasion", "EnergyShield", "Ward"];
    for from in conversion.into_iter().filter(|from| *from != key) {
        b.add_entries(
            db,
            ModType::Base,
            &[
                &format!("{from}ConvertTo{key}"),
                &format!("{from}GainAs{key}"),
            ],
            &cfg,
        );
    }
}

pub(in crate::calc) fn capture_block(b: &mut StatBreakdown, env: &Env, doc: &BuildDocument) {
    let cfg = EvalConfig::default();
    let db = &env.db;
    b.add_scaled(db, &["BlockChance"], &cfg);
    let replace = &["ReplaceShieldBlock"];
    b.add_entries(db, ModType::Override, replace, &cfg);
    if let Some(value) = db.override_val(replace, &cfg).and_then(|v| v.as_number()) {
        b.base_total += value;
    } else {
        b.add_base(
            "BlockChance",
            env.gear.block_chance,
            &items::breakdown_item_source(doc, "Weapon 2", env.weapon_set, &env.parser),
        );
    }
    b.add_entries(
        db,
        ModType::Base,
        &["BaseBlockChanceMax", "BlockChanceMax"],
        &cfg,
    );
    b.add_entries(db, ModType::Override, &["BlockChanceMax"], &cfg);
}

pub(in crate::calc) fn capture_movement(b: &mut StatBreakdown, env: &Env) {
    if matches!(
        b.stat_key.as_str(),
        "MovementSpeedMod" | "EffectiveMovementSpeedMod"
    ) {
        let cfg = EvalConfig::default();
        b.add_base("MovementSpeed", 1.0, "Base");
        b.add_scaled(&env.db, &["MovementSpeed"], &cfg);
        if b.stat_key == "EffectiveMovementSpeedMod" {
            b.add_entries(&env.db, ModType::Override, &["MovementSpeed"], &cfg);
            b.add_entries(
                &env.db,
                ModType::Inc,
                &["ActionSpeed", "TemporalChainsActionSpeed"],
                &cfg,
            );
            b.add_entries(
                &env.db,
                ModType::Max,
                &["MinimumActionSpeed", "MaximumActionSpeedReduction"],
                &cfg,
            );
        } else {
            b.add_query(&env.db, ModType::Override, &["MovementSpeed"], &cfg);
        }
    }
}

pub(in crate::calc) fn capture_spell_block(
    b: &mut StatBreakdown,
    env: &Env,
    doc: &BuildDocument,
    (attack, attack_cap, cap, disabled): (f64, f64, f64, bool),
) {
    let cfg = EvalConfig::default();
    let db = &env.db;
    if disabled {
        b.add_components(&[("Spell block disabled", 0.0, Percent)]);
        return;
    }
    if db.flag(&["MaxSpellBlockIfNotBlockedRecently"], &cfg) {
        b.add_components(&[("Spell block set to its cap", cap, Percent)]);
    } else if db.flag(&["SpellBlockChanceIsBlockChance"], &cfg) {
        capture_block(b, env, doc);
        b.add_components(&[
            ("Inherited attack block chance", attack, Percent),
            ("Attack block cap", attack_cap, Percent),
        ]);
        return;
    } else {
        b.add_query(db, ModType::Base, &["SpellBlockChance"], &cfg);
        b.add_scale(db, &["BlockChance"], &cfg, true);
        b.add_components(&[
            ("Attack block chance", attack, Percent),
            ("Base spell block chance", b.base_total, Percent),
            ("Increased block chance", b.inc_total, Percent),
            (
                "More block chance factor",
                b.more_mult,
                pob_core::BreakdownUnit::Multiplier,
            ),
        ]);
    }
    let caps: &[&str] = if db.flag(&["SpellBlockChanceMaxIsBlockChanceMax"], &cfg) {
        &["BaseBlockChanceMax", "BlockChanceMax"]
    } else {
        &[
            "BaseSpellBlockChanceMax",
            "SpellBlockChanceMax",
            "BlockChanceMax",
        ]
    };
    b.add_entries(db, ModType::Base, caps, &cfg);
    b.add_entries(db, ModType::Override, &["BlockChanceMax"], &cfg);
    b.add_components(&[("Spell block cap", cap, Percent)]);
}

pub(in crate::calc) fn capture_suppression(b: &mut StatBreakdown, env: &Env, cap: f64) {
    let cfg = EvalConfig::default();
    let names = &["SpellSuppressionChance"];
    b.add_query(&env.db, ModType::Base, names, &cfg);
    b.add_query(&env.db, ModType::Override, names, &cfg);
    b.add_components(&[
        (
            "Uncapped chance",
            b.override_value.unwrap_or(b.base_total),
            Percent,
        ),
        ("Suppression cap", cap, Percent),
    ]);
}

pub(in crate::calc) fn capture_physical_reduction(
    b: &mut StatBreakdown,
    env: &Env,
    (armor, incoming, armor_dr, flat, overwhelm, cap): (f64, f64, f64, f64, f64, f64),
) {
    let cfg = EvalConfig::default();
    b.add_query(&env.db, ModType::Base, &["PhysicalDamageReduction"], &cfg);
    b.add_entries(
        &env.db,
        ModType::Base,
        &[
            "PhysicalDamageReductionWhenHit",
            "ArmourAppliesToPhysicalDamageTaken",
        ],
        &cfg,
    );
    b.add_entries(
        &env.db,
        ModType::Max,
        &["PhysicalDamageReductionMax", "DamageReductionMax"],
        &cfg,
    );
    b.add_components(&[
        ("Armour applied", armor, Number),
        ("Incoming physical hit", incoming, Number),
        ("Armour reduction", armor_dr, Percent),
        ("Additional reduction", flat, Percent),
        ("Enemy overwhelm", overwhelm, Percent),
        ("Damage reduction cap", cap, Percent),
    ]);
    if env
        .db
        .flag(&["SelfIgnoreBasePhysicalDamageReduction"], &cfg)
    {
        b.add_components(&[("Base physical reduction disabled", 0.0, Percent)]);
    }
}

pub(in crate::calc) fn capture_evasion(
    b: &mut StatBreakdown,
    env: &Env,
    inputs: (f64, f64, f64, f64, f64, f64),
    unlucky: bool,
) {
    let cfg = EvalConfig::default();
    b.add_entries(&env.db, ModType::Base, &["EvadeChance"], &cfg);
    b.add_entries(&env.db, ModType::Max, &["EvadeChanceMax"], &cfg);
    b.add_scaling_entries(&env.db, &["MeleeEvasion"], &cfg);
    b.add_scaling_entries(&env.db, &["EvadeChance", "MeleeEvadeChance"], &cfg);
    b.add_scaling_entries(&env.enemy_db, &["HitChance"], &cfg);
    b.add_evasion_components(inputs);
    if unlucky {
        b.add_components(&[("Unlucky evasion rolls", 2.0, Number)]);
    }
}

pub(in crate::calc) fn capture_output(b: &mut StatBreakdown, out: &CalcOutput) {
    match b.stat_key.as_str() {
        "EffectiveMovementSpeedMod" => b.add_movement_components(|key| out.number(key)),
        "TotalEHP" => b.add_ehp_components(|key| out.number(key)),
        _ => {}
    }
}
