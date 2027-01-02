//! Attributes, pools, resistances, and defenses (`CalcPerform.lua` and `CalcDefence.lua`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use self::attributes::attributes;
pub(super) use self::attributes::set_devotion_and_tribute;
use self::resistances::resistances;
use super::breakdown::calcs::defense as calcs;
use super::breakdown::defense as breakdown;
use super::conversion::{self, Resource};
use super::output::CalcOutput;
use super::setup::Env;

mod armor_items;
mod attributes;
mod block;
pub(super) mod reservation;
mod resistances;
mod runic_ward;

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

/// Computes `(charm_limit, empty_charms)` from `CharmLimit` and equipped charms. An inactive charm
/// still fills its slot.
pub(super) fn charm_limits(env: &Env) -> (f64, f64) {
    let c = cfg();
    let charm_limit = match env.db.override_val(&["CharmLimit"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &["CharmLimit"], &c),
    }
    .min(6.0);
    let equipped = u32::try_from(env.gear.equipped_charms.len()).unwrap_or(u32::MAX);
    let empty_charms = (charm_limit - f64::from(equipped)).max(0.0);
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

/// Runs the setup stage of the player: attributes, pools, resistances, and defenses.
pub(super) fn calculate(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    out: &mut CalcOutput,
    breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    let reserve = |env: &mut Env, out: &mut CalcOutput| {
        reservation::calculate(env, doc, data, constants, out);
    };
    calculate_actor(env, doc, reserve, out, breakdown);
}

/// Runs the setup stage of a minion. The skills of a minion do not reserve.
pub(super) fn calculate_minion(env: &mut Env, doc: &BuildDocument, out: &mut CalcOutput) {
    calculate_actor(env, doc, reservation::calculate_minion, out, None);
}

/// Sets the maximum life for the buffs that depend on it (`CalcPerform.lua:3391`).
pub(super) fn set_early_life(env: &mut Env) {
    let life = attributes::early_life(env);
    env.db.state.set_stat("Life", life);
}

/// Maximum life of a minion.
pub(super) fn life(env: &mut Env) -> f64 {
    let mut out = CalcOutput::default();
    attributes(env, &mut out, None);
    pools(env, &mut out, None);
    out.number("Life").unwrap_or(0.0)
}

fn calculate_actor(
    env: &mut Env,
    doc: &BuildDocument,
    reserve: impl Fn(&mut Env, &mut CalcOutput),
    out: &mut CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    attributes(env, out, breakdown.as_deref_mut());
    armor_items::item_armor_stats(env, out);
    super::ehp::emit_pre_defense_gear(env, out);
    let (_, empty_charms) = charm_limits(env);
    env.db.state.set_stat("EmptyCharms", empty_charms);
    let warcry = warcry_power(env);
    env.db.state.set_multiplier("WarcryPower", warcry);
    runic_ward::convert_body_armor_to_ward(env);
    // Pools and reservations first, so that `per Spirit`, `Low<Pool>`, and similar mods see them.
    pools(env, out, None);
    reserve(env, out);
    let reserved_from = pool_sizes(out);
    resistances(env, out, breakdown.as_deref_mut());
    share_limits(env, out);
    // A conversion can depend on a resistance, and it changes the pools.
    let converted = conversion::convert(env);
    pools(env, out, None);
    energy_shield_armor_evasion(env, doc, out, &converted, breakdown.as_deref_mut());
    pools(env, out, breakdown.as_deref_mut());
    if pool_sizes(out) != reserved_from {
        reserve(env, out);
        share_limits(env, out);
    }
    if let Some(b) = out.breakdown() {
        calcs::slots::slots(b, env, &converted, |slot| {
            super::items::colored_item_name(doc, slot, env.weapon_set, &env.parser)
        });
    }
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
    runic_ward::ward(env, out, &converted);
}

/// Maximum life, mana, and spirit.
fn pool_sizes(out: &CalcOutput) -> [Option<f64>; 3] {
    ["Life", "Mana", "Spirit"].map(|pool| out.number(pool))
}

/// Lets modifiers read the resistances and the reservations.
fn share_limits(env: &mut Env, out: &CalcOutput) {
    for (name, value) in &out.numbers {
        if ["Resist", "Reserved", "Unreserved"]
            .iter()
            .any(|part| name.contains(part))
        {
            env.db.state.set_stat(name, *value);
        }
    }
}

/// Maximum of the pool `res`, with its modifiers.
fn pool(db: &dyn ModStore, res: &str, ignore_override: bool) -> calcs::pools::Pool {
    let c = cfg();
    let convert = db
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
    let mut pool = calcs::pools::Pool {
        base: db.sum(ModType::Base, &[res], &c),
        extra: db.sum(ModType::Base, &[&format!("Extra{res}")], &c),
        total: db.sum(ModType::Base, &[&format!("{res}Total")], &c),
        inc: db.sum(ModType::Inc, &[res], &c),
        more: db.more(&[res], &c),
        conv: convert,
        value: 0.0,
    };
    let min = if res == "Spirit" { 0.0 } else { 1.0 };
    let override_val = (!ignore_override)
        .then(|| db.override_val(&[res], &c))
        .flatten();
    pool.value = match override_val {
        Some(ModValue::Number(n)) => n,
        _ => round(
            (pool.base * (1.0 - convert / 100.0) + pool.extra)
                * (1.0 + pool.inc / 100.0)
                * pool.more
                + pool.total,
        )
        .max(min),
    };
    pool
}

/// Life, mana, and spirit (`calcs.doActorLifeManaSpirit`).
fn pools(
    env: &mut Env,
    out: &mut CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    let chaos_inoculation = env.db.flag(&["ChaosInoculation"], &cfg());
    out.set_flag("ChaosInoculation", chaos_inoculation);
    for res in ["Life", "Mana", "Spirit"] {
        let c = cfg();
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == res) {
            breakdown::capture_pool(b, env, res, &c);
        }
        // Apply Chaos Inoculation after computing Life so thresholds read pre-CI Life.
        let pool = pool(&env.db, res, res == "Life" && chaos_inoculation);
        if let Some(b) = out.breakdown() {
            calcs::pools::pool(b, res, &pool);
        }
        out.set(res, pool.value);
    }
    let life_before_ci = out.number("Life").unwrap_or(0.0);
    out.set("LifeBeforeChaosInoculation", life_before_ci);
    env.db
        .state
        .set_stat("LifeBeforeChaosInoculation", life_before_ci);
    if chaos_inoculation {
        out.set("Life", 1.0);
        if let Some(b) = out.breakdown() {
            b.entry("Life")
                .lines
                .push("= 1 ^8(Chaos Inoculation)".to_owned());
        }
        env.db.state.set_condition("FullLife", true);
    }
    for name in ["Life", "Mana", "Spirit"] {
        env.db.state.set_stat(name, out.number(name).unwrap_or(0.0));
    }
}

