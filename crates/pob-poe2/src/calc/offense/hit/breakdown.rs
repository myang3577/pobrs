//! Numeric modifier contributors to the main skill's hit outputs.

use pob_core::BreakdownUnit::{Multiplier, Number, Percent};
use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::extra::shield_weapon;
use super::super::hands::{HandResult, PassContext};
use super::super::mechanics::{inherent_damage, is_self_cast};
use super::super::skill_cfg::is_weapon_attack;
use super::crit::crit_store;
use super::hit_damage::damage_store;
use crate::calc::damage::{self, TYPES};
use crate::calc::items::{self, Weapon};

pub(in crate::calc::offense) fn capture(
    b: &mut StatBreakdown,
    doc: &BuildDocument,
    ctx: &PassContext<'_>,
    passes: &[HandResult],
    main_weapon: &Weapon,
    (shield_attack, combines_hits): (bool, bool),
) {
    if b.stat_key == "Accuracy" {
        let cfg = &passes[0].cfg;
        b.add_scaled(ctx.db, &["Accuracy"], cfg);
        b.add_query(ctx.db, ModType::Override, &["Accuracy"], cfg);
        return;
    }
    if b.stat_key == "AverageHit" {
        capture_average_hit(b, passes, combines_hits);
    }
    let shield =
        shield_attack.then(|| shield_weapon(ctx.setup, ctx.level_def, ctx.skill_crit_chance()));
    for (index, pass) in passes.iter().enumerate() {
        let first = index == 0;
        let (weapon, slot) = if let Some(shield) = shield.as_ref() {
            (Some(shield), "Weapon 2")
        } else if first {
            (Some(main_weapon), "Weapon 1")
        } else {
            (ctx.env.gear.offhand.as_ref(), "Weapon 2")
        };
        let attack = is_weapon_attack(&pass.cfg);
        let skill_source = format!("Skill:{}", ctx.main.skill.name);
        let source = if shield_attack || attack && weapon.is_some_and(|w| w.kind != "None") {
            items::breakdown_item_source(doc, slot, ctx.env.weapon_set, &ctx.env.parser)
        } else {
            skill_source
        };
        match b.stat_key.as_str() {
            "Speed" => capture_speed(b, ctx, pass, weapon, &source, first),
            "CritChance" | "CritMultiplier" => capture_crit(b, ctx, pass, weapon, &source, first),
            "HitChance" | "AccuracyHitChance" => capture_accuracy(b, ctx, pass, first),
            "AverageDamage" | "AverageHit" | "TotalDPS" => {
                capture_hit(b, ctx, pass, weapon, &source, first);
            }
            _ => {}
        }
    }
}

fn hand_label(label: &str, first: bool) -> String {
    if first {
        label.to_owned()
    } else {
        format!("Off hand: {label}")
    }
}

fn capture_average_hit(b: &mut StatBreakdown, passes: &[HandResult], combines_hits: bool) {
    for (index, pass) in passes.iter().enumerate() {
        let hand = |label: &str| hand_label(label, index == 0);
        b.add_components(&[
            (
                &hand("Non-critical hit"),
                pass.hits.normal_mitigated,
                Number,
            ),
            (&hand("Critical hit"), pass.hits.crit_mitigated, Number),
            (&hand("Critical strike chance"), pass.crit_chance, Percent),
        ]);
    }
    if passes.len() == 2 {
        let divisor = if combines_hits { 1.0 } else { 2.0 };
        b.add_components(&[("Divisor for the sum of both hands", divisor, Number)]);
    }
}

fn capture_accuracy(b: &mut StatBreakdown, ctx: &PassContext<'_>, pass: &HandResult, first: bool) {
    let hand = |label: &str| hand_label(label, first);
    if let Some(inputs) = pass.accuracy {
        b.add_components(&[
            (&hand("Accuracy against enemy"), inputs.rating, Number),
            (&hand("Enemy evasion"), inputs.enemy_evasion, Number),
            (&hand("Hit chance multiplier"), inputs.hit_mod, Multiplier),
        ]);
        for kind in [ModType::Base, ModType::Inc, ModType::More] {
            b.add_entries(ctx.db, kind, &["Accuracy", "AccuracyVsEnemy"], &pass.cfg);
            b.add_entries(
                &ctx.env.enemy_db,
                kind,
                &["Evasion"],
                &EvalConfig::default(),
            );
        }
        b.add_entries(
            &ctx.env.enemy_db,
            ModType::Override,
            &["Evasion"],
            &EvalConfig::default(),
        );
        b.add_scaling_entries(ctx.db, &["AccuracyPenalty", "HitChance"], &pass.cfg);
    }
    b.add_components(&[(&hand("Accuracy hit chance"), pass.acc_hit_chance, Percent)]);
    if b.stat_key == "HitChance" {
        b.add_components(&[(&hand("Enemy block chance"), pass.enemy_block, Percent)]);
        b.add_entries(ctx.db, ModType::Base, &["reduceEnemyBlock"], &pass.cfg);
        b.add_entries(
            &ctx.env.enemy_db,
            ModType::Base,
            &["BlockChance"],
            &pass.cfg,
        );
    }
}

