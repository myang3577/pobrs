//! Core offence of the main skill (`CalcOffence.lua` and `CalcActiveSkill.lua` upstream):
//! skill flags, speed, cooldowns, crossbow reload, hit chance, critical strikes, dual-wield
//! combining, ailments, `DoT`, and `FullDPS`.

mod ailments;
mod dot;
mod mechanics;
mod skill_cfg;

use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use self::dot::{DotPassInputs, SkillSummary, calculate_ailments_and_dots, cull_multiplier};
use self::mechanics::{
    ReloadStats, SpeedInput, apply_crossbow_ammo_mods, attack_hit_chance, base_damage, build_enemy,
    compute_cooldown, crit_chance, crit_multiplier, crossbow_reload, is_self_cast, speed,
    unarmed_weapon,
};
use self::skill_cfg::{is_ranged_weapon, skill_cfg};
use super::damage::{self, Damage, Enemy, HitPass, TYPES};
use super::items::Weapon;
use super::output::CalcOutput;
use super::setup::Env;
use super::skill::{self, MainSkill, SkillSetup};

/// Highest server tick rate in actions per second (`data.misc.ServerTickRate`).
const SERVER_TICK_RATE: f64 = 30.303_030_303_030_3;

/// Evaluated offence stats for one weapon/spell hand pass.
#[derive(Debug, Clone)]
struct HandResult {
    pub cfg: EvalConfig,
    pub hits: HitPass,
    pub acc_hit_chance: f64,
    pub hit_chance: f64,
    pub speed: f64,
    pub cast_rate: f64,
    pub hit_time: f64,
    pub cooldown: Option<f64>,
    pub crit_chance: f64,
    pub crit_multiplier: f64,
    pub average_hit: f64,
    pub average_damage: f64,
    pub dps_multiplier: f64,
    pub total_dps: f64,
    pub reload: Option<ReloadStats>,
    pub base_dmg: Damage,
    pub summed_dmg: Damage,
}

struct PassContext<'a> {
    env: &'a Env,
    db: &'a ModDB<'a>,
    main: &'a MainSkill<'a>,
    setup: &'a SkillSetup,
    level_def: Option<&'a SkillLevelDef>,
    group_slot: Option<&'a str>,
    enemy: &'a Enemy<'a>,
    action_speed: f64,
    tick_rate: f64,
    is_trap_or_mine: bool,
}

struct CombinedHandStats {
    hit_chance: f64,
    acc_hit_chance: f64,
    speed: f64,
    cast_rate: f64,
    crit_chance: f64,
    crit_multiplier: f64,
    average_hit: f64,
    average_damage: f64,
    total_dps: f64,
    dps_multiplier: f64,
}

fn record_base_damage(out: &mut CalcOutput, base: &Damage, summed: &Damage) {
    TYPES
        .iter()
        .zip(base.iter().zip(summed.iter()))
        .for_each(|(kind, (raw, conv))| {
            out.set(&format!("{kind}MinBase"), raw.0);
            out.set(&format!("{kind}MaxBase"), raw.1);
            out.set(&format!("{kind}SummedMinBase"), conv.0);
            out.set(&format!("{kind}SummedMaxBase"), conv.1);
        });
}

fn eval_hand_speed(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
) -> (f64, Option<f64>, Option<ReloadStats>) {
    let repeats = 1.0 + ctx.db.sum(ModType::Base, &["RepeatCount"], cfg);
    let mut spd = speed(
        &SpeedInput {
            skill: ctx.main.skill,
            weapon,
            attack_multiplier: ctx.level_def.and_then(|l| l.attack_speed_multiplier),
            action_speed: ctx.action_speed,
            tick_rate: ctx.tick_rate,
            channelled: ctx.setup.types.contains("Channel"),
            self_cast: is_self_cast(ctx.setup),
            repeats,
        },
        ctx.db,
        cfg,
    );
    let cooldown = compute_cooldown(ctx.db, cfg, ctx.setup, ctx.level_def, ctx.tick_rate);
    if let Some(cd) = cooldown
        && !ctx.db.flag(&["CooldownDoesNotLimitSkillSpeed"], cfg)
    {
        spd = spd.min(repeats / cd);
    }
    if !ctx.setup.types.contains("Channel") {
        spd = spd.min(ctx.tick_rate * repeats);
    }
    let reload = crossbow_reload(ctx.db, cfg, weapon, ctx.setup, spd);
    if let Some(r) = &reload
        && r.chance_no_consume < 100.0
    {
        let total = r.total_firing_time + r.effective_reload_time;
        if total > 0.0 {
            spd = r.effective_bolt_count / total;
        }
    }
    (spd, cooldown, reload)
}

