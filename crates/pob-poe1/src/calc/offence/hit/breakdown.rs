//! Modifier queries used by a main skill hit pass.

use pob_core::BreakdownUnit::{Multiplier, Number, Percent};
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore, ModType};

use super::super::conversion::{self, ConversionTable};
use super::super::damage::{self, DamageCalc, TYPE_FLAGS};
use super::super::skill::MainSkill;
use super::hit_pass::HitAccuracy;
use crate::calc::breakdown::item_source;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

#[derive(Clone, Copy)]
pub(in crate::calc::offence) enum SkillStage<'a> {
    Speed,
    Accuracy(&'a HitAccuracy),
    AverageHit(&'a Poe1CalcOutput),
    Critical,
    Damage,
}

pub(in crate::calc::offence) fn capture_skill(
    b: &mut StatBreakdown,
    stage: SkillStage<'_>,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
) {
    let key = b.stat_key.as_str();
    let hit_damage = matches!(key, "AverageDamage" | "AverageHit" | "TotalDPS");
    match stage {
        SkillStage::Speed if key == "Speed" || key == "TotalDPS" => speed(b, env, skill, db, cfg),
        SkillStage::Accuracy(_) if key == "Accuracy" && !skill.is_off_hand() => {
            b.add_scaled(db, &["Accuracy"], cfg);
        }
        SkillStage::Accuracy(inputs) if matches!(key, "AccuracyHitChance" | "HitChance") => {
            capture_accuracy(b, env, skill, db, cfg, inputs);
        }
        SkillStage::AverageHit(out) if key == "AverageHit" && !skill.is_off_hand() => {
            let total = |suffix| {
                DAMAGE_TYPES
                    .iter()
                    .map(|kind| out.stat(&format!("{kind}{suffix}")))
                    .sum()
            };
            b.add_components(&[
                ("Non-critical hit", total("HitAverage"), Number),
                ("Critical hit", total("CritAverage"), Number),
                ("Critical strike chance", out.stat("CritChance"), Percent),
            ]);
        }
        SkillStage::Accuracy(_) if hit_damage && skill.is_attack() => {
            let names = &["Accuracy", "AccuracyVsEnemy"];
            b.add_entries(db, ModType::Base, names, cfg);
            b.add_scaling_entries(db, names, cfg);
        }
        SkillStage::Critical if matches!(key, "CritChance" | "CritMultiplier") || hit_damage => {
            critical(b, env, skill, db, cfg);
        }
        SkillStage::Damage if hit_damage && cfg.flags.contains(ModFlags::HIT) => {
            hit(b, env, skill, db, cfg);
        }
        _ => {}
    }
}

fn capture_accuracy(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    inputs: &HitAccuracy,
) {
    let hand = |label: &str| {
        if skill.is_off_hand() {
            format!("Off hand: {label}")
        } else {
            label.to_owned()
        }
    };
    if let Some(evasion) = inputs.evasion {
        let names = &["Accuracy", "AccuracyVsEnemy"];
        for kind in [ModType::Base, ModType::Inc, ModType::More] {
            b.add_entries(db, kind, names, cfg);
        }
        b.add_scaling_entries(db, &["HitChance"], cfg);
        b.add_base_entry("Evasion", evasion, "Enemy");
        b.add_components(&[
            (&hand("Accuracy against enemy"), inputs.versus, Number),
            (&hand("Enemy evasion"), evasion, Number),
            (&hand("Hit chance multiplier"), inputs.hit_mod, Multiplier),
        ]);
    }
    b.add_components(&[(
        &hand("Accuracy hit chance"),
        inputs.accuracy_chance,
        Percent,
    )]);
    if b.stat_key == "HitChance" {
        b.add_entries(&env.enemy_db, ModType::Base, &["BlockChance"], cfg);
        b.add_entries(db, ModType::Base, &["reduceEnemyBlock"], cfg);
        b.add_components(&[(&hand("Enemy block chance"), inputs.enemy_block, Percent)]);
    }
}

fn speed(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) {
    let primary = b.stat_key == "Speed" && !skill.is_off_hand();
    if skill.has_type("RemoteMined") {
        mine_speed(b, db, cfg, primary);
    } else {
        let time = skill.base_time(env);
        if time > 0.0 {
            let source = skill_source(env, skill);
            if primary {
                b.add_base("Speed", 1.0 / time, &source);
            } else {
                b.add_base_entry("Speed", 1.0 / time, &source);
            }
        }
        b.add_scale(db, &["Speed"], cfg, primary);
        b.add_entries(
            db,
            ModType::Base,
            &["TotalAttackTime", "TotalCastTime"],
            cfg,
        );
    }
    b.add_scaling_entries(db, &["CooldownRecovery"], cfg);
    if !skill.is_ground_skill() && !skill.has_type("Triggered") || skill.has_type("RemoteMined") {
        let global = EvalConfig::default();
        for name in ["TemporalChainsActionSpeed", "ActionSpeed"] {
            b.add_entries(&env.db, ModType::Inc, &[name], &global);
        }
        b.add_entries(&env.db, ModType::Max, &["MinimumActionSpeed"], &global);
    }
}

fn mine_speed(b: &mut StatBreakdown, db: &dyn ModStore, cfg: &EvalConfig, primary: bool) {
    b.add_scale(db, &["MineLayingSpeed"], cfg, primary);
    b.add_entries(db, ModType::Base, &["MineLayingTime"], cfg);
    b.add_scaling_entries(db, &["SkillMineThrowingTime"], cfg);
    for kind in [
        ModType::Base,
        ModType::Inc,
        ModType::More,
        ModType::Override,
    ] {
        b.add_entries(db, kind, &["MineThrowCount"], cfg);
    }
}

fn skill_source(env: &Env<'_>, skill: &MainSkill<'_>) -> String {
    if skill.is_attack() {
        let slot = if skill.is_off_hand() {
            "Weapon 2"
        } else {
            "Weapon 1"
        };
        if env.item(slot).is_some() {
            return item_source(env, slot);
        }
    }
    format!("Skill:{}", skill.skill.name)
}

fn critical(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
) {
    if db.flag(&["NeverCrit"], cfg) {
        return;
    }
    if b.stat_key != "CritMultiplier" {
        crit_chance(b, env, skill, db, cfg);
    }
    if b.stat_key != "CritChance" {
        crit_multiplier(b, env, skill, db, cfg);
    }
}

fn crit_chance(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) {
    let primary = b.stat_key == "CritChance" && !skill.is_off_hand();
    let enemy_cfg = EvalConfig::default();
    if primary {
        b.add_base(
            "CritChance",
            skill.base_crit(env),
            &skill_source(env, skill),
        );
        b.add_query(db, ModType::Override, &["CritChance"], cfg);
    } else {
        b.add_entries(db, ModType::Override, &["CritChance"], cfg);
    }
    if db
        .override_val(&["CritChance"], cfg)
        .and_then(|value| value.as_number())
        .is_none()
    {
        for kind in [ModType::Base, ModType::Inc, ModType::More] {
            if primary {
                b.add_query(db, kind, &["CritChance"], cfg);
                b.add_query(&env.enemy_db, kind, &["SelfCritChance"], &enemy_cfg);
            } else {
                b.add_entries(db, kind, &["CritChance"], cfg);
                b.add_entries(&env.enemy_db, kind, &["SelfCritChance"], &enemy_cfg);
            }
        }
    }
    b.add_entries(db, ModType::Base, &["CritChanceCap"], &enemy_cfg);
}

fn crit_multiplier(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) {
    let primary = b.stat_key == "CritMultiplier" && !skill.is_off_hand();
    for kind in [ModType::Base, ModType::Override] {
        if primary {
            b.add_query(db, kind, &["CritMultiplier"], cfg);
        } else {
            b.add_entries(db, kind, &["CritMultiplier"], cfg);
        }
    }
    for kind in [ModType::Base, ModType::Inc] {
        b.add_entries(
            &env.enemy_db,
            kind,
            &["SelfCritMultiplier"],
            &EvalConfig::default(),
        );
    }
}

fn hit(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
) {
    let base = std::array::from_fn(|i| damage::base_range(env, skill, db, cfg, i));
    capture_base_damage(b, env, skill, db, cfg, &base);
    let table = ConversionTable::build(db, cfg);
    let names = primary_damage_names(&base, &table);
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let mut non_crit = cfg.clone();
    non_crit
        .conditions
        .insert("CriticalStrike".to_owned(), false);
    b.add_scale(db, &names, &non_crit, !skill.is_off_hand());
    capture_conversions(b, db, cfg, &table);
    for critical in [false, true] {
        let mut pass = cfg.clone();
        pass.conditions
            .insert("CriticalStrike".to_owned(), critical);
        for (index, name) in DAMAGE_TYPES.iter().enumerate() {
            if !db.flag(&[&format!("DealNo{name}"), "DealNoDamage"], &pass) {
                damage_path(
                    b,
                    &DamageCalc {
                        db,
                        cfg: &pass,
                        table: &table,
                        base,
                    },
                    index,
                    0,
                );
            }
        }
    }
    if b.stat_key == "TotalDPS" {
        b.add_scaling_entries(db, &["DPS"], cfg);
    }
}

fn primary_damage_names(base: &[(f64, f64); 5], table: &ConversionTable) -> Vec<String> {
    let mut types = base
        .iter()
        .enumerate()
        .filter(|(_, range)| **range != (0.0, 0.0));
    if let (Some((index, _)), None) = (types.next(), types.next())
        && table.to[index].iter().all(|rate| *rate == 0.0)
    {
        return DamageCalc::mod_names(TYPE_FLAGS[index]);
    }
    vec!["Damage".to_owned()]
}

fn capture_base_damage(
    b: &mut StatBreakdown,
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base: &[(f64, f64); 5],
) {
    let source = skill_source(env, skill);
    let mult = skill
        .level
        .and_then(|level| level.base_multiplier)
        .unwrap_or(1.0);
    for (index, name) in DAMAGE_TYPES.iter().enumerate() {
        let (min, max) = if skill.is_attack() {
            skill
                .weapon
                .as_ref()
                .map_or((0.0, 0.0), |w| w.damage[index])
        } else {
            damage::spell_base(skill, env, name)
        };
        let inherent = f64::midpoint(min, max) * mult;
        b.add_base_entry(&format!("{name}Damage"), inherent, &source);
        if !skill.is_off_hand() {
            b.base_total += f64::midpoint(base[index].0, base[index].1);
        }
        for side in ["Min", "Max"] {
            b.add_entries(db, ModType::Base, &[&format!("{name}{side}")], cfg);
        }
        if base[index] != (0.0, 0.0) {
            b.add_scaling_entries(db, &[&format!("Added{name}Damage"), "AddedDamage"], cfg);
        }
    }
}

fn capture_conversions(
    b: &mut StatBreakdown,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    table: &ConversionTable,
) {
    for (from, source) in DAMAGE_TYPES.iter().enumerate() {
        for (to, dest) in DAMAGE_TYPES.iter().enumerate().skip(from + 1) {
            if table.to[from][to] > 0.0 {
                for verb in ["ConvertTo", "GainAs"] {
                    let names = conversion::names(source, dest, verb);
                    let names: Vec<_> = names.iter().map(String::as_str).collect();
                    b.add_entries(db, ModType::Base, &names, cfg);
                }
                b.add_entries(
                    db,
                    ModType::Base,
                    &[&format!("Skill{source}DamageConvertTo{dest}")],
                    cfg,
                );
            }
        }
    }
}

fn damage_path(b: &mut StatBreakdown, calc: &DamageCalc<'_>, index: usize, path: u8) {
    let path = path | TYPE_FLAGS[index];
    for source in 0..index {
        if calc.table.to[source][index] > 0.0 {
            damage_path(b, calc, source, path);
        }
    }
    if calc.base[index] == (0.0, 0.0) {
        return;
    }
    let names = DamageCalc::mod_names(path);
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    b.add_scaling_entries(calc.db, &names, calc.cfg);
    for side in ["Min", "Max"] {
        b.add_scaling_entries(
            calc.db,
            &[&format!("{side}{}Damage", DAMAGE_TYPES[index])],
            calc.cfg,
        );
        b.add_entries(
            calc.db,
            ModType::More,
            &[&format!("{side}Damage")],
            calc.cfg,
        );
    }
}