fn capture_speed(
    b: &mut StatBreakdown,
    ctx: &PassContext<'_>,
    pass: &HandResult,
    weapon: Option<&Weapon>,
    source: &str,
    first: bool,
) {
    let cfg = &pass.cfg;
    let db = ctx.db;
    if let Some(time) = ctx
        .setup
        .data
        .get("timeOverride")
        .filter(|time| **time > 0.0)
    {
        if first {
            b.add_base(
                "Speed",
                1.0 / time,
                &format!("Skill:{}", ctx.main.skill.name),
            );
        }
        return;
    }
    if first {
        let rate = if is_weapon_attack(cfg) {
            let scale = ctx
                .level_def
                .and_then(|level| level.attack_speed_multiplier)
                .unwrap_or(0.0);
            weapon.map_or(0.0, |w| w.attack_rate) * (1.0 + scale / 100.0)
        } else {
            ctx.main
                .skill
                .cast_time
                .filter(|time| *time > 0.0)
                .map_or(0.0, f64::recip)
        };
        b.add_base("Speed", rate, source);
    }
    b.add_scale(db, &["Speed"], cfg, first);
    b.add_entries(db, ModType::Base, &["Speed"], cfg);
    b.add_entries(
        db,
        ModType::Base,
        &["TotalAttackTime", "TotalCastTime"],
        cfg,
    );
    if pass.skill_cooldown.is_some() {
        b.add_scaling_entries(db, &["CooldownRecovery"], cfg);
    }
    if pass.reload.is_some() {
        b.add_scaling_entries(db, &["ReloadSpeed", "Speed"], cfg);
    }
    if is_self_cast(ctx.setup) {
        let global = EvalConfig::default();
        for name in ["TemporalChainsActionSpeed", "ActionSpeed"] {
            b.add_entries(&ctx.env.db, ModType::Inc, &[name], &global);
        }
        for name in ["MinimumActionSpeed", "MaximumActionSpeedReduction"] {
            b.add_entries(&ctx.env.db, ModType::Max, &[name], &global);
        }
    }
}

fn capture_crit(
    b: &mut StatBreakdown,
    ctx: &PassContext<'_>,
    pass: &HandResult,
    weapon: Option<&Weapon>,
    source: &str,
    first: bool,
) {
    let cfg = &pass.cfg;
    let db = crit_store(ctx.db, pass.uncapped_acc_hit);
    let enemy = &ctx.env.enemy_db;
    if db.flag(&["NeverCrit"], cfg) {
        return;
    }
    if b.stat_key == "CritChance" {
        let fixed = db
            .override_val(&["CritChance"], cfg)
            .and_then(|v| v.as_number());
        let primary = first && fixed.is_none();
        if first {
            capture_crit_base(b, ctx, &db, (weapon, source), cfg, primary);
        }
        for kind in [ModType::Base, ModType::Inc, ModType::More] {
            add(b, &db, kind, &["CritChance"], cfg, primary);
        }
        add_enemy_crit_chance(b, enemy, cfg, primary);
        let base_applies = fixed.is_some_and(|n| (n - 100.0).abs() >= f64::EPSILON)
            && db
                .override_val(&["CritChanceBase"], cfg)
                .and_then(|v| v.as_number())
                .is_some();
        add(
            b,
            &db,
            ModType::Override,
            &["CritChance"],
            cfg,
            first && !base_applies,
        );
        add(
            b,
            &db,
            ModType::Override,
            &["CritChanceBase"],
            cfg,
            first && base_applies,
        );
        b.add_entries(&db, ModType::Base, &["CritChanceCap"], cfg);
    } else if !db.flag(&["NoCritMultiplier"], cfg) {
        for kind in [
            ModType::Base,
            ModType::Inc,
            ModType::More,
            ModType::Override,
        ] {
            add(b, &db, kind, &["CritMultiplier"], cfg, first);
        }
        for kind in [ModType::Base, ModType::Inc] {
            b.add_entries(enemy, kind, &["SelfCritMultiplier"], &EvalConfig::default());
        }
    }
}

