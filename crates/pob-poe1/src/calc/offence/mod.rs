//! Core offence of the main skill: speed, accuracy, critical strikes, and hit damage
//! (`CalcOffence`). Linked support gems apply through the `SkillStatMap`. Damage over time,
//! ailments, and minions are not calculated. Dual wielding combines a main hand pass and an
//! off hand pass.

mod ailments;
mod conversion;
mod costs;
mod crit;
mod cull;
mod damage;
mod dot;
mod hit_misc;
mod leech;
mod mitigation;
mod skill;
mod skill_misc;
mod timing;
mod weapon_types;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use self::ailments::AilmentSummary;
use self::crit::{Crit, crit};
use self::skill::{MainSkill, SkillActor};
pub(in crate::calc) use self::skill_misc::{active_brands, totems_summoned};
use super::modlib::{self, hit_chance, modifier, round};
use super::output::Poe1CalcOutput;
use super::setup::Env;

const SERVER_TICK_RATE: f64 = 1.0 / 0.033;

fn speed(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    action: f64,
    totem_action: Option<f64>,
    timing: &timing::Timing,
) -> (f64, f64, f64) {
    let (cooldown, repeats) = (timing.cooldown, timing.repeats);
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let more = db.more(&["Speed"], cfg);
    let rate = round((1.0 + inc / 100.0) * more * 100.0) / 100.0;
    let base_time = skill.base_time(env);
    if base_time <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let raw_rate = 1.0
        / (base_time / rate + db.sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg));
    // Totems apply `TotemActionSpeed`; traps, mines, and triggers ignore player action speed.
    let self_cast = !skill.is_ground_skill() && !skill.has_type("Triggered");
    let cast_rate = if self_cast {
        raw_rate * action
    } else if let Some(totem) = totem_action {
        raw_rate * totem
    } else {
        raw_rate
    };
    let mut final_speed = cast_rate;
    if let Some(cd) = cooldown.filter(|c| *c > 0.0) {
        final_speed = final_speed.min(repeats / cd);
    }
    final_speed = final_speed.min(SERVER_TICK_RATE * repeats);
    let time = if final_speed == 0.0 {
        0.0
    } else {
        1.0 / final_speed
    };
    (final_speed, time, cast_rate)
}

/// Sets `Accuracy`, `AccuracyHitChance`, and `HitChance`. Returns the accuracy hit chance.
fn hit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let accuracy = |names: &[&str]| {
        let base = db.sum(ModType::Base, names, cfg);
        let inc = db.sum(ModType::Inc, names, cfg);
        (base * (1.0 + inc / 100.0) * db.more(names, cfg))
            .floor()
            .max(0.0)
    };
    // Upstream reports `Accuracy` for spells and wielded weapons (not unarmed attacks).
    if !skill.is_attack()
        || env
            .item("Weapon 1")
            .is_some_and(|item| item.weapon.is_some())
    {
        out.set("Accuracy", accuracy(&["Accuracy"]));
    }
    let versus = accuracy(&["Accuracy", "AccuracyVsEnemy"]);
    let accuracy_chance = if !skill.is_attack() || db.flag(&["CannotBeEvaded"], cfg) {
        100.0
    } else {
        let evasion = round(env.enemy.evasion).max(0.0);
        hit_chance(evasion, versus) * modifier(db, cfg, &["HitChance"])
    };
    let enemy_block =
        (env.enemy.block.min(100.0) - db.sum(ModType::Base, &["reduceEnemyBlock"], cfg)).max(0.0);
    if !skill.is_attack() {
        out.set("enemyBlockChance", enemy_block);
    }
    out.set("AccuracyHitChance", accuracy_chance);
    out.set("HitChance", accuracy_chance * (1.0 - enemy_block / 100.0));
    accuracy_chance
}

/// Computes critical strike chance/multiplier and writes the crit outputs for one pass.
fn record_crit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    accuracy_chance: f64,
    out: &mut Poe1CalcOutput,
) -> Crit {
    let crit = crit(db, skill, env, cfg, accuracy_chance).unwrap_or(Crit {
        pre_effective: 0.0,
        pre_bifurcate: 0.0,
        chance: 0.0,
        multiplier: 0.0,
        bifurcates: None,
    });
    if !skill.is_attack() {
        out.set("PreBifurcateCritChance", crit.pre_bifurcate);
        if let Some(bifurcates) = crit.bifurcates {
            out.set("CritBifurcates", bifurcates);
        }
    }
    out.set("PreEffectiveCritChance", crit.pre_effective);
    out.set("CritChance", crit.chance);
    out.set("CritMultiplier", crit.multiplier);
    crit
}

