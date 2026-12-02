//! Blocking, suppression, dodge, avoidance, movement, and regeneration (`CalcDefence`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{cfg, flag};
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const DAMAGE_REDUCTION_CAP: f64 = 90.0;
const TEMPORAL_CHAINS_CAP: f64 = 75.0;
const BLOCK_CHANCE_CAP: f64 = 90.0;
const ES_RECHARGE_BASE: f64 = 2000.0 / 60.0 / 100.0;

/// Block cap (`data.misc.BlockChanceCap`).
fn block_cap(env: &Env<'_>) -> f64 {
    env.constants
        .and_then(|bundle| bundle.misc_const("BlockChanceCap"))
        .unwrap_or(BLOCK_CHANCE_CAP)
}

/// Block chance of attacks and spells with the amount over the cap.
struct Block {
    chance: f64,
    over_cap: f64,
}

fn attack_block(env: &Env<'_>, max: f64, shield: f64) -> Block {
    let cfg = cfg();
    if flag(env, "CannotBlockAttacks") {
        return Block {
            chance: 0.0,
            over_cap: 0.0,
        };
    }
    if flag(env, "MaxBlockIfNotBlockedRecently") {
        return Block {
            chance: max,
            over_cap: 0.0,
        };
    }
    let base = env
        .db
        .override_val(&["ReplaceShieldBlock"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(shield);
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let more = env.db.more(&["BlockChance"], &cfg);
    let total = round(
        (base + env.db.sum(ModType::Base, &["BlockChance"], &cfg)) * (1.0 + inc / 100.0) * more,
    );
    Block {
        chance: total.min(max),
        over_cap: (total - max).max(0.0),
    }
}

fn spell_block(env: &Env<'_>, max: f64, attack: &Block) -> Block {
    let cfg = cfg();
    if flag(env, "CannotBlockSpells") {
        return Block {
            chance: 0.0,
            over_cap: 0.0,
        };
    }
    if flag(env, "MaxSpellBlockIfNotBlockedRecently") {
        return Block {
            chance: max,
            over_cap: 0.0,
        };
    }
    if flag(env, "SpellBlockChanceIsBlockChance") {
        return Block {
            chance: attack.chance,
            over_cap: attack.over_cap,
        };
    }
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let more = env.db.more(&["BlockChance"], &cfg);
    let total =
        round(env.db.sum(ModType::Base, &["SpellBlockChance"], &cfg) * (1.0 + inc / 100.0) * more);
    Block {
        chance: total.min(max),
        over_cap: (total - max).max(0.0),
    }
}

fn apply_block_luck(chance: f64, rolls: i32, unexciting: bool) -> f64 {
    if rolls == 0 {
        return chance;
    }
    let p = chance / 100.0;
    if unexciting {
        (3.0 * p * p - 2.0 * p * p * p) * 100.0
    } else if rolls > 0 {
        (1.0 - (1.0 - p).powi(rolls + 1)) * 100.0
    } else {
        p.powi(rolls.abs()) * chance
    }
}

fn suppression_rolls(env: &Env<'_>, cfg: &EvalConfig) -> i32 {
    let mut rolls = 0;
    if env.db.flag(&["SpellSuppressionChanceIsLucky"], cfg) {
        rolls += 1;
    }
    if env.db.flag(&["SpellSuppressionChanceIsUnlucky"], cfg) {
        rolls -= 1;
    }
    if env.db.flag(&["ExtremeLuck"], cfg) {
        rolls *= 2;
    }
    if let Some(worst) = env.config.input_number("EHPUnluckyWorstOf")
        && (worst - 1.0).abs() > f64::EPSILON
    {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "worst-of roll counts are small integers"
        )]
        {
            rolls = -(worst / 2.0) as i32;
        }
    }
    rolls
}

#[derive(Clone, Copy)]
struct LuckParams {
    unexciting: bool,
    extreme: bool,
    worst_of: Option<f64>,
}

