//! Attributes, pools, resistances, and defences (`CalcPerform.lua` and `CalcDefence.lua`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::breakdown::defence as breakdown;
use super::conversion::{self, Resource};
use super::output::CalcOutput;
use super::setup::Env;

mod armour_items;
mod block;
pub(super) mod reservation;

/// Lowest resistance (`data.misc.ResistFloor`).
const RESIST_FLOOR: f64 = -200.0;
/// Highest value of a maximum resistance (`data.misc.MaxResistCap`).
const MAX_RESIST_CAP: f64 = 90.0;
/// Accuracy per dexterity (`data.misc.AccuracyPerDexBase`).
const ACCURACY_PER_DEX: f64 = 6.0;
/// Life per strength.
const LIFE_PER_STR: f64 = 2.0;
/// Mana per intelligence.
const MANA_PER_INT: f64 = 2.0;
/// Resistance types in upstream order, with a flag for the elemental ones.
const RESISTS: &[(&str, bool)] = &[
    ("Fire", true),
    ("Cold", true),
    ("Lightning", true),
    ("Chaos", false),
];

fn cfg() -> EvalConfig {
    EvalConfig::default()
}

/// Rounds half away from zero, as `PoB` `round` does.
fn round(value: f64) -> f64 {
    value.round()
}

/// Rounds half away from zero to `places` decimals, as `PoB` `round(value, places)` does.
fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

/// `base * (1 + inc / 100) * more` for the named stats, with `Override` (`calcLib.val`).
fn val(env: &Env, names: &[&str]) -> f64 {
    env.db.combine(names, &cfg())
}

/// `(1 + inc / 100) * more` for the named stats (`calcLib.mod`).
fn modifier(env: &Env, names: &[&str]) -> f64 {
    let inc = env.db.sum(ModType::Inc, names, &cfg());
    (1.0 + inc / 100.0) * env.db.more(names, &cfg())
}

/// Computes `(charm_limit, empty_charms)` from `CharmLimit` and equipped charms.
pub(super) fn charm_limits(env: &Env) -> (f64, f64) {
    let c = cfg();
    let charm_limit = match env.db.override_val(&["CharmLimit"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &["CharmLimit"], &c),
    }
    .min(3.0);
    let empty_charms = (charm_limit - f64::from(env.gear.charms_equipped)).max(0.0);
    (charm_limit, empty_charms)
}

/// Computes `WarcryPower` accounting for Cry Wolf minimum and infinite power flags.
pub(super) fn warcry_power(env: &Env) -> f64 {
    let c = cfg();
    if env.db.flag(&["CryWolfMinimumPower"], &c)
        && env.db.sum(ModType::Base, &["WarcryPower"], &c) < 10.0
    {
        10.0
    } else if env.db.flag(&["WarcriesInfinitePower"], &c) {
        999_999.0
    } else {
        match env.db.override_val(&["WarcryPower"], &c) {
            Some(ModValue::Number(n)) => n,
            _ => env.db.sum(ModType::Base, &["WarcryPower"], &c),
        }
    }
}