/// Speed, hit chance, critical strikes, and average damage of one weapon pass. Sets `TotalDPS`.
fn hit_pass(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> timing::Timing {
    let action_speed = out.stat("ActionSpeedMod").max(f64::EPSILON);
    let timing = timing::calculate(env, skill, db, cfg, out);
    let totem_action = timing::totems::calculate(env, skill, db, cfg, action_speed, out);
    let (skill_speed, time, cast_rate) =
        speed(db, skill, env, cfg, action_speed, totem_action, &timing);
    let (skill_speed, time) = timing::mine_time(skill, db, cfg, action_speed, timing.cooldown, out)
        .map_or((skill_speed, time), |laid| {
            let time = timing.cooldown.map_or(laid, |cooldown| laid.max(cooldown));
            (1.0 / time, time)
        });
    out.set("Speed", skill_speed);
    out.set("Time", time);
    timing::totems::apply_fire_once(skill, db, cfg, cast_rate, out);
    costs::calculate(skill, db, cfg, out);
    // Cost-based added damage (`PercentStat` on `LifeCost`) and Manaforged Arrows (`ManaCost`)
    // read these from the skill store.
    let life_cost = out.stat("LifeCost");
    db.state.stats.insert("LifeCost".to_owned(), life_cost);
    db.state
        .stats
        .insert("ManaCost".to_owned(), out.stat("ManaCost"));
    db.state.stats.insert(
        "LifeUnreservedAfterCost".to_owned(),
        out.stat("LifeUnreserved") - life_cost,
    );
    let shield_protects = env
        .db
        .flag(&["EnergyShieldProtectsMana"], &EvalConfig::default());
    out.set(
        "ManaCostPayablePool",
        out.stat("ManaUnreserved")
            + if shield_protects {
                out.stat("EnergyShield")
            } else {
                0.0
            },
    );
    let trigger = timing::trigger_rate(env, skill, db, cfg, timing.cooldown, out);
    let skill_speed = trigger.unwrap_or(skill_speed);
    if !skill.is_attack() {
        out.set("CastRate", cast_rate);
    }
    let accuracy_chance = hit(db, skill, env, cfg, out);
    if skill.is_attack() {
        let acc = out.stats.get("Accuracy").copied().unwrap_or(0.0);
        let life = env.db.state.stats.get("Life").copied().unwrap_or(0.0);
        let cond = if skill.is_off_hand() {
            "OffHandAccRatingHigherThanMaxLife"
        } else {
            "MainHandAccRatingHigherThanMaxLife"
        };
        db.state.set_condition(cond, acc > life);
    }
    let crit = record_crit(db, skill, env, cfg, accuracy_chance, out);
    let crit_chance = crit.chance;
    let crit_mult = crit.multiplier;
    damage::prepare_hit(env, skill, db, cfg, &crit, out);
    // A skill with crit chance has crit in the past 8 seconds (`CalcOffence.lua:3316`).
    if crit_chance != 0.0 {
        db.state.set_condition("CritInPast8Sec", true);
    }
    let average_hit = damage::average_hit(env, skill, db, cfg, (crit_chance, crit_mult), out);
    let average = average_hit * out.stat("HitChance") / 100.0;
    out.set("AverageHit", average_hit);
    out.set("AverageDamage", average);
    if let Some(over) = timing::hit_time_override(skill, db, cfg) {
        out.set("HitTime", over.hit_time);
        out.set("HitSpeed", 1.0 / over.hit_time);
    }
    timing::frozen_sweep_timing(env, skill, cfg, out);
    let hit_speed = out.stats.get("HitSpeed").copied().unwrap_or(skill_speed);
    out.set(
        "TotalDPS",
        average * hit_speed * timing::dps_multiplier(skill, db, cfg),
    );
    timing
}

/// Combines the off hand pass into the main hand stats (`combineStat` in `CalcOffence`): hit and
/// critical stats average, speed is the harmonic mean, and damage alternates between the hands
/// unless the skill hits with both at once.
fn combine_hands(
    out: &mut Poe1CalcOutput,
    off: &Poe1CalcOutput,
    double_hits: bool,
    off_hand_speed: bool,
) {
    for stat in [
        "AccuracyHitChance",
        "HitChance",
        "PreEffectiveCritChance",
        "CritChance",
        "CritMultiplier",
    ] {
        out.set(stat, f64::midpoint(out.stat(stat), off.stat(stat)));
    }
    let (main_speed, off_speed) = (out.stat("Speed"), off.stat("Speed"));
    let speed = if off_hand_speed {
        off_speed
    } else if main_speed == 0.0 || off_speed == 0.0 {
        0.0
    } else {
        2.0 / (1.0 / main_speed + 1.0 / off_speed)
    };
    out.set("Speed", speed);
    out.set("Time", if speed == 0.0 { 0.0 } else { 1.0 / speed });
    let total = out.stat("AverageDamage") + off.stat("AverageDamage");
    let average = if double_hits { total } else { total / 2.0 };
    out.set("AverageDamage", average);
    out.set("TotalDPS", average * speed);
    let impale_total = out.stat("impaleStoredHitAvg") + off.stat("impaleStoredHitAvg");
    out.set(
        "impaleStoredHitAvg",
        if double_hits {
            impale_total
        } else {
            impale_total / 2.0
        },
    );
}

/// Secondary stats that upstream `combineStat` sets for a skill that hits with both weapons.
/// Stats that neither hand produced (for example `ChillDuration` of a physical skill) end up `0`.
const COMBINED_SECONDARY_STATS: &[&str] = &[
    "PvpAverageDamage",
    "PvpTotalDPS",
    "BleedChance",
    "PoisonChance",
    "TotalPoisonDPS",
    "TotalPoisonStacks",
    "IgniteChance",
    "ChillEffectMod",
    "ChillDuration",
    "ShockChance",
    "ShockDuration",
    "ShockEffectMod",
    "FreezeChance",
    "FreezeDurationMod",
    "ScorchChance",
    "ScorchEffectMod",
    "ScorchDuration",
    "BrittleChance",
    "BrittleEffectMod",
    "BrittleDuration",
    "SapChance",
    "SapEffectMod",
    "SapDuration",
    "ImpaleChance",
    "ImpaleStoredDamage",
];

fn zero_unset_combined_stats(out: &mut Poe1CalcOutput, show_average: bool) {
    for stat in COMBINED_SECONDARY_STATS {
        // Upstream combines `TotalPoisonAverageDamage` instead of `TotalPoisonStacks` here.
        if show_average && *stat == "TotalPoisonStacks" {
            continue;
        }
        if !out.stats.contains_key(*stat) {
            out.set(stat, 0.0);
        }
    }
}

fn seed_offence_pools(dst: &mut Poe1CalcOutput, src: &Poe1CalcOutput) {
    for key in [
        "ActionSpeedMod",
        "LifeUnreserved",
        "ManaUnreserved",
        "EnergyShield",
    ] {
        dst.set(key, src.stat(key));
    }
}

/// Runs the off-hand hit pass of a dual-wielded attack on its own output.
fn off_hand_hit_pass<'a>(
    env: &'a Env<'_>,
    off_skill: &MainSkill<'_>,
    off_base: &'a ModDB<'a>,
    main_db: &ModDB<'_>,
    out: &Poe1CalcOutput,
) -> (Poe1CalcOutput, ModDB<'a>, EvalConfig) {
    let mut off = Poe1CalcOutput::default();
    // Both hands share the player output upstream (`ModStore:GetStat`), so the off hand needs
    // the pools that the cost checks read.
    seed_offence_pools(&mut off, out);
    let mut off_db = ModDB::with_parent(off_base);
    off_db
        .state
        .actors
        .insert("enemy".to_owned(), &env.enemy_db);
    if main_db
        .state
        .conditions
        .get("CritInPast8Sec")
        .copied()
        .unwrap_or(false)
    {
        off_db.state.set_condition("CritInPast8Sec", true);
    }
    let mut off_cfg = off_skill.config();
    off_cfg.distance = off_skill.skill_distance(env);
    hit_pass(env, off_skill, &mut off_db, &off_cfg, &mut off);
    (off, off_db, off_cfg)
}

