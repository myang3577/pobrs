//! Attributes, pools, resistances, and defences (`CalcPerform.lua` and `CalcDefence.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

use super::conversion::{self, Resource};
use super::output::CalcOutput;
use super::setup::Env;

/// Lowest resistance (`data.misc.ResistFloor`).
const RESIST_FLOOR: f64 = -200.0;
/// Highest value of a maximum resistance (`data.misc.MaxResistCap`).
const MAX_RESIST_CAP: f64 = 90.0;
/// Highest value of the maximum block chance (`data.misc.BlockChanceCap`).
const BLOCK_CHANCE_CAP: f64 = 90.0;
/// Accuracy per dexterity (`data.misc.AccuracyPerDexBase`).
const ACCURACY_PER_DEX: f64 = 6.0;
/// Life per strength.
const LIFE_PER_STR: f64 = 2.0;
/// Mana per intelligence.
const MANA_PER_INT: f64 = 2.0;
/// Energy shield recharge per second, as a fraction of the maximum
/// (`data.misc.EnergyShieldRechargeBase`).
const ES_RECHARGE_BASE: f64 = 0.125;
/// Highest reduction of action speed by Temporal Chains in percent
/// (`data.misc.TemporalChainsEffectCap`).
const TEMPORAL_CHAINS_CAP: f64 = 75.0;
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

/// Runs the setup stage of the player: attributes, pools, resistances, and defences.
pub(super) fn calculate(env: &mut Env, out: &mut CalcOutput) {
    attributes(env, out);
    item_energy_shield_stats(env);
    // Pools first, so that `per Spirit` and similar mods see them. Conversion adds to them.
    pools(env, out);
    let converted = conversion::convert(env);
    pools(env, out);
    resistances(env, out);
    energy_shield_armour_evasion(env, out, &converted);
    block(env, out);
    movement(env, out);
    super::config::apply_arcane_surge(env);
    regeneration(env, out);
    recharge(env, out);
}

/// `EnergyShieldOn<slot>` of armour items, for `per Item Energy Shield on Equipped Body Armour`.
fn item_energy_shield_stats(env: &mut Env) {
    let double_body = env.db.flag(&["DoubleBodyArmourDefence"], &cfg());
    for slot in &env.gear.slots {
        let is_body = slot.slot == "Body Armour";
        let value = slot.energy_shield * if is_body && double_body { 2.0 } else { 1.0 };
        if value > 0.0 {
            let stat = format!("EnergyShieldOn{}", slot.slot);
            env.db.state.set_stat(&stat, value);
        }
    }
}