/// Energy shield, armor, and evasion: `(base * inc * more)` of each slot and the global part,
/// plus the total base.
fn energy_shield_armor_evasion(
    env: &mut Env,
    doc: &BuildDocument,
    out: &mut CalcOutput,
    converted: &[Resource],
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) {
    let c = cfg();
    let ward_share = runic_ward::body_armor_to_ward(env);
    let defenses = [
        ("Armour", &["Armour", "ArmourAndEvasion", "Defences"][..]),
        ("Evasion", &["Evasion", "ArmourAndEvasion", "Defences"][..]),
        ("EnergyShield", &["EnergyShield", "Defences"][..]),
    ];
    for (name, mod_names) in defenses {
        let Some(res) = conversion::find(converted, name) else {
            continue;
        };
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == name) {
            breakdown::capture_rating(b, env, doc, converted);
        }
        let raw = scaled_converted_defense(env, res, mod_names, mod_names, &c);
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
                    "Armour" => slot.armor * kept,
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
    let armor_defense = env.db.max_val(&["ArmourDefense"], &c).unwrap_or(0.0) / 100.0;
    out.set("ArmourDefense", armor_defense);
    if armor_defense > 0.0 {
        out.set("RawArmourDefense", (1.0 + armor_defense) * 100.0);
    }
    if env.db.flag(&["CannotHaveES"], &c) {
        out.set("EnergyShield", 0.0);
    }
    env.db.state.set_stat("EnergyShield", energy_shield);
    env.db.state.set_stat("MaximumEnergyShield", energy_shield);
}