fn effective_block_chance(
    env: &Env<'_>,
    cfg: &EvalConfig,
    base: f64,
    kind: &str,
    luck: LuckParams,
) -> f64 {
    let mut rolls = 0;
    if env.db.flag(&[&format!("{kind}IsLucky")], cfg) {
        rolls += 1;
    }
    if env.db.flag(&[&format!("{kind}IsUnlucky")], cfg) {
        rolls -= 1;
    }
    if luck.extreme {
        rolls *= 2;
    }
    if let Some(worst) = luck.worst_of
        && (worst - 1.0).abs() > f64::EPSILON
    {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "worst-of roll counts are small integers"
        )]
        {
            rolls = -(worst / 2.0) as i32;
        }
    }
    apply_block_luck(base.max(0.0), rolls, luck.unexciting)
}

fn set_effective_blocks(env: &Env<'_>, cfg: &EvalConfig, raw: [f64; 4], out: &mut Poe1CalcOutput) {
    let luck = LuckParams {
        unexciting: flag(env, "Unexciting"),
        extreme: flag(env, "ExtremeLuck"),
        worst_of: env.config.input_number("EHPUnluckyWorstOf"),
    };
    let kinds = [
        ("BlockChance", "EffectiveBlockChance"),
        ("ProjectileBlockChance", "EffectiveProjectileBlockChance"),
        ("SpellBlockChance", "EffectiveSpellBlockChance"),
        (
            "SpellProjectileBlockChance",
            "EffectiveSpellProjectileBlockChance",
        ),
    ];
    let mut sum = 0.0;
    for ((mod_name, out_name), base) in kinds.into_iter().zip(raw) {
        let eff = effective_block_chance(env, cfg, base, mod_name, LuckParams { ..luck });
        out.set(out_name, eff);
        sum += eff;
    }
    out.set("EffectiveAverageBlockChance", sum / 4.0);
    out.set(
        "BlockEffect",
        100.0 - env.db.sum(ModType::Base, &["BlockEffect"], cfg),
    );
}

