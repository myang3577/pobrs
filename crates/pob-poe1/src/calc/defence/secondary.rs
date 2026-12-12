//! Blocking, suppression, dodge, avoidance, movement, and base damage reduction (`CalcDefence`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{cfg, flag};
use crate::calc::breakdown::DefenceStage;
use crate::calc::breakdown::calcs::defence::avoidance;
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::{Env, NECROMANTIC_AEGIS};

const TEMPORAL_CHAINS_CAP: f64 = 75.0;

/// Block chance of attacks and spells with the amount over the cap.
#[derive(Clone, Copy)]
struct Block {
    chance: f64,
    over_cap: f64,
}

impl Block {
    /// A chance without an amount over the cap.
    fn fixed(chance: f64) -> Self {
        Self {
            chance,
            over_cap: 0.0,
        }
    }

    /// A chance of `total` that `max` caps.
    fn capped(total: f64, max: f64) -> Self {
        Self {
            chance: total.min(max),
            over_cap: (total - max).max(0.0),
        }
    }
}

/// Block chance of the shield, or the chance that replaces it (`baseBlockChance`).
fn base_block(env: &Env<'_>, shield: f64) -> f64 {
    env.db
        .override_val(&["ReplaceShieldBlock"], &cfg())
        .filter(|_| !env.keystones.iter().any(|name| name == NECROMANTIC_AEGIS))
        .and_then(|v| v.as_number())
        .unwrap_or(shield)
}

fn attack_block(env: &Env<'_>, max: f64, base: f64) -> Block {
    let cfg = cfg();
    if flag(env, "BlockAttackChanceIsEqualToPartyMember")
        && let Some(chance) = env.party_member.stat("BlockChance")
    {
        return Block::fixed(chance.min(max));
    }
    if flag(env, "MaxBlockIfNotBlockedRecently") {
        return Block::fixed(max);
    }
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let more = env.db.more(&["BlockChance"], &cfg);
    let total = round(
        (base + env.db.sum(ModType::Base, &["BlockChance"], &cfg)) * (1.0 + inc / 100.0) * more,
    );
    Block::capped(total, max)
}