/// Runs the setup stage of the player: attributes, pools, resistances, and defences.
pub(super) fn calculate(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    out: &mut CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    attributes(env, out, breakdown.as_deref_mut());
    armour_items::item_armour_stats(env, out);
    super::ehp::emit_pre_defence_gear(env, out);
    let (_, empty_charms) = charm_limits(env);
    env.db.state.set_stat("EmptyCharms", empty_charms);
    let warcry = warcry_power(env);
    env.db.state.set_multiplier("WarcryPower", warcry);
    convert_body_armour_to_ward(env);
    // Pools first, so that `per Spirit` and similar mods see them. Conversion adds to them.
    pools(env, out, None);
    let converted = conversion::convert(env);
    pools(env, out, breakdown.as_deref_mut());
    // Upstream reserves right after the pools, so that `Low<Pool>` applies to later stages.
    reservation::calculate(env, doc, data, constants, out);
    resistances(env, out, breakdown.as_deref_mut());
    energy_shield_armour_evasion(env, doc, out, &converted, breakdown.as_deref_mut());
    if let Some(b) = breakdown
        .as_deref_mut()
        .filter(|b| b.stat_key == "BlockChance")
    {
        breakdown::capture_block(b, env, doc);
    }
    block::block(
        env,
        doc,
        out,
        breakdown
            .as_deref_mut()
            .filter(|b| b.stat_key == "SpellBlockChance"),
    );
    env.db
        .state
        .set_stat("BlockChance", out.number("BlockChance").unwrap_or(0.0));
    if let Some(b) = breakdown.as_deref_mut() {
        breakdown::capture_movement(b, env);
    }
    movement(env, out);
    super::config::apply_arcane_surge(env);
    if let Some(b) = breakdown.filter(|b| b.stat_key == "Ward") {
        breakdown::capture_rating(b, env, doc, &converted);
    }
    ward(env, out, &converted);
}

/// Part of the armour and evasion of the body armour that is also runic ward.
fn body_armour_to_ward(env: &Env) -> f64 {
    let c = cfg();
    if !env.db.flag(&["ConvertBodyArmourArmourEvasionToWard"], &c) {
        return 0.0;
    }
    let names = ["BodyArmourArmourEvasionToWardPercent"];
    env.db.sum(ModType::Base, &names, &c) / 100.0
}

/// Adds a part of the armour and evasion of the body armour as runic ward. The character keeps the
/// armour and evasion (`CalcPerform.lua:1588-1599`), but the gear totals do not show that part.
fn convert_body_armour_to_ward(env: &mut Env) {
    let share = body_armour_to_ward(env);
    let body = env.gear.slots.iter().find(|s| s.slot == "Body Armour");
    if let Some(slot) = body.filter(|_| share > 0.0) {
        let ward = (slot.armour + slot.evasion) * share;
        env.db.add_mod(Mod::number("Ward", ModType::Base, ward));
    }
}

/// Runic ward: converted/global/per-slot value with its increases (`Ward`, `Gear:Ward`).
fn ward(env: &mut Env, out: &mut CalcOutput, converted: &[Resource]) {
    let c = cfg();
    let mut inc_names = vec!["Ward", "Defences"];
    if env.db.flag(&["EnergyShieldToWard"], &c) {
        inc_names.push("EnergyShield");
    }
    let more_names = ["Ward", "Defences"];
    let raw = conversion::find(converted, "Ward").map_or(0.0, |res| {
        scaled_converted_defence(env, res, &inc_names, &more_names, &c)
    });
    let double_body = env.db.flag(&["DoubleBodyArmourDefence"], &c);
    let gear_ward: f64 = env
        .gear
        .slots
        .iter()
        .map(|slot| {
            if slot.slot == "Body Armour" && double_body {
                slot.ward * 2.0
            } else {
                slot.ward
            }
        })
        .sum();
    let total = round(raw).max(0.0);
    out.set("Ward", total);
    env.db.state.set_stat("Ward", total);
    out.set("Gear:Ward", gear_ward);
}

