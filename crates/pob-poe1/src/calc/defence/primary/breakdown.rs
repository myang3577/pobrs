//! Breakdown of scaled defence bases and conversion amounts.

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{ModStore, ModType};

use super::{ARMOUR_SLOTS, Rules, cfg, slot_bases, slot_cfg};
use crate::calc::breakdown::item_source;
use crate::calc::gear::ItemDefences;
use crate::calc::modlib::modifier;
use crate::calc::setup::Env;

pub(in crate::calc) fn primary_breakdown(b: &mut StatBreakdown, env: &Env<'_>, key: &str) {
    let rules = Rules::read(env);
    if key == "Evasion" && rules.iron_reflexes {
        b.set_override(key, 0.0, "Iron Reflexes");
        return;
    }
    let cfg = cfg();
    let db = &env.db;
    let base: &[&str] = match key {
        "Armour" | "Evasion" => &[key, "ArmourAndEvasion"],
        _ => &[key],
    };
    let mut more = base.to_vec();
    more.push("Defences");
    let mut inc = more.clone();
    if key == "Ward" && rules.es_to_ward {
        inc.push("EnergyShield");
    }
    b.add_query(db, ModType::Base, base, &cfg);
    if key != "EnergyShield" || !rules.es_to_ward {
        b.add_query(db, ModType::Inc, &inc, &cfg);
    }
    b.add_query(db, ModType::More, &more, &cfg);
    if matches!(key, "Armour" | "EnergyShield") {
        b.add_query(db, ModType::Override, &[key], &cfg);
    }
    capture_gear(b, env, key, rules, &inc, &more);
    if key == "Armour" && rules.iron_reflexes {
        iron_reflexes(b, env, rules);
    }
    let conversion: &[&str] = match key {
        "Armour" => &[
            "ManaConvertToArmour",
            "LifeGainAsArmour",
            "EvasionGainAsArmour",
        ],
        "EnergyShield" => &[
            "ManaGainAsEnergyShield",
            "LifeConvertToEnergyShield",
            "LifeGainAsEnergyShield",
        ],
        "Ward" => &["BodyArmourArmourEvasionToWardPercent"],
        _ => &[],
    };
    b.add_entries(db, ModType::Base, conversion, &cfg);
}

fn capture_gear(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    key: &str,
    rules: Rules,
    inc: &[&str],
    more: &[&str],
) {
    for slot in ARMOUR_SLOTS {
        let Some(d) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        let d = slot_bases(env, slot, &d, rules);
        let value = gear_base(d, key, rules);
        if value != 0.0 {
            b.add_base(key, value, &item_source(env, slot));
            capture_slot_scale(b, env, slot, key, inc, more);
        }
    }
}

fn gear_base(d: ItemDefences, key: &str, rules: Rules) -> f64 {
    match key {
        "Armour" => d.armour,
        "Evasion" => d.evasion,
        "EnergyShield" if rules.es_to_ward || !rules.armour_es_to_life => d.energy_shield,
        "Ward" => d.ward,
        _ => 0.0,
    }
}

fn iron_reflexes(b: &mut StatBreakdown, env: &Env<'_>, rules: Rules) {
    let db = &env.db;
    let names = &["Armour", "Evasion", "ArmourAndEvasion", "Defences"];
    let base_names = &["Evasion", "ArmourAndEvasion"];
    let global = cfg();
    let base = db.sum(ModType::Base, base_names, &global);
    let armour_scale = (1.0 + b.inc_total / 100.0) * b.more_mult;
    let mut adjustment = 0.0;
    if base > 0.0 {
        b.add_entries(db, ModType::Base, base_names, &global);
        b.add_base("Evasion", base, "Iron Reflexes");
        b.add_scaling_entries(db, names, &global);
        adjustment += base * (modifier(db, &global, names) - armour_scale);
    }
    for slot in ARMOUR_SLOTS {
        let Some(defences) = env.item(slot).and_then(|item| item.defences) else {
            continue;
        };
        let defences = slot_bases(env, slot, &defences, rules);
        let cfg = slot_cfg(slot);
        if defences.evasion > 0.0 {
            b.add_base("Evasion", defences.evasion, &item_source(env, slot));
            b.add_scaling_entries(db, names, &cfg);
            adjustment += defences.evasion * (modifier(db, &cfg, names) - armour_scale);
        }
        if defences.armour > 0.0 {
            let armour_names = &[
                "Armour",
                "ArmourAndEvasion",
                "Defences",
                &format!("{slot}ESAndArmour"),
            ];
            adjustment += defences.armour * (modifier(db, &cfg, armour_names) - armour_scale);
        }
    }
    // The combined base includes evasion, whose scaling differs from armour's.
    b.add_post_scaling("Armour", adjustment, "Iron Reflexes");
}

fn capture_slot_scale(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    slot: &str,
    key: &str,
    inc: &[&str],
    more: &[&str],
) {
    let cfg = slot_cfg(slot);
    let slot_mod = format!("{slot}ESAndArmour");
    for (kind, names) in [(ModType::Inc, inc), (ModType::More, more)] {
        let mut names = names.to_vec();
        if matches!(key, "Armour" | "EnergyShield") {
            names.push(&slot_mod);
        }
        b.add_entries(&env.db, kind, &names, &cfg);
    }
}