fn eval_hand_pass(
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand_cond: Option<&str>,
) -> HandResult {
    let cfg = skill_cfg(
        ctx.main.skill,
        ctx.setup,
        weapon,
        hand_cond,
        ctx.group_slot.map(str::to_owned),
    );
    let is_attack = cfg.flags.contains(ModFlags::ATTACK);
    let (spd, cooldown, reload) = eval_hand_speed(ctx, &cfg, weapon);
    let cast_rate = spd;
    let time = if spd > 0.0 { 1.0 / spd } else { 0.0 };

    let (acc_hit_chance, hit_chance) = if is_attack {
        attack_hit_chance(ctx.env, ctx.db, &cfg)
    } else {
        (100.0, 100.0)
    };
    let base_crit = if is_attack {
        weapon.map_or(0.0, |w| w.crit_chance)
    } else {
        ctx.level_def.and_then(|l| l.crit_chance).unwrap_or(0.0)
    };
    let crit_chance = crit_chance(ctx.env, ctx.db, &cfg, base_crit) * acc_hit_chance / 100.0;
    let crit_multiplier = crit_multiplier(ctx.env, ctx.db, &cfg);

    let skill_base = base_damage(
        ctx.db,
        &cfg,
        ctx.setup,
        ctx.level_def.and_then(|l| l.base_multiplier),
        weapon,
    );
    let tables = damage::tables(ctx.db, &cfg);
    let summed = damage::summed(&skill_base, &tables);
    let modified = damage::modified(ctx.db, &cfg, &summed);
    let hits = damage::evaluate_hits(
        ctx.db,
        &cfg,
        ctx.enemy,
        &modified,
        crit_multiplier,
        ctx.is_trap_or_mine,
    );
    let average_hit = hits.crit_mitigated * crit_chance / 100.0
        + hits.normal_mitigated * (1.0 - crit_chance / 100.0);
    let average_damage = average_hit * hit_chance / 100.0;
    let dps_multiplier =
        ctx.setup.data.get("dpsMultiplier").copied().unwrap_or(1.0) * ctx.db.more(&["DPS"], &cfg);
    let total_dps = average_damage * spd * dps_multiplier;

    HandResult {
        cfg,
        hits,
        acc_hit_chance,
        hit_chance,
        speed: spd,
        cast_rate,
        hit_time: time,
        cooldown,
        crit_chance,
        crit_multiplier,
        average_hit,
        average_damage,
        dps_multiplier,
        total_dps,
        reload,
        base_dmg: skill_base,
        summed_dmg: summed,
    }
}

fn combine_hand_passes(passes: &[HandResult], combines_hits: bool) -> CombinedHandStats {
    if passes.len() == 2 {
        let (a, b) = (&passes[0], &passes[1]);
        let spd = if a.speed == 0.0 || b.speed == 0.0 {
            0.0
        } else {
            2.0 / (1.0 / a.speed + 1.0 / b.speed)
        };
        let crit = if combines_hits {
            a.crit_chance + b.crit_chance - a.crit_chance * b.crit_chance / 100.0
        } else {
            f64::midpoint(a.crit_chance, b.crit_chance)
        };
        let dps_div = if combines_hits { 1.0 } else { 2.0 };
        return CombinedHandStats {
            hit_chance: f64::midpoint(a.hit_chance, b.hit_chance),
            acc_hit_chance: f64::midpoint(a.acc_hit_chance, b.acc_hit_chance),
            speed: spd,
            cast_rate: spd,
            crit_chance: crit,
            crit_multiplier: f64::midpoint(a.crit_multiplier, b.crit_multiplier),
            average_hit: (a.average_hit + b.average_hit) / dps_div,
            average_damage: (a.average_damage + b.average_damage) / dps_div,
            total_dps: (a.total_dps + b.total_dps) / dps_div,
            dps_multiplier: (a.dps_multiplier + b.dps_multiplier) / dps_div,
        };
    }
    let a = &passes[0];
    CombinedHandStats {
        hit_chance: a.hit_chance,
        acc_hit_chance: a.acc_hit_chance,
        speed: a.speed,
        cast_rate: a.cast_rate,
        crit_chance: a.crit_chance,
        crit_multiplier: a.crit_multiplier,
        average_hit: a.average_hit,
        average_damage: a.average_damage,
        total_dps: a.total_dps,
        dps_multiplier: a.dps_multiplier,
    }
}