fn attributes(
    env: &mut Env,
    out: &mut CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    for stat in ["Str", "Dex", "Int"] {
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == stat) {
            b.add_scaled(&env.db, &[stat], &cfg());
            b.add_query(&env.db, ModType::Override, &[stat], &cfg());
        }
        let value = round(val(env, &[stat])).max(0.0);
        out.set(stat, value);
        env.db.state.set_stat(stat, value);
    }
    out.set(
        "TotalAttr",
        out.number("Str").unwrap_or(0.0)
            + out.number("Dex").unwrap_or(0.0)
            + out.number("Int").unwrap_or(0.0),
    );
    if env.db.flag(&["NoAttributeBonuses"], &cfg()) {
        return;
    }
    let doubled = if env.db.flag(&["DoubledInherentAttributeBonuses"], &cfg()) {
        2.0
    } else {
        1.0
    };
    let strength = out.number("Str").unwrap_or(0.0) * doubled;
    let dexterity = out.number("Dex").unwrap_or(0.0) * doubled;
    let intelligence = out.number("Int").unwrap_or(0.0) * doubled;
    let life_per_str = if env.db.flag(&["HalvesLifeFromStrength"], &cfg()) {
        1.0
    } else {
        LIFE_PER_STR
    };
    let bonuses = [
        (
            "NoStrengthAttributeBonuses",
            "NoStrBonusToLife",
            "Life",
            strength * life_per_str,
            "Strength",
        ),
        (
            "NoDexterityAttributeBonuses",
            "NoDexBonusToAccuracy",
            "Accuracy",
            dexterity * ACCURACY_PER_DEX,
            "Dexterity",
        ),
        (
            "NoIntelligenceAttributeBonuses",
            "NoIntBonusToMana",
            "Mana",
            intelligence * MANA_PER_INT,
            "Intelligence",
        ),
    ];
    for (all, one, stat, value, source) in bonuses {
        if !env.db.flag(&[all], &cfg()) && !env.db.flag(&[one], &cfg()) {
            env.db
                .add_mod(Mod::number(stat, ModType::Base, value).with_source(source));
        }
    }
}

/// Life, mana, and spirit (`calcs.doActorLifeManaSpirit`).
fn pools(
    env: &mut Env,
    out: &mut CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    for res in ["Life", "Mana", "Spirit"] {
        let c = cfg();
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == res) {
            breakdown::capture_pool(b, env, res, &c);
        }
        let base = env.db.sum(ModType::Base, &[res], &c);
        let extra = env.db.sum(ModType::Base, &[&format!("Extra{res}")], &c);
        let total = env.db.sum(ModType::Base, &[&format!("{res}Total")], &c);
        let inc = env.db.sum(ModType::Inc, &[res], &c);
        let more = env.db.more(&[res], &c);
        let convert = env
            .db
            .sum(
                ModType::Base,
                &[
                    &format!("{res}ConvertToEnergyShield"),
                    &format!("{res}ConvertToArmour"),
                    &format!("{res}ConvertToEvasion"),
                ],
                &c,
            )
            .min(100.0);
        let value = match env.db.override_val(&[res], &c) {
            Some(ModValue::Number(n)) => n,
            _ => {
                round((base * (1.0 - convert / 100.0) + extra) * (1.0 + inc / 100.0) * more + total)
                    .max(1.0)
            }
        };
        out.set(res, value);
    }
    let chaos_inoculation = env.db.flag(&["ChaosInoculation"], &cfg());
    out.set_flag("ChaosInoculation", chaos_inoculation);
    if chaos_inoculation {
        out.set("Life", 1.0);
        env.db.state.set_condition("FullLife", true);
    }
    // Without any base Spirit the pool stays 0 instead of the minimum of 1, unless an
    // `OVERRIDE` sets it.
    if env.db.sum(ModType::Base, &["Spirit"], &cfg()) == 0.0
        && env.db.override_val(&["Spirit"], &cfg()).is_none()
    {
        out.set("Spirit", 0.0);
    }
    for name in ["Life", "Mana", "Spirit"] {
        env.db.state.set_stat(name, out.number(name).unwrap_or(0.0));
    }
}