fn calculate_skill(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    out: &mut Poe1CalcOutput,
) -> (
    f64,
    AilmentSummary,
    Option<skill_misc::mirage::MirageSummary>,
) {
    calculate_skill_with_mods(env, player_db, skill, &[], false, out)
}

/// The store that offence adds dynamic modifiers to. Minion skills keep one store, since
/// upstream only rebuilds the player's skill store (`CalcPerform.lua:1320`).
fn offence_db<'b>(
    skill: &MainSkill<'_>,
    base_db: &'b ModDB<'b>,
    player_db: &'b dyn ModStore,
) -> ModDB<'b> {
    if skill.actor == SkillActor::Minion {
        let mut single = ModDB::with_parent(player_db);
        single.add_db(base_db);
        single
            .state
            .multipliers
            .clone_from(&base_db.state.multipliers);
        single
            .state
            .conditions
            .clone_from(&base_db.state.conditions);
        single
    } else {
        ModDB::with_parent(base_db)
    }
}

fn calculate_skill_with_mods(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    extra_mods: &[Mod],
    is_mirage: bool,
    out: &mut Poe1CalcOutput,
) -> (
    f64,
    AilmentSummary,
    Option<skill_misc::mirage::MirageSummary>,
) {
    if !skill.is_default_attack {
        let (level, quality) = skill.gem_level_and_quality();
        out.set_flag("GemHasLevel", true);
        out.set("GemLevel", f64::from(level));
        out.set_flag("GemHasQuality", true);
        out.set("GemQuality", f64::from(quality));
    }
    if !skill.enabled {
        return (0.0, AilmentSummary::default(), None);
    }
    // Mirror upstream `skillModList = new("ModList", baseSkillModList)` (`CalcPerform.lua:1320`)
    // so dynamic offence `MORE` modifiers (such as repeat bonuses) round separately from base
    // gem/support `MORE` modifiers.
    let mut base_db = skill.mod_db_with_parent(env, player_db);
    if is_mirage {
        base_db.state.set_condition("usedByMirage", true);
    }
    let mut db = offence_db(skill, &base_db, player_db);
    for m in extra_mods {
        db.add_mod(m.clone());
    }
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    let mut cfg = skill.config();
    cfg.distance = skill.skill_distance(env);
    let mirage = if is_mirage {
        None
    } else {
        skill_misc::mirage::calculate(env, player_db, skill, &db, &cfg, out)
    };
    // Upstream copies the keystone state for attacks only (`CalcOffence.lua:2029`).
    if skill.is_attack() && db.flag(&["PreciseTechnique"], &cfg) {
        out.set_flag("PreciseTechnique", true);
    }
    let timing = hit_pass(env, skill, &mut db, &cfg, out);
    let off_hand = skill.off_hand_pass(env);
    let off_base_db = off_hand
        .as_ref()
        .map(|s| s.mod_db_with_parent(env, player_db));
    let mut main_hit = None;
    let mut off_pass = None;
    let double_hits = modlib::skill_data_flag(&db, &cfg, "doubleHitsWhenDualWielding");
    if let (Some(off_skill), Some(off_base)) = (&off_hand, &off_base_db) {
        main_hit = Some(out.clone());
        let (off, off_db, off_cfg) = off_hand_hit_pass(env, off_skill, off_base, &db, out);
        combine_hands(
            out,
            &off,
            double_hits,
            db.flag(&["UseOffhandAttackSpeed"], &cfg),
        );
        off_pass = Some((off, off_db, off_cfg));
    }
    costs::per_second(skill, &db, &cfg, timing.repeats, timing.cooldown, out);
    let total_dps = out.stat("TotalDPS");
    hit_misc::calculate(env, skill, &db, &cfg, out);
    let mut hands = vec![leech::Hand {
        skill,
        db: &db,
        cfg: &cfg,
        hit: main_hit.as_ref(),
    }];
    if let (Some(off_skill), Some((off, off_db, off_cfg))) = (&off_hand, &off_pass) {
        hands.push(leech::Hand {
            skill: off_skill,
            db: off_db,
            cfg: off_cfg,
            hit: Some(off),
        });
    }
    leech::calculate(env, &hands, double_hits, out);
    // Upstream sets `AverageBurstDamage` inside each hit pass, so dual-wielding keeps the last
    // pass's `AverageDamage` (`CalcOffence.lua:3846-3849`).
    let last_average = off_pass.as_ref().map_or_else(
        || out.stat("AverageDamage"),
        |(off, _, _)| off.stat("AverageDamage"),
    );
    skill_misc::calculate(env, skill, &db, &cfg, last_average, out);
    let mut summary = ailments::calculate(env, skill, &db, &cfg, off_hand.is_none(), out);
    let show_avg = ailments::show_average(skill, &db, &cfg, out);
    if off_hand.is_some() {
        zero_unset_combined_stats(out, show_avg);
    }
    if let Some(ref mirage_sum) = mirage {
        skill_misc::mirage::apply(mirage_sum, total_dps, &mut summary, show_avg, out);
    }
    (total_dps, summary, mirage)
}