/// Adds the `SelfCritChance` of the enemy. Its base modifiers, such as Critical Weakness, add after
/// the scaling.
fn add_enemy_crit_chance(
    b: &mut StatBreakdown,
    enemy: &dyn ModStore,
    cfg: &EvalConfig,
    primary: bool,
) {
    let names = &["SelfCritChance"];
    add(b, enemy, ModType::Base, names, cfg, false);
    for kind in [ModType::Inc, ModType::More] {
        add(b, enemy, kind, names, cfg, primary);
    }
    if primary {
        b.post_scaling_total = enemy.sum(ModType::Base, names, cfg);
    }
}

fn capture_crit_base(
    b: &mut StatBreakdown,
    ctx: &PassContext<'_>,
    db: &dyn ModStore,
    (weapon, source): (Option<&Weapon>, &str),
    cfg: &EvalConfig,
    primary: bool,
) {
    let base = db
        .tabulate_numeric(ModType::Override, &["CritChanceBase"], cfg)
        .into_iter()
        .next()
        .and_then(|entry| Some((entry.value.as_number()?, entry.source_mod.source)));
    if primary && let Some((value, source)) = base {
        b.add_base(
            "CritChanceBase",
            value,
            source.as_deref().unwrap_or("Unknown"),
        );
        return;
    }
    let record = if primary {
        StatBreakdown::add_base
    } else {
        StatBreakdown::add_base_entry
    };
    if let Some(inherent) = ctx.skill_crit_chance() {
        record(
            b,
            "CritChance",
            inherent,
            &format!("Skill:{}", ctx.main.skill.name),
        );
    } else if is_weapon_attack(cfg) {
        record(
            b,
            "CritChance",
            weapon.map_or(0.0, |w| w.crit_chance),
            source,
        );
    }
}

fn capture_hit(
    b: &mut StatBreakdown,
    ctx: &PassContext<'_>,
    pass: &HandResult,
    weapon: Option<&Weapon>,
    source: &str,
    first: bool,
) {
    let cfg = &pass.cfg;
    if !cfg.flags.contains(ModFlags::HIT) {
        return;
    }
    let attack = is_weapon_attack(cfg);
    let db = damage_store(ctx.db, &pass.exerted, pass.reload.as_ref());
    let multiplier = ctx
        .skill_base_multiplier()
        .or_else(|| ctx.setup.data.get("baseMultiplier").copied())
        .unwrap_or(1.0);
    for (index, name) in TYPES.iter().enumerate() {
        let (low, high) = inherent_damage(ctx.setup, attack, weapon, index);
        let inherent = f64::midpoint(low, high) * multiplier;
        b.add_base_entry(&format!("{name}Damage"), inherent, source);
        if first {
            b.base_total += f64::midpoint(pass.base_dmg[index].0, pass.base_dmg[index].1);
        }
        for side in ["Min", "Max"] {
            b.add_entries(ctx.db, ModType::Base, &[&format!("{name}{side}")], cfg);
        }
        if pass.base_dmg[index] != (0.0, 0.0) {
            b.add_scaling_entries(ctx.db, &[&format!("Added{name}Damage"), "AddedDamage"], cfg);
        }
        if pass.hits.can_deal[index] && pass.summed_dmg[index] != (0.0, 0.0) {
            damage_scale(b, &db, cfg, index);
        }
    }
    let names = primary_damage_names(pass);
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    b.add_scale(&db, &names, cfg, first);
    if b.stat_key == "TotalDPS" {
        b.add_scaling_entries(ctx.db, &["Speed"], cfg);
        b.add_entries(ctx.db, ModType::More, &["DPS"], cfg);
    }
}

fn primary_damage_names(pass: &HandResult) -> Vec<String> {
    let mut types = (0..TYPES.len())
        .filter(|&index| pass.hits.can_deal[index] && pass.summed_dmg[index] != (0.0, 0.0));
    if let (Some(only), None) = (types.next(), types.next()) {
        return damage::damage_names(only);
    }
    vec!["Damage".to_owned()]
}

fn damage_scale(b: &mut StatBreakdown, db: &dyn ModStore, cfg: &EvalConfig, index: usize) {
    let names = damage::damage_names(index);
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    b.add_scaling_entries(db, &names, cfg);
    for side in ["Min", "Max"] {
        b.add_entries(
            db,
            ModType::More,
            &[&format!("{side}{}Damage", TYPES[index])],
            cfg,
        );
    }
}

fn add(
    b: &mut StatBreakdown,
    db: &dyn ModStore,
    kind: ModType,
    names: &[&str],
    cfg: &EvalConfig,
    primary: bool,
) {
    if primary {
        b.add_query(db, kind, names, cfg);
    } else {
        b.add_entries(db, kind, names, cfg);
    }
}