/// Resistances and their maximums.
fn resistances(
    env: &Env,
    out: &mut CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    let c = cfg();
    out.set("PhysicalResist", 0.0);
    for (elem, elemental) in RESISTS {
        let names: Vec<String> = if *elemental {
            vec![format!("{elem}Resist"), "ElementalResist".to_owned()]
        } else {
            vec![format!("{elem}Resist")]
        };
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let max_key = format!("{elem}ResistMax");
        let max_names: Vec<&str> = if *elemental {
            vec![&max_key, "ElementalResistMax"]
        } else {
            vec![&max_key]
        };
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == names[0]) {
            b.add_scaled(&env.db, &names, &c);
            b.add_query(&env.db, ModType::Override, &names, &c);
            b.add_entries(&env.db, ModType::Base, &max_names, &c);
            b.add_entries(&env.db, ModType::Override, &[&max_key], &c);
        }
        let total = match env.db.override_val(&names, &c) {
            Some(ModValue::Number(n)) => n,
            _ => env.db.sum(ModType::Base, &names, &c) * modifier(env, &names).max(0.0),
        }
        .trunc();
        let max = match env.db.override_val(&[&max_key], &c) {
            Some(ModValue::Number(n)) => n,
            _ => env
                .db
                .sum(ModType::Base, &max_names, &c)
                .min(MAX_RESIST_CAP),
        }
        .trunc();
        let final_value = total.min(max).max(RESIST_FLOOR);
        out.set(&format!("{elem}ResistTotal"), total);
        out.set(&format!("{elem}Resist"), final_value);
        out.set(&format!("{elem}ResistOverCap"), (total - max).max(0.0));
        out.set(
            &format!("{elem}ResistOver75"),
            (final_value - 75.0).max(0.0),
        );
        out.set(
            &format!("Missing{elem}Resist"),
            (max - final_value).max(0.0),
        );
        out.set(&format!("{elem}ResistOverTime"), final_value);
        out.set(&format!("{elem}ResistMax"), max);
        totem_resistances(env, out, elem, *elemental);
    }
}

fn totem_resistances(env: &Env, out: &mut CalcOutput, elem: &str, elemental: bool) {
    let c = cfg();
    let t_key = format!("Totem{elem}Resist");
    let t_max_key = format!("Totem{elem}ResistMax");
    let t_names: Vec<&str> = if elemental {
        vec![&t_key, "TotemElementalResist"]
    } else {
        vec![&t_key]
    };
    let t_max_names: Vec<&str> = if elemental {
        vec![&t_max_key, "TotemElementalResistMax"]
    } else {
        vec![&t_max_key]
    };
    let totem_total = match env.db.override_val(&[&t_key], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &t_names, &c) * modifier(env, &t_names).max(0.0),
    }
    .trunc();
    let totem_max = match env.db.override_val(&[&t_max_key], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env
            .db
            .sum(ModType::Base, &t_max_names, &c)
            .min(MAX_RESIST_CAP),
    }
    .trunc();
    let totem_final = totem_total.min(totem_max).max(RESIST_FLOOR);
    out.set(&t_key, totem_final);
    out.set(&format!("{t_key}Total"), totem_total);
    out.set(
        &format!("{t_key}OverCap"),
        (totem_total - totem_max).max(0.0),
    );
    out.set(
        &format!("Missing{t_key}"),
        (totem_max - totem_final).max(0.0),
    );
}