/// Returns true when the support gem with `support_id` supports the main skill
/// (`skillModList:Flag(nil, "SupportedBy...")`).
pub(super) fn main_skill_supported_by(env: &Env<'_>, support_id: &str) -> bool {
    MainSkill::resolve(env).is_some_and(|main| main.is_supported_by(support_id))
}

/// Whether the selected skill is used by a totem.
pub(super) fn main_skill_is_totem(env: &Env<'_>) -> bool {
    MainSkill::resolve(env).is_some_and(|main| main.has_type("SummonsTotem"))
}

/// Conditions that the main skill implies in combat, such as `AttackedRecently`.
pub(super) fn main_skill_conditions(env: &Env<'_>) -> Vec<&'static str> {
    MainSkill::resolve(env).map_or_default(|skill| skill_misc::recent_conditions(&skill))
}

/// `FortifyDuration` increase and override from the main skill's modifier store
/// (`CalcPerform.lua:681, 687`), falling back to `env.db` when there is no main skill.
pub(super) fn main_skill_fortify_duration(env: &Env<'_>) -> (f64, Option<f64>) {
    let cfg = EvalConfig::default();
    let read = |store: &dyn ModStore| {
        let inc = store.sum(ModType::Inc, &["FortifyDuration"], &cfg);
        let over = store
            .override_val(&["FortifyDuration"], &cfg)
            .and_then(|v| v.as_number());
        (inc, over)
    };
    MainSkill::resolve(env).map_or_else(|| read(&env.db), |main| read(&main.mod_db(env)))
}

/// Sets `Speed`, `Accuracy`, `HitChance`, `CritChance`, `CritMultiplier`, `AverageHit`,
/// `AverageDamage`, `TotalDPS`, ailments, `CombinedDPS`, and `FullDPS` for the main skill.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    // Upstream initialises these to zero, so a missing or disabled main skill keeps them.
    out.set("CombinedDPS", 0.0);
    out.set("FullDotDPS", 0.0);
    let main_skill = MainSkill::resolve(env);
    if let Some(ref skill) = main_skill {
        calculate_skill(env, &env.db, skill, out);
    }
    // Upstream sets it inside the `activeSkillList` loop (`Calcs.lua:419-425`), which always
    // includes Default Attack even on gemless builds; only `true` is kept.
    let es_protects_mana = env
        .db
        .flag(&["EnergyShieldProtectsMana"], &EvalConfig::default());
    if es_protects_mana {
        out.set_flag("EnergyShieldProtectsMana", true);
    }
    if let Some(ref skill) = main_skill {
        costs::set_warnings(env, skill, es_protects_mana, out);
    }
    let (full, dot) = skill_misc::full_dps::calculate(env, out);
    out.set("FullDPS", full);
    out.set("FullDotDPS", dot);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_average_leaves_total_poison_stacks_unset_for_dual_wield() {
        let mut shown = Poe1CalcOutput::default();
        zero_unset_combined_stats(&mut shown, true);
        assert!(!shown.stats.contains_key("TotalPoisonStacks"));
        assert!(shown.stats.contains_key("TotalPoisonDPS"));
        let mut hidden = Poe1CalcOutput::default();
        zero_unset_combined_stats(&mut hidden, false);
        assert_eq!(hidden.stat("TotalPoisonStacks"), 0.0);
    }
}