fn record_hand_outputs(
    o: &mut CalcOutput,
    db: &ModDB<'_>,
    passes: &[HandResult],
    comb: &CombinedHandStats,
    is_attack: bool,
) {
    o.set("HitChance", comb.hit_chance);
    o.set("AccuracyHitChance", comb.acc_hit_chance);
    o.set("Speed", comb.speed);
    o.set(
        "Time",
        if comb.speed > 0.0 {
            1.0 / comb.speed
        } else {
            0.0
        },
    );
    if let Some(cd) = passes[0].cooldown {
        o.set("Cooldown", cd);
    }
    if !is_attack {
        o.set("CastRate", comb.cast_rate);
        let acc_cfg = EvalConfig::default();
        o.set("Accuracy", db.combine(&["Accuracy"], &acc_cfg));
    }
    o.set("CritChance", comb.crit_chance);
    o.set("CritMultiplier", comb.crit_multiplier);
    o.set(
        "CritEffect",
        1.0 + comb.crit_chance / 100.0 * (comb.crit_multiplier - 1.0),
    );
    if let Some(r) = passes[0].reload {
        o.set("FiringRate", r.firing_rate);
        o.set("BoltCount", r.bolt_count);
        o.set("EffectiveBoltCount", r.effective_bolt_count);
        o.set("TotalFiringTime", r.total_firing_time);
        o.set("ReloadRate", r.reload_rate);
        o.set("ReloadTime", r.reload_time);
        o.set("EffectiveReloadTime", r.effective_reload_time);
        o.set("ChanceToNotConsumeAmmo", r.chance_no_consume);
        o.set("ChanceToReloadInstantly", r.chance_instant);
    }
    record_base_damage(o, &passes[0].base_dmg, &passes[0].summed_dmg);
    o.set("AverageHit", comb.average_hit);
    o.set("AverageDamage", comb.average_damage);
    o.set("TotalDPS", comb.total_dps);
}

fn prepare_skill_setup<'a>(
    env: &'a Env,
    main: &MainSkill<'_>,
    main_weapon: &Weapon,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> (ModDB<'a>, SkillSetup, u32) {
    let base_setup = SkillSetup {
        types: main.skill.skill_types.iter().cloned().collect(),
        ..SkillSetup::default()
    };
    let mut base_db = env.with_enemy();
    let base_cfg = skill_cfg(
        main.skill,
        &base_setup,
        Some(main_weapon),
        None,
        group_slot.map(str::to_owned),
    );
    let level_bonus = base_db.sum(ModType::Base, &["GemLevel"], &base_cfg);
    let setup = skill::build(main, data, constants, level_bonus);
    let _ = setup.stat_set_index;
    base_db.add_list(&setup.mods);
    apply_crossbow_ammo_mods(main, data, constants, level_bonus, &mut base_db);
    let level = skill::gem_level(
        main.skill,
        main.gem,
        level_bonus + setup.support_level_bonus,
    );
    (base_db, setup, level)
}