/// Energy shield, armour, and evasion: `(base * inc * more)` of each slot and the global part,
/// plus the total base.
fn energy_shield_armour_evasion(
    env: &mut Env,
    doc: &BuildDocument,
    out: &mut CalcOutput,
    converted: &[Resource],
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    let c = cfg();
    let ward_share = body_armour_to_ward(env);
    let defences = [
        ("Armour", &["Armour", "ArmourAndEvasion", "Defences"][..]),
        ("Evasion", &["Evasion", "ArmourAndEvasion", "Defences"][..]),
        ("EnergyShield", &["EnergyShield", "Defences"][..]),
    ];
    for (name, mod_names) in defences {
        let Some(res) = conversion::find(converted, name) else {
            continue;
        };
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == name) {
            breakdown::capture_rating(b, env, doc, converted);
        }
        let raw = scaled_converted_defence(env, res, mod_names, mod_names, &c);
        let gear: f64 = env
            .gear
            .slots
            .iter()
            .map(|slot| {
                let kept = if slot.slot == "Body Armour" {
                    1.0 - ward_share
                } else {
                    1.0
                };
                match name {
                    "Armour" => slot.armour * kept,
                    "Evasion" => slot.evasion * kept,
                    _ => slot.energy_shield,
                }
            })
            .sum();
        let value = match env.db.override_val(&[name], &c) {
            Some(ModValue::Number(n)) if name == "EnergyShield" => n,
            _ => round(raw).max(0.0),
        };
        out.set(name, value);
        // `PercentStat` tags read the output value, for example the ailment threshold share of
        // evasion.
        env.db.state.set_stat(name, value);
        out.set(&format!("Gear:{name}"), gear);
    }
    let energy_shield = out.number("EnergyShield").unwrap_or(0.0);
    out.set("MaximumEnergyShield", energy_shield);
    let armour_defense = env.db.max_val(&["ArmourDefense"], &c).unwrap_or(0.0) / 100.0;
    out.set("ArmourDefense", armour_defense);
    if armour_defense > 0.0 {
        out.set("RawArmourDefense", (1.0 + armour_defense) * 100.0);
    }
    if env.db.flag(&["CannotHaveES"], &c) {
        out.set("EnergyShield", 0.0);
    }
    env.db.state.set_stat("EnergyShield", energy_shield);
}

/// Action speed modifier (`calcs.actionSpeedMod`).
fn action_speed_mod(env: &Env) -> f64 {
    let c = cfg();
    let unaffected_by_slows = env.db.flag(&["UnaffectedBySlows"], &c);
    let increased = |name: &str| {
        if unaffected_by_slows {
            env.db
                .tabulate(Some(ModType::Inc), &[name], &c)
                .iter()
                .filter_map(|entry| entry.value.as_number())
                .filter(|value| *value > 0.0)
                .sum()
        } else {
            env.db.sum(ModType::Inc, &[name], &c)
        }
    };
    let chains_cap = env.misc.temporal_chains_effect_cap;
    let chains = increased("TemporalChainsActionSpeed").max(-chains_cap);
    let mut value = 1.0 + (chains + increased("ActionSpeed")) / 100.0;
    let minimum = env
        .db
        .max_val(&["MinimumActionSpeed"], &c)
        .unwrap_or_default();
    value = value.max(minimum / 100.0);
    if let Some(reduction) = env.db.max_val(&["MaximumActionSpeedReduction"], &c) {
        value = value.min((100.0 - reduction) / 100.0);
    }
    value
}

fn movement(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let speed = if let Some(ModValue::Number(n)) = env.db.override_val(&["MovementSpeed"], &c) {
        n
    } else {
        let base = 1.0 + env.db.sum(ModType::Base, &["MovementSpeed"], &c);
        let value = round_to(base * modifier(env, &["MovementSpeed"]), 3);
        if env.db.flag(&["MovementSpeedCannotBeBelowBase"], &c) {
            value.max(1.0)
        } else {
            value
        }
    };
    let action_speed = action_speed_mod(env);
    out.set("MovementSpeedMod", speed);
    out.set("ActionSpeedMod", action_speed);
    out.set(
        "EffectiveMovementSpeedMod",
        round_to(speed * action_speed, 3),
    );
}

fn scaled_converted_defence(
    env: &Env,
    res: &Resource,
    inc_names: &[&str],
    more_names: &[&str],
    c: &EvalConfig,
) -> f64 {
    let inc = env.db.sum(ModType::Inc, inc_names, c);
    let more = env.db.more(more_names, c);
    let mut total = res.global * (1.0 + inc / 100.0) * more + res.total;
    for (slot, base) in env.gear.slots.iter().zip(&res.per_slot) {
        let slot_cfg = EvalConfig {
            slot_name: Some(slot.slot.clone()),
            ..EvalConfig::default()
        };
        let slot_inc = env.db.sum(ModType::Inc, inc_names, &slot_cfg);
        let slot_more = env.db.more(more_names, &slot_cfg);
        total += base * (1.0 + slot_inc / 100.0) * slot_more;
    }
    total
}