fn attributes(env: &mut Env, out: &mut CalcOutput) {
    for stat in ["Str", "Dex", "Int"] {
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
fn pools(env: &mut Env, out: &mut CalcOutput) {
    for res in ["Life", "Mana", "Spirit"] {
        let c = cfg();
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
    // Spirit is read again from the final database in `CalcPerform`, without the minimum of 1.
    out.set("Spirit", val(env, &["Spirit"]).floor());
    for name in ["Life", "Mana", "Spirit"] {
        env.db.state.set_stat(name, out.number(name).unwrap_or(0.0));
    }
}

/// Resistances and their maximums.
fn resistances(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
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
    }
}

/// Energy shield, armour, and evasion: `(base * inc * more)` of each slot and the global part,
/// plus the total base.
fn energy_shield_armour_evasion(env: &mut Env, out: &mut CalcOutput, converted: &[Resource]) {
    let c = cfg();
    let defences = [
        ("Armour", &["Armour", "ArmourAndEvasion", "Defences"][..]),
        ("Evasion", &["Evasion", "ArmourAndEvasion", "Defences"][..]),
        ("EnergyShield", &["EnergyShield", "Defences"][..]),
    ];
    for (name, mod_names) in defences {
        let Some(res) = conversion::find(converted, name) else {
            continue;
        };
        let inc = env.db.sum(ModType::Inc, mod_names, &c);
        let more = env.db.more(mod_names, &c);
        let mut raw = res.global * (1.0 + inc / 100.0) * more + res.total;
        for (slot, base) in env.gear.slots.iter().zip(&res.per_slot) {
            let slot_cfg = EvalConfig {
                slot_name: Some(slot.slot.clone()),
                ..EvalConfig::default()
            };
            let slot_inc = env.db.sum(ModType::Inc, mod_names, &slot_cfg);
            let slot_more = env.db.more(mod_names, &slot_cfg);
            raw += base * (1.0 + slot_inc / 100.0) * slot_more;
        }
        let gear: f64 = env
            .gear
            .slots
            .iter()
            .map(|slot| match name {
                "Armour" => slot.armour,
                "Evasion" => slot.evasion,
                _ => slot.energy_shield,
            })
            .sum();
        let value = match env.db.override_val(&[name], &c) {
            Some(ModValue::Number(n)) if name == "EnergyShield" => n,
            _ => round(raw).max(0.0),
        };
        out.set(name, value);
        out.set(&format!("Gear:{name}"), gear);
    }
    let energy_shield = out.number("EnergyShield").unwrap_or(0.0);
    out.set("MaximumEnergyShield", energy_shield);
    if env.db.flag(&["CannotHaveES"], &c) {
        out.set("EnergyShield", 0.0);
    }
    env.db.state.set_stat("EnergyShield", energy_shield);
}

fn effective_block_chance(env: &Env, base_chance: f64, block_type: &str) -> f64 {
    let c = cfg();
    let reduced = env.enemy_db.sum(ModType::Base, &["reduceEnemyBlock"], &c);
    let mut eff = (base_chance - reduced).max(0.0);
    let is_lucky = env.db.flag(&[&format!("{block_type}IsLucky")], &c);
    let is_unlucky = env.db.flag(&[&format!("{block_type}IsUnlucky")], &c);
    let worst_of = super::ehp::unlucky_worst_of(env);
    let mut luck =
        (if is_lucky { 2.0 } else { 1.0 }) / (if is_unlucky { 2.0 } else { 1.0 }) / worst_of;
    while (luck - 1.0).abs() > 1e-9 {
        if luck > 1.0 {
            luck /= 2.0;
            eff = (1.0 - (1.0 - eff / 100.0).powi(2)) * 100.0;
        } else {
            luck *= 2.0;
            eff = eff / 100.0 * eff;
        }
    }
    eff
}

fn block(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let cap = env.misc("BlockChanceCap", BLOCK_CHANCE_CAP);
    // The cap also limits an override.
    let max = match env.db.override_val(&["BlockChanceMax"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => {
            env.db.sum(ModType::Base, &["BaseBlockChanceMax"], &c)
                + env.db.sum(ModType::Base, &["BlockChanceMax"], &c)
        }
    }
    .min(cap);
    let shield = match env.db.override_val(&["ReplaceShieldBlock"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.gear.block_chance,
    };
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &c);
    let more = env.db.more(&["BlockChance"], &c);
    let (mut block, over_cap) = if env.db.flag(&["MaxBlockIfNotBlockedRecently"], &c) {
        (max, 0.0)
    } else {
        let base = shield + env.db.sum(ModType::Base, &["BlockChance"], &c);
        let total = round(base * (1.0 + inc / 100.0) * more);
        (total.min(max), (total - max).max(0.0))
    };
    let mut proj_block = (block
        + env.db.sum(ModType::Base, &["ProjectileBlockChance"], &c)
            * modifier(env, &["BlockChance"]))
    .min(max);

    let spell_max = if env.db.flag(&["SpellBlockChanceMaxIsBlockChanceMax"], &c) {
        max
    } else {
        match env.db.override_val(&["BlockChanceMax"], &c) {
            Some(ModValue::Number(n)) => n,
            _ => {
                env.db.sum(ModType::Base, &["BaseSpellBlockChanceMax"], &c)
                    + env.db.sum(ModType::Base, &["SpellBlockChanceMax"], &c)
            }
        }
        .min(cap)
    };
    let (mut spell_block, mut spell_proj_block, spell_over_cap) =
        if env.db.flag(&["MaxSpellBlockIfNotBlockedRecently"], &c) {
            (spell_max, spell_max, 0.0)
        } else if env.db.flag(&["SpellBlockChanceIsBlockChance"], &c) {
            (block, proj_block, over_cap)
        } else {
            let spell_base = env.db.sum(ModType::Base, &["SpellBlockChance"], &c);
            let spell_total = round(spell_base * (1.0 + inc / 100.0) * more);
            let sb = spell_total.min(spell_max);
            let so = (spell_total - spell_max).max(0.0);
            let spb = (sb
                + env
                    .db
                    .sum(ModType::Base, &["ProjectileSpellBlockChance"], &c)
                    * modifier(env, &["SpellBlockChance"]))
            .min(spell_max)
            .max(proj_block)
            .max(0.0);
            (sb, spb, so)
        };

    let cannot_be_blocked = env.enemy_db.flag(&["CannotBeBlocked"], &c);
    if env.db.flag(&["CannotBlockAttacks"], &c) || cannot_be_blocked {
        block = 0.0;
        proj_block = 0.0;
    }
    if env.db.flag(&["CannotBlockSpells"], &c) || cannot_be_blocked {
        spell_block = 0.0;
        spell_proj_block = 0.0;
    }

    out.set("BlockChanceMax", max);
    out.set("BlockChance", block);
    out.set("BlockChanceOverCap", over_cap);
    out.set("ProjectileBlockChance", proj_block);
    out.set("SpellBlockChanceMax", spell_max);
    out.set("SpellBlockChance", spell_block);
    out.set("SpellBlockChanceOverCap", spell_over_cap);
    out.set("SpellProjectileBlockChance", spell_proj_block);

    let eff_block = effective_block_chance(env, block, "BlockChance");
    let eff_proj = effective_block_chance(env, proj_block, "ProjectileBlockChance");
    let eff_spell = effective_block_chance(env, spell_block, "SpellBlockChance");
    let eff_spell_proj =
        effective_block_chance(env, spell_proj_block, "SpellProjectileBlockChance");
    out.set("EffectiveBlockChance", eff_block);
    out.set("EffectiveProjectileBlockChance", eff_proj);
    out.set("EffectiveSpellBlockChance", eff_spell);
    out.set("EffectiveSpellProjectileBlockChance", eff_spell_proj);
    out.set(
        "EffectiveAverageBlockChance",
        (eff_block + eff_proj + eff_spell + eff_spell_proj) / 4.0,
    );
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
    let chains_cap = env.misc("TemporalChainsEffectCap", TEMPORAL_CHAINS_CAP);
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

/// Life, mana, and energy shield regeneration and recharge.
fn regeneration(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    for res in ["Mana", "Life"] {
        let pool = out.number(res).unwrap_or(0.0);
        let regen_name = format!("{res}Regen");
        let percent_name = format!("{res}RegenPercent");
        let rate_names = [regen_name.as_str(), &format!("{res}RecoveryRate")];
        let regen = if env
            .db
            .flag(&[&format!("No{res}Regen"), &format!("CannotGain{res}")], &c)
        {
            0.0
        } else {
            let base = env.db.sum(ModType::Base, &[&regen_name], &c)
                + pool * env.db.sum(ModType::Base, &[&percent_name], &c) / 100.0;
            base * modifier(env, &rate_names)
        };
        out.set(&regen_name, (regen * 10.0).round() / 10.0);
    }
}

/// Energy shield recharge, or life recharge when life takes its place (`CalcDefence.lua`).
fn recharge(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    let to_life = env.db.flag(&["EnergyShieldRechargeAppliesToLife"], &c)
        && !env.db.flag(&["CannotRecoverLifeOutsideLeech"], &c);
    let to_energy_shield = !(to_life
        || env
            .db
            .flag(&["NoEnergyShieldRecharge", "CannotGainEnergyShield"], &c));
    let energy_shield_rate = modifier(env, &["EnergyShieldRecoveryRate"]);
    let life_rate = modifier(env, &["LifeRecoveryRate"]);
    out.set("EnergyShieldRecoveryRateMod", energy_shield_rate);
    out.set("LifeRecoveryRateMod", life_rate);
    let per_second = env.misc("EnergyShieldRechargeBase", ES_RECHARGE_BASE)
        * modifier(env, &["EnergyShieldRecharge"]);
    if to_life {
        let pool = out.number("Life").unwrap_or(0.0);
        out.set("LifeRecharge", round_to(pool * per_second * life_rate, 1));
    } else if to_energy_shield {
        let pool = out.number("EnergyShield").unwrap_or(0.0);
        out.set(
            "EnergyShieldRecharge",
            round_to(pool * per_second * energy_shield_rate, 1),
        );
    } else {
        out.set("EnergyShieldRecharge", 0.0);
    }
}