/// Spell block chance before `CannotBlockSpells` applies.
fn spell_block(env: &Env<'_>, max: f64, attack: &Block) -> Block {
    let cfg = cfg();
    if flag(env, "MaxSpellBlockIfNotBlockedRecently") {
        return Block::fixed(max);
    }
    if flag(env, "SpellBlockChanceIsBlockChance") {
        return *attack;
    }
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let more = env.db.more(&["BlockChance"], &cfg);
    let total =
        round(env.db.sum(ModType::Base, &["SpellBlockChance"], &cfg) * (1.0 + inc / 100.0) * more);
    Block::capped(total, max)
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
    let effective = env.mode.effective();
    if effective && env.db.flag(&["SpellSuppressionChanceIsLucky"], cfg) {
        rolls += 1;
    }
    if effective && env.db.flag(&["SpellSuppressionChanceIsUnlucky"], cfg) {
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
    let effective = env.mode.effective();
    if effective && env.db.flag(&[&format!("{kind}IsLucky")], cfg) {
        rolls += 1;
    }
    if effective && env.db.flag(&[&format!("{kind}IsUnlucky")], cfg) {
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
    let block_effect = 100.0 - env.db.sum(ModType::Base, &["BlockEffect"], cfg);
    out.set("BlockEffect", block_effect);
    if block_effect != 0.0 {
        out.set_flag("ShowBlockEffect", true);
        out.set("DamageTakenOnBlock", 100.0 - block_effect);
    }
}

fn spell_suppression(env: &Env<'_>, cfg: &EvalConfig, out: &mut Poe1CalcOutput) -> f64 {
    let base_suppress = env.db.sum(ModType::Base, &["SpellSuppressionChance"], cfg);
    let total_suppress = env
        .db
        .override_val(&["SpellSuppressionChance"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(base_suppress);
    let misc = &env.constants.misc;
    let supp_cap = misc.suppression_chance_cap;
    let supp_chance = total_suppress.min(supp_cap);
    let supp_effect = (misc.suppression_effect
        + env.db.sum(ModType::Base, &["SpellSuppressionEffect"], cfg))
    .max(0.0);
    let unexciting = flag(env, "Unexciting");
    let eff_base = if env.enemy_db.flag(&["CannotBeSuppressed"], cfg) {
        0.0
    } else {
        supp_chance
    };
    let eff_supp = apply_block_luck(eff_base, suppression_rolls(env, cfg), unexciting);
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
    let dodge_cap = env.constants.misc.dodge_chance_cap;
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
    let dodge_factor = if env.enemy_db.flag(&["CannotBeDodged"], cfg) {
        0.0
    } else {
        1.0
    };
    if let Some(b) = out.breakdown() {
        let attack = env.db.sum(ModType::Base, &["AttackDodgeChance"], cfg);
        avoidance::dodge(b, "AttackDodgeChance", (attack, dodge_cap));
        avoidance::dodge(b, "SpellDodgeChance", (spell_dodge_base, spell_dodge_max));
    }
    out.set("AttackDodgeChance", atk_dodge);
    out.set("EffectiveAttackDodgeChance", atk_dodge * dodge_factor);
    out.set("SpellDodgeChance", spell_dodge);
    out.set("EffectiveSpellDodgeChance", spell_dodge * dodge_factor);

    let avoid_cap = env.constants.misc.avoid_chance_cap;
    let mut specific_type_avoidance = false;
    for kind in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        let val = env
            .db
            .sum(ModType::Base, &[&format!("Avoid{kind}DamageChance")], cfg)
            .clamp(0.0, avoid_cap);
        specific_type_avoidance |= val > 0.0;
        out.set(&format!("Avoid{kind}DamageChance"), val);
    }
    out.set_flag("specificTypeAvoidance", specific_type_avoidance);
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
            .min(100.0),
    );
}

/// Sets block, spell block, dodge, avoidance, and spell suppression chances.
pub(super) fn blocking(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(DefenceStage<'_>, &Env<'_>),
) {
    let cfg = cfg();
    let cap = env.constants.misc.block_chance_cap;
    let own_max = env
        .db
        .sum(ModType::Base, &["BlockChanceMax"], &cfg)
        .min(cap);
    let max = if flag(env, "MaximumBlockAttackChanceIsEqualToPartyMember") {
        env.party_member.stat("BlockChanceMax").unwrap_or(own_max)
    } else {
        own_max
    };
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
        // An empty `sum` is -0, which shows as `-0`.
        .fold(0.0, |total, block| total + block);
    env.db.state.set_stat("ShieldBlockChance", shield);
    capture(DefenceStage::AttackBlock, env);
    let base = base_block(env, shield);
    let block = attack_block(env, max, base);
    // Spell block can scale with the overcapped attack block.
    env.db.state.set_stat("BlockChanceOverCap", block.over_cap);
    env.db.state.set_stat("BlockChance", block.chance);
    capture(DefenceStage::SpellBlock, env);
    let spell = spell_block(env, spell_max, &block);
    if let Some(b) = out.breakdown() {
        avoidance::block(b, base, max, block.chance + block.over_cap);
        avoidance::spell_block(b, spell_max, spell.chance + spell.over_cap);
    }
    let spell = if flag(env, "CannotBlockSpells") {
        Block::fixed(0.0)
    } else {
        spell
    };
    let proj_inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let proj_more = env.db.more(&["BlockChance"], &cfg);
    let proj_extra = env.db.sum(ModType::Base, &["ProjectileBlockChance"], &cfg);
    let proj_block =
        (block.chance + round(proj_extra * (1.0 + proj_inc / 100.0) * proj_more)).min(max);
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
    // Upstream zeroes the attack block only after spell block used it.
    let cannot_block_attacks = flag(env, "CannotBlockAttacks");
    let (block_chance, proj_block) = if cannot_block_attacks {
        env.db.state.set_stat("BlockChance", 0.0);
        (0.0, 0.0)
    } else {
        (block.chance, proj_block)
    };
    out.set("BlockChanceMax", max);
    out.set("SpellBlockChanceMax", spell_max);
    out.set("ShieldBlockChance", shield);
    out.set("BlockChance", block_chance);
    out.set("ProjectileBlockChance", proj_block);
    out.set("SpellBlockChance", spell.chance);
    out.set("SpellProjectileBlockChance", spell_proj_block);
    out.set("BlockChanceOverCap", block.over_cap);
    out.set("SpellBlockChanceOverCap", spell.over_cap);
    env.db.state.set_stat("SpellBlockChance", spell.chance);

    set_effective_blocks(
        env,
        &cfg,
        [block_chance, proj_block, spell.chance, spell_proj_block],
        out,
    );
    capture(DefenceStage::Suppression, env);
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
        .or_else(|| {
            env.party_member
                .stat("MovementSpeedMod")
                .filter(|_| flag(env, "MovementSpeedEqualHighestLinkedPlayers"))
        })
        .unwrap_or_else(|| modifier(&env.db, &cfg, &["MovementSpeed"]));
    if flag(env, "MovementSpeedCannotBeBelowBase") {
        movement = movement.max(1.0);
    }
    out.set("ActionSpeedMod", action);
    out.set("MovementSpeedMod", movement);
    out.set("EffectiveMovementSpeedMod", movement * action);
    if let Some(b) = out.breakdown() {
        avoidance::movement_speed(b, movement, action);
    }
    let dr_cap = env
        .db
        .override_val(&["DamageReductionMax"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(env.constants.misc.damage_reduction_cap);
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