fn spell_suppression(env: &Env<'_>, cfg: &EvalConfig, out: &mut Poe1CalcOutput) -> f64 {
    let base_suppress = env.db.sum(ModType::Base, &["SpellSuppressionChance"], cfg);
    let total_suppress = env
        .db
        .override_val(&["SpellSuppressionChance"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(base_suppress);
    let supp_cap = env
        .constants
        .and_then(|c| c.misc_const("SuppressionChanceCap"))
        .unwrap_or(100.0);
    let supp_chance = total_suppress.min(supp_cap);
    let supp_effect_base = env
        .constants
        .and_then(|c| c.misc_const("SuppressionEffect"))
        .unwrap_or(40.0);
    let supp_effect =
        (supp_effect_base + env.db.sum(ModType::Base, &["SpellSuppressionEffect"], cfg)).max(0.0);
    let unexciting = flag(env, "Unexciting");
    let eff_supp = apply_block_luck(supp_chance, suppression_rolls(env, cfg), unexciting);
    out.set("SpellSuppressionChance", supp_chance);
    out.set(
        "SpellSuppressionChanceOverCap",
        (total_suppress - supp_cap).max(0.0),
    );
    out.set("SpellSuppressionEffect", supp_effect);
    out.set("EffectiveSpellSuppressionChance", eff_supp);
    base_suppress
}

fn dodge_and_avoidance(
    env: &Env<'_>,
    cfg: &EvalConfig,
    base_suppress: f64,
    out: &mut Poe1CalcOutput,
) {
    let dodge_cap = env
        .constants
        .and_then(|c| c.misc_const("DodgeChanceCap"))
        .unwrap_or(75.0);
    let atk_dodge = env
        .db
        .sum(ModType::Base, &["AttackDodgeChance"], cfg)
        .clamp(0.0, dodge_cap);
    let spell_dodge_base = env.db.sum(ModType::Base, &["SpellDodgeChance"], cfg)
        + if flag(env, "ConvertSpellSuppressionToSpellDodge") {
            base_suppress / 2.0
        } else {
            0.0
        };
    let spell_dodge_max = env
        .db
        .override_val(&["SpellDodgeChanceMax"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| env.db.sum(ModType::Base, &["SpellDodgeChanceMax"], cfg));
    let spell_dodge = spell_dodge_base.min(spell_dodge_max).max(0.0);
    out.set("AttackDodgeChance", atk_dodge);
    out.set("EffectiveAttackDodgeChance", atk_dodge);
    out.set("SpellDodgeChance", spell_dodge);
    out.set("EffectiveSpellDodgeChance", spell_dodge);

    let avoid_cap = env
        .constants
        .and_then(|c| c.misc_const("AvoidChanceCap"))
        .unwrap_or(75.0);
    for kind in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        let val = env
            .db
            .sum(ModType::Base, &[&format!("Avoid{kind}DamageChance")], cfg)
            .clamp(0.0, avoid_cap);
        out.set(&format!("Avoid{kind}DamageChance"), val);
    }
    out.set(
        "AvoidProjectilesChance",
        env.db
            .sum(ModType::Base, &["AvoidProjectilesChance"], cfg)
            .clamp(0.0, avoid_cap),
    );
    out.set(
        "AvoidAllDamageFromHitsChance",
        env.db
            .sum(ModType::Base, &["AvoidAllDamageFromHitsChance"], cfg)
            .clamp(0.0, avoid_cap),
    );
    out.set(
        "CritExtraDamageReduction",
        env.db
            .sum(ModType::Base, &["ReduceCritExtraDamage"], cfg)
            .clamp(0.0, 100.0),
    );
}

/// Sets block, spell block, dodge, avoidance, and spell suppression chances.
pub(super) fn blocking(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let cap = block_cap(env);
    let max = env
        .db
        .sum(ModType::Base, &["BlockChanceMax"], &cfg)
        .min(cap);
    let spell_max = if flag(env, "SpellBlockChanceMaxIsBlockChanceMax") {
        max
    } else {
        env.db
            .sum(ModType::Base, &["SpellBlockChanceMax"], &cfg)
            .min(cap)
    };
    let shield: f64 = ["Weapon 2", "Weapon 3"]
        .into_iter()
        .filter_map(|slot| env.item(slot)?.defences)
        .map(|d| d.block)
        .sum();
    let block = attack_block(env, max, shield);
    let spell = spell_block(env, spell_max, &block);
    let proj_inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let proj_more = env.db.more(&["BlockChance"], &cfg);
    let proj_extra = env.db.sum(ModType::Base, &["ProjectileBlockChance"], &cfg);
    let proj_block = if flag(env, "CannotBlockAttacks") {
        0.0
    } else {
        (block.chance + round(proj_extra * (1.0 + proj_inc / 100.0) * proj_more)).min(max)
    };
    let spell_proj_block = if flag(env, "CannotBlockSpells") {
        0.0
    } else if flag(env, "MaxSpellBlockIfNotBlockedRecently") {
        spell_max
    } else if flag(env, "SpellBlockChanceIsBlockChance") {
        proj_block
    } else {
        let spell_proj_extra = env
            .db
            .sum(ModType::Base, &["ProjectileSpellBlockChance"], &cfg);
        (spell.chance + spell_proj_extra * modifier(&env.db, &cfg, &["SpellBlockChance"]))
            .min(spell_max)
            .max(0.0)
    };
    out.set("BlockChanceMax", max);
    out.set("SpellBlockChanceMax", spell_max);
    out.set("ShieldBlockChance", shield);
    out.set("BlockChance", block.chance);
    out.set("ProjectileBlockChance", proj_block);
    out.set("SpellBlockChance", spell.chance);
    out.set("SpellProjectileBlockChance", spell_proj_block);
    out.set("BlockChanceOverCap", block.over_cap);
    out.set("SpellBlockChanceOverCap", spell.over_cap);
    env.db.state.set_stat("BlockChance", block.chance);
    env.db.state.set_stat("SpellBlockChance", spell.chance);

    set_effective_blocks(
        env,
        &cfg,
        [block.chance, proj_block, spell.chance, spell_proj_block],
        out,
    );
    let base_suppress = spell_suppression(env, &cfg, out);
    dodge_and_avoidance(env, &cfg, base_suppress, out);
}

/// Sets movement speed, action speed, and base damage reduction.
pub(super) fn misc(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let sum = |name: &str| env.db.sum(ModType::Base, &[name], &cfg);
    let inc = |name: &str| env.db.sum(ModType::Inc, &[name], &cfg);
    let chains = inc("TemporalChainsActionSpeed").max(-TEMPORAL_CHAINS_CAP);
    let action = (1.0 + (chains + inc("ActionSpeed")) / 100.0)
        .max(env.db.max_val(&["MinimumActionSpeed"], &cfg).unwrap_or(0.0) / 100.0);
    let mut movement = env
        .db
        .override_val(&["MovementSpeed"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| modifier(&env.db, &cfg, &["MovementSpeed"]));
    if flag(env, "MovementSpeedCannotBeBelowBase") {
        movement = movement.max(1.0);
    }
    out.set("ActionSpeedMod", action);
    out.set("MovementSpeedMod", movement);
    out.set("EffectiveMovementSpeedMod", movement * action);
    let dr_cap = env
        .db
        .override_val(&["DamageReductionMax"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| {
            env.constants
                .and_then(|c| c.misc_const("DamageReductionCap"))
                .unwrap_or(DAMAGE_REDUCTION_CAP)
        });
    out.set("DamageReductionMax", dr_cap);
    let elemental = sum("ElementalDamageReduction");
    for kind in ["Physical", "Fire", "Cold", "Lightning", "Chaos"] {
        let is_ele = matches!(kind, "Fire" | "Cold" | "Lightning");
        let base_dr = env
            .db
            .override_val(&[&format!("{kind}DamageReduction")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                let extra = if is_ele { elemental } else { 0.0 };
                (sum(&format!("{kind}DamageReduction")) + extra).clamp(0.0, dr_cap)
            });
        let when_hit = env
            .db
            .override_val(&[&format!("{kind}DamageReduction")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                (base_dr + sum(&format!("{kind}DamageReductionWhenHit"))).clamp(0.0, dr_cap)
            });
        out.set(&format!("Base{kind}DamageReduction"), base_dr);
        out.set(&format!("Base{kind}DamageReductionWhenHit"), when_hit);
    }
}

/// `<Resource>RecoveryRateMod`.
fn recovery_rate(env: &Env<'_>, resource: &str) -> f64 {
    if resource == "Life" && flag(env, "CannotRecoverLifeOutsideLeech") {
        return 1.0;
    }
    modifier(&env.db, &cfg(), &[&format!("{resource}RecoveryRate")])
}

/// Sets life, mana, and energy shield regeneration and energy shield recharge.
pub(super) fn regeneration(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    for (resource, key) in [
        ("Mana", "ManaRegen"),
        ("Life", "LifeRegen"),
        ("EnergyShield", "EnergyShieldRegen"),
    ] {
        let pool = out.stat(resource);
        let regen = if flag(env, &format!("No{key}")) || flag(env, &format!("CannotGain{resource}"))
        {
            0.0
        } else {
            let base = env.db.sum(ModType::Base, &[key], &cfg)
                + pool * env.db.sum(ModType::Base, &[&format!("{key}Percent")], &cfg) / 100.0;
            let inc = env.db.sum(ModType::Inc, &[key], &cfg);
            let regen = base * (1.0 + inc / 100.0) * env.db.more(&[key], &cfg);
            round(regen * recovery_rate(env, resource) * 10.0) / 10.0
        };
        out.set(key, regen);
    }
    let recharge = if flag(env, "NoEnergyShieldRecharge") || flag(env, "CannotGainEnergyShield") {
        0.0
    } else {
        let inc = env.db.sum(ModType::Inc, &["EnergyShieldRecharge"], &cfg);
        let more = env.db.more(&["EnergyShieldRecharge"], &cfg);
        let base = env
            .db
            .override_val(&["EnergyShieldRecharge"], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or(ES_RECHARGE_BASE);
        let recharge = out.stat("EnergyShield") * base * (1.0 + inc / 100.0) * more;
        round(recharge * recovery_rate(env, "EnergyShield"))
    };
    out.set("EnergyShieldRecharge", recharge);
}