/// Action speed modifier (`calcs.actionSpeedMod`).
pub(in crate::calc) fn action_speed_mod(db: &ModDB<'_>, chains_cap: f64) -> f64 {
    let c = cfg();
    let unaffected_by_slows = db.flag(&["UnaffectedBySlows"], &c);
    let increased = |name: &str| {
        if unaffected_by_slows {
            db.tabulate(Some(ModType::Inc), &[name], &c)
                .iter()
                .filter_map(|entry| entry.value.as_number())
                .filter(|value| *value > 0.0)
                .sum()
        } else {
            db.sum(ModType::Inc, &[name], &c)
        }
    };
    let chains = increased("TemporalChainsActionSpeed").max(-chains_cap);
    let mut value = 1.0 + (chains + increased("ActionSpeed")) / 100.0;
    let minimum = db.max_val(&["MinimumActionSpeed"], &c).unwrap_or_default();
    value = value.max(minimum / 100.0);
    if let Some(reduction) = db.max_val(&["MaximumActionSpeedReduction"], &c) {
        value = value.min((100.0 - reduction) / 100.0);
    }
    value
}

fn movement(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let speed = if let Some(ModValue::Number(n)) = env.db.override_val(&["MovementSpeed"], &c) {
        n
    } else if env.has_flag("MovementSpeedEqualHighestLinkedPlayers")
        && let Some(speed) = env.party_member.stat("MovementSpeedMod")
    {
        speed
    } else {
        let base = 1.0 + env.db.sum(ModType::Base, &["MovementSpeed"], &c);
        let value = round_to(base * modifier(env, &["MovementSpeed"]), 3);
        if env.db.flag(&["MovementSpeedCannotBeBelowBase"], &c) {
            value.max(1.0)
        } else {
            value
        }
    };
    let action_speed = action_speed_mod(&env.db, env.misc.temporal_chains_effect_cap);
    out.set("MovementSpeedMod", speed);
    out.set("ActionSpeedMod", action_speed);
    let effective = round_to(speed * action_speed, 3);
    out.set("EffectiveMovementSpeedMod", effective);
    if let Some(b) = out.breakdown() {
        calcs::recovery::movement_speed(b, speed, action_speed, effective);
    }
}

fn scaled_converted_defense(
    env: &Env,
    res: &Resource,
    inc_names: &[&str],
    more_names: &[&str],
    c: &EvalConfig,
) -> f64 {
    // Upstream adds the slots in this order and the global part last (`CalcDefence.lua:1445-1453`).
    // The order changes the rounding of the sum.
    let mut slots: Vec<_> = env.gear.slots.iter().zip(&res.per_slot).collect();
    slots.sort_by_key(|(slot, _)| {
        DEFENSE_SLOTS
            .iter()
            .position(|name| *name == slot.slot)
            .unwrap_or(DEFENSE_SLOTS.len())
    });
    let mut total = 0.0;
    for (slot, base) in slots {
        let slot_cfg = EvalConfig {
            slot_name: Some(slot.slot.clone()),
            ..EvalConfig::default()
        };
        let slot_inc = env.db.sum(ModType::Inc, inc_names, &slot_cfg);
        let slot_more = env.db.more(more_names, &slot_cfg);
        total += base * (1.0 + slot_inc / 100.0) * slot_more;
    }
    let inc = env.db.sum(ModType::Inc, inc_names, c);
    let more = env.db.more(more_names, c);
    total + res.global * (1.0 + inc / 100.0) * more + res.total
}

/// The slots of the defenses of the player, in the order of upstream.
const DEFENSE_SLOTS: [&str; 6] = [
    "Helmet",
    "Gloves",
    "Boots",
    "Body Armour",
    "Weapon 2",
    "Weapon 3",
];