fn evaluate_skill(
    env: &Env,
    main: &MainSkill<'_>,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
    mut out: Option<&mut CalcOutput>,
) -> SkillSummary {
    let unarmed = unarmed_weapon(env, constants);
    let main_weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (base_db, setup, level) =
        prepare_skill_setup(env, main, main_weapon, group_slot, data, constants);
    let level_def = main.skill.levels.iter().find(|l| l.level == level);
    let is_trap_or_mine = setup.skill_flags.contains("trap")
        || setup.skill_flags.contains("mine")
        || setup.types.contains("Trap")
        || setup.types.contains("Mine");
    let enemy = build_enemy(env, constants);

    let mh_cfg = skill_cfg(
        main.skill,
        &setup,
        Some(main_weapon),
        Some("MainHandAttack"),
        group_slot.map(str::to_owned),
    );
    let is_attack = mh_cfg.flags.contains(ModFlags::ATTACK);
    let dual_wield = is_attack
        && env.gear.weapon.is_some()
        && env.gear.offhand.is_some()
        && !setup.types.contains("MainHandOnly")
        && !setup.skill_flags.contains("forceMainHand")
        && !is_ranged_weapon(&main_weapon.kind);

    let pass_ctx = PassContext {
        env,
        db: &base_db,
        main,
        setup: &setup,
        level_def,
        group_slot,
        enemy: &enemy,
        action_speed,
        tick_rate: env.misc("ServerTickRate", SERVER_TICK_RATE),
        is_trap_or_mine,
    };
    let mut passes = vec![eval_hand_pass(
        &pass_ctx,
        Some(main_weapon),
        is_attack.then_some("MainHandAttack"),
    )];
    if dual_wield && let Some(offhand) = &env.gear.offhand {
        passes.push(eval_hand_pass(
            &pass_ctx,
            Some(offhand),
            Some("OffHandAttack"),
        ));
    }

    let combines_hits = setup
        .data
        .get("combinesHitsWhenDualWielding")
        .is_some_and(|v| *v != 0.0);
    let show_average = setup.data.get("showAverage").is_some_and(|v| *v != 0.0)
        && passes[0].reload.is_none()
        && passes[0].cooldown.is_none();
    let comb = combine_hand_passes(&passes, combines_hits);
    let hit_rate = comb.hit_chance / 100.0 * comb.speed * comb.dps_multiplier;
    let cull_mult = cull_multiplier(
        env,
        &base_db,
        &passes[0].cfg,
        comb.crit_chance,
        hit_rate,
        constants,
    );

    if let Some(o) = out.as_deref_mut() {
        record_hand_outputs(o, &base_db, &passes, &comb, is_attack);
    }

    let dot_inputs = DotPassInputs {
        env,
        db: &base_db,
        cfg: &passes[0].cfg,
        setup: &setup,
        enemy: &enemy,
        constants,
        passes: &passes,
        combines_hits,
        show_average,
        average_damage: comb.average_damage,
        total_dps: comb.total_dps,
        cull_mult,
    };
    calculate_ailments_and_dots(&dot_inputs, out)
}

/// Calculates main skill offence and `FullDPS` across included skill groups.
pub(super) fn calculate(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    out: &mut CalcOutput,
) {
    super::buffs::reserve_spirit(env, doc, data, constants, out);
    let action_speed = out.number("ActionSpeedMod").unwrap_or(1.0);
    if let Some(main) = skill::find_main_skill(doc, data).or_else(|| skill::default_attack(data)) {
        let slot = skill::active_groups(doc)
            .into_iter()
            .find(|g| {
                main.gem
                    .is_some_and(|mg| g.gems.iter().any(|cand| std::ptr::eq(cand, mg)))
            })
            .and_then(|g| g.slot.as_deref());
        evaluate_skill(env, &main, slot, data, constants, action_speed, Some(out));
    }

    let (full_dps, full_dot_dps) = compute_full_dps(env, doc, data, constants, action_speed);
    out.set("FullDPS", full_dps);
    out.set("FullDotDPS", full_dot_dps);
}

fn compute_full_dps(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
) -> (f64, f64) {
    let mut sum_hit_dps = 0.0;
    let mut max_bleed: f64 = 0.0;
    let mut max_ignite: f64 = 0.0;
    let mut max_burning: f64 = 0.0;
    let mut max_poison: f64 = 0.0;
    let mut max_caustic: f64 = 0.0;
    let mut sum_dot = 0.0;
    let mut best_cull: f64 = 1.0;

    for group in skill::active_groups(doc) {
        if !group.include_in_full_dps {
            continue;
        }
        let active_gems: Vec<(&SkillDef, &GemSpec)> = group
            .gems
            .iter()
            .filter(|g| g.enabled)
            .filter_map(|g| Some((skill::gem_skill(data, g).filter(|s| !s.is_support)?, g)))
            .collect();
        for (skill_def, gem) in active_gems {
            let count = f64::from(gem.count.max(1));
            let skill_entry = MainSkill {
                skill: skill_def,
                gem: Some(gem),
                group_gems: &group.gems,
            };
            let summary = evaluate_skill(
                env,
                &skill_entry,
                group.slot.as_deref(),
                data,
                constants,
                action_speed,
                None,
            );
            sum_hit_dps += summary.total_dps * count;
            max_bleed = max_bleed.max(summary.bleed_dps);
            max_ignite = max_ignite.max(summary.ignite_dps);
            max_burning = max_burning.max(summary.burning_ground_dps);
            max_poison = max_poison.max(summary.poison_dps);
            max_caustic = max_caustic.max(summary.caustic_ground_dps);
            if summary.dot_can_stack {
                sum_dot += summary.total_dot * count;
            } else {
                sum_dot += summary.total_dot;
            }
            best_cull = best_cull.max(summary.cull_multiplier);
        }
    }
    let full_dot = sum_dot + max_bleed + max_ignite + max_burning + max_poison + max_caustic;
    let full_dps = (sum_hit_dps + full_dot) * best_cull;
    (full_dps, full_dot)
}
