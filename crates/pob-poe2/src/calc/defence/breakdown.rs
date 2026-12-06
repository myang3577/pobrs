//! Opt-in breakdowns for the main skill and player defences.

use pob_core::Game;
use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::Poe2GameData;
use crate::calc::conversion::{self, Resource};
use crate::calc::items;
use crate::calc::setup::Env;

/// Calculates the modifier breakdown of a supported `PoE` 2 `mainOutput` stat.
///
/// Returns `None` for another game, an unsupported stat, or an absent numeric output.
#[must_use]
pub fn stat_breakdown(
    build: &BuildDocument,
    data: &Poe2GameData<'_>,
    stat_key: &str,
) -> Option<StatBreakdown> {
    if build.game != Game::Poe2 || !supported(stat_key) {
        return None;
    }
    let mut breakdown = StatBreakdown::new(stat_key);
    let result = super::super::calculate_with::<true>(
        build,
        data.tree,
        data.data,
        data.constants,
        Some(&mut breakdown),
    );
    breakdown.final_value = result.output.number(stat_key)?;
    Some(breakdown)
}

fn supported(key: &str) -> bool {
    matches!(
        key,
        "Str"
            | "Dex"
            | "Int"
            | "Life"
            | "Mana"
            | "Spirit"
            | "EnergyShield"
            | "Armour"
            | "Evasion"
            | "Ward"
            | "FireResist"
            | "ColdResist"
            | "LightningResist"
            | "ChaosResist"
            | "BlockChance"
            | "DeflectChance"
            | "MovementSpeedMod"
            | "Speed"
            | "CritChance"
            | "CritMultiplier"
            | "Accuracy"
            | "AverageDamage"
            | "TotalDPS"
    )
}

pub(super) fn capture_pool(b: &mut StatBreakdown, env: &Env, key: &str, cfg: &EvalConfig) {
    let db = &env.db;
    b.add_scaled(db, &[key], cfg);
    b.add_query(db, ModType::Override, &[key], cfg);
    for name in [format!("Extra{key}"), format!("{key}Total")] {
        b.add_query(db, ModType::Base, &[&name], cfg);
    }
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

pub(super) fn capture_rating(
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
    let more = conversion::mod_names(key);
    let mut inc = more.to_vec();
    if key == "Ward" && db.flag(&["EnergyShieldToWard"], &cfg) {
        inc.push("EnergyShield");
    }
    b.add_query(db, ModType::Base, more, &cfg);
    b.add_query(db, ModType::Inc, &inc, &cfg);
    b.add_query(db, ModType::More, more, &cfg);
    if key == "EnergyShield" {
        b.add_query(db, ModType::Override, &[key], &cfg);
    } else {
        b.add_entries(db, ModType::Override, more, &cfg);
    }
    b.add_query(db, ModType::Base, &[&format!("{key}Total")], &cfg);
    for (slot, &value) in env.gear.slots.iter().zip(&resource.per_slot) {
        if value == 0.0 {
            continue;
        }
        b.add_base(key, value, &items::breakdown_item_source(doc, &slot.slot));
        let slot_cfg = EvalConfig {
            slot_name: Some(slot.slot.clone()),
            ..EvalConfig::default()
        };
        b.add_entries(db, ModType::Inc, &inc, &slot_cfg);
        b.add_entries(db, ModType::More, more, &slot_cfg);
    }
    b.base_total = resource.global + resource.total + resource.per_slot.iter().sum::<f64>();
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

pub(super) fn capture_block(b: &mut StatBreakdown, env: &Env, doc: &BuildDocument) {
    if b.stat_key != "BlockChance" {
        return;
    }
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
            &items::breakdown_item_source(doc, "Weapon 2"),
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

pub(super) fn capture_movement(b: &mut StatBreakdown, env: &Env) {
    if b.stat_key == "MovementSpeedMod" {
        let cfg = EvalConfig::default();
        b.add_base("MovementSpeed", 1.0, "Base");
        b.add_scaled(&env.db, &["MovementSpeed"], &cfg);
        b.add_query(&env.db, ModType::Override, &["MovementSpeed"], &cfg);
    }
}
