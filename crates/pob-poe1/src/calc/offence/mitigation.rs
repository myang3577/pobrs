//! Enemy mitigation of hits: resistances, penetration, and physical damage reduction.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType};

use crate::calc::breakdown::calcs::offence::damage::Resistance;
use crate::calc::modlib;
use crate::calc::setup::Env;

const ELEMENTAL: [&str; 3] = ["Lightning", "Cold", "Fire"];

fn base_sum(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    db.sum(ModType::Base, names, cfg)
}

/// Armour reduction of a hit in percent (`calcs.armourReductionF`).
pub(in crate::calc) fn armour_reduction(armour: f64, raw: f64) -> f64 {
    if armour == 0.0 && raw == 0.0 {
        return 0.0;
    }
    armour / (armour + raw * 5.0) * 100.0
}

fn physical_resist(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, average: f64) -> f64 {
    if db.flag(&["IgnoreEnemyPhysicalDamageReduction"], cfg) {
        return 0.0;
    }
    let mut ignore = base_sum(db, cfg, &["ChanceToIgnoreEnemyPhysicalDamageReduction"]).min(100.0);
    if ignore > 0.0 && ignore < 100.0 {
        match env
            .config
            .text("ChanceToIgnoreEnemyPhysicalDamageReductionMode")
        {
            Some("MAX") => ignore = 100.0,
            Some("MIN") => ignore = 0.0,
            _ => {}
        }
    }
    if ignore >= 100.0 {
        return 0.0;
    }
    let armour = modlib::value(&env.enemy_db, &EvalConfig::default(), "Armour").max(0.0);
    let raw = average * db.more(&["CalcArmourAsThoughDealing"], cfg);
    let cap = env.constants.misc.enemy_physical_damage_reduction_cap;
    let reduction = env.enemy_db.sum(
        ModType::Base,
        &["PhysicalDamageReduction"],
        &EvalConfig::default(),
    ) + base_sum(db, cfg, &["EnemyPhysicalDamageReduction"])
        + armour_reduction(armour, raw);
    let resist = reduction.max(0.0).min(cap);
    if resist > 0.0 {
        let partial = base_sum(db, cfg, &["PartialIgnoreEnemyPhysicalDamageReduction"]);
        resist * (1.0 - (partial + ignore) / 100.0)
    } else {
        resist
    }
}

/// Share of the resistance that applies, after "ignore resistance" modifiers.
fn resist_use(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, kind: &str) -> f64 {
    let elemental = ELEMENTAL.contains(&kind);
    let mut flags = vec![format!("Ignore{kind}Resistance")];
    let mut chance = vec![format!("ChanceToIgnore{kind}Resistance")];
    if elemental {
        flags.push("IgnoreElementalResistances".to_owned());
        chance.push("ChanceToIgnoreElementalResistances".to_owned());
    }
    let flags: Vec<&str> = flags.iter().map(String::as_str).collect();
    let chance: Vec<&str> = chance.iter().map(String::as_str).collect();
    let of_enemy = format!("SelfIgnore{kind}Resistance");
    if db.flag(&flags, cfg) || env.enemy_db.flag(&[&of_enemy], &EvalConfig::default()) {
        return 0.0;
    }
    1.0 - base_sum(db, cfg, &chance).clamp(0.0, 100.0) / 100.0
}

fn penetration(db: &dyn ModStore, cfg: &EvalConfig, kind: &str) -> f64 {
    let own = format!("{kind}Penetration");
    if ELEMENTAL.contains(&kind) {
        base_sum(db, cfg, &[&own, "ElementalPenetration"])
    } else {
        base_sum(db, cfg, &[&own])
    }
}

/// Enemy `DamageTaken` modifiers of a hit (`CalcOffence.lua:3538-3539, 3620-3628`), such as Shock.
fn damage_taken(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> f64 {
    let (inc, more) = damage_taken_mods(env, cfg, kind);
    (1.0 + inc / 100.0) * more
}

/// Increased and more enemy `DamageTaken` modifiers of a hit.
fn damage_taken_mods(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> (f64, f64) {
    let names = ["DamageTaken", &format!("{kind}DamageTaken")];
    let mut inc = env.enemy_db.sum(ModType::Inc, &names, cfg);
    if ELEMENTAL.contains(&kind) {
        inc += env
            .enemy_db
            .sum(ModType::Inc, &["ElementalDamageTaken"], cfg);
    }
    let global = EvalConfig::default();
    if cfg.flags.contains(ModFlags::PROJECTILE) {
        inc += env
            .enemy_db
            .sum(ModType::Inc, &["ProjectileDamageTaken"], &global);
        if cfg.flags.contains(ModFlags::ATTACK) {
            inc += env
                .enemy_db
                .sum(ModType::Inc, &["ProjectileAttackDamageTaken"], &global);
        }
    }
    if cfg
        .keyword_flags
        .intersects(KeywordFlags::TRAP | KeywordFlags::MINE)
    {
        inc += env
            .enemy_db
            .sum(ModType::Inc, &["TrapMineDamageTaken"], &global);
    }
    (inc, env.enemy_db.more(&names, cfg))
}

/// Increased and more damage over time of `kind` that the enemy takes: the enemy `DamageTaken`
/// and `DamageTakenOverTime` modifiers (`CalcOffence.lua:4632`, `:4902`, `:5253`, `:5876`).
pub(super) fn dot_damage_taken_mods(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> (f64, f64) {
    let kind_taken = format!("{kind}DamageTaken");
    let kind_over_time = format!("{kind}DamageTakenOverTime");
    let names = [
        "DamageTaken",
        "DamageTakenOverTime",
        &kind_taken,
        &kind_over_time,
    ];
    let mut inc = env.enemy_db.sum(ModType::Inc, &names, cfg);
    let mut more = env.enemy_db.more(&names, cfg);
    if ELEMENTAL.contains(&kind) {
        inc += env
            .enemy_db
            .sum(ModType::Inc, &["ElementalDamageTaken"], cfg);
        more *= env.enemy_db.more(&["ElementalDamageTaken"], cfg);
    }
    (inc, more)
}

/// Enemy resistance from modifiers, such as Scorch (`ElementalResist`) and curses, and the scale
/// of the total resistance.
fn enemy_resist_modifiers(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> (f64, f64) {
    let own = format!("{kind}Resist");
    let names: &[&str] = if ELEMENTAL.contains(&kind) {
        &[&own, "ElementalResist"]
    } else {
        &[&own]
    };
    let added = env.enemy_db.sum(ModType::Base, names, cfg);
    (added, modlib::modifier(&env.enemy_db, cfg, names).max(0.0))
}

/// Enemy resistance after overrides, player resistance substitution, and curses.
pub(super) fn enemy_resistance(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> f64 {
    let floor = env.constants.misc.resist_floor;
    let name = format!("{kind}Resist");
    let shared = format!("Enemy{kind}ResistEqualToYours");
    let fixed = env
        .enemy_db
        .override_val(&[&name], cfg)
        .and_then(|v| v.as_number())
        .or_else(|| {
            env.db
                .flag(&[&shared], &EvalConfig::default())
                .then(|| env.db.get_stat(&name, &EvalConfig::default()))
        })
        .or_else(|| env.party_member.shared_stat(&shared, &name));
    env.enemy
        .resist_with(kind, floor, fixed, enemy_resist_modifiers(env, cfg, kind))
}

/// Damage type whose resistance applies to a hit of type `kind`, and that resistance. Some skills
/// use the highest or the lowest resistance of the enemy (`CalcOffence.lua`, "Find the lowest
/// resist of all the elements").
fn resisted_by<'k>(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    kind: &'k str,
) -> (&'k str, f64) {
    let own = (kind, enemy_resistance(env, cfg, kind));
    let chaos = kind == "Chaos";
    let highest = chaos && db.flag(&["ChaosDamageUsesHighestResistance"], cfg);
    let lowest = if chaos {
        db.flag(&["ChaosDamageUsesLowestResistance"], cfg)
    } else {
        db.flag(&["ElementalDamageUsesLowestResistance"], cfg)
    };
    if !highest && !lowest {
        return own;
    }
    ELEMENTAL
        .into_iter()
        .filter(|element| *element != kind && resist_use(env, db, cfg, element) > 0.0)
        .map(|element| (element, enemy_resistance(env, cfg, element)))
        .fold(own, |best, next| {
            let better = if highest {
                best.1 < next.1
            } else {
                best.1 > next.1
            };
            if better { next } else { best }
        })
}

/// Damage multiplier of the enemy defences for a hit of `average` damage of one type.
pub(super) fn multiplier(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    kind: &str,
    average: f64,
) -> f64 {
    if kind == "Physical" {
        return (1.0 - physical_resist(env, db, cfg, average) / 100.0)
            * damage_taken(env, cfg, kind);
    }
    resistance(env, db, cfg, kind).0.mult
}

/// The enemy resistance against a hit of `average` damage of one type, with the steps that
/// `breakdown.effMult` shows.
pub(super) fn hit_resistance(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    kind: &str,
    average: f64,
) -> Resistance {
    if kind != "Physical" {
        let (mut res, element) = resistance(env, db, cfg, kind);
        let yours = format!("Enemy{element}ResistEqualToYours");
        res.source = Some(if env.db.flag(&[&yours], &EvalConfig::default()) {
            format!("Your {element} Resistance")
        } else {
            element.to_owned()
        });
        return res;
    }
    let resist = physical_resist(env, db, cfg, average);
    let (taken_inc, taken_more) = damage_taken_mods(env, cfg, kind);
    Resistance {
        resist,
        taken_inc,
        taken_more,
        source: Some(kind.to_owned()),
        use_res: true,
        effective: resist,
        inverted: -resist,
        mult: multiplier(env, db, cfg, kind, average),
        ..Resistance::default()
    }
}

/// The enemy resistance against an elemental or chaos hit, and the type of the resistance.
fn resistance<'k>(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    kind: &'k str,
) -> (Resistance, &'k str) {
    let (element, resist) = resisted_by(env, db, cfg, kind);
    let invert_chance = if ELEMENTAL.contains(&kind) {
        db.sum(
            ModType::Base,
            &[
                "HitsInvertEleResChance",
                &format!("HitsInvert{kind}ResChance"),
            ],
            cfg,
        )
        .clamp(0.0, 1.0)
    } else if kind == "Chaos" {
        db.sum(ModType::Base, &["HitsInvertChaosResChance"], cfg)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inverted = if invert_chance > 0.0 {
        (-resist).min(100.0)
    } else {
        -resist
    };
    let pen = penetration(db, cfg, element);
    let use_res = resist_use(env, db, cfg, kind);
    let cannot_ignore = ELEMENTAL.contains(&kind) && db.flag(&["CannotElePenIgnore"], cfg);
    let effective = if cannot_ignore {
        if invert_chance > 0.0 {
            resist * (1.0 - invert_chance) + inverted * invert_chance
        } else {
            resist
        }
    } else if invert_chance > 0.0 {
        ((resist - pen) * (1.0 - invert_chance) + (inverted - pen) * invert_chance) * use_res
    } else {
        (resist - pen) * use_res
    };
    let (taken_inc, taken_more) = damage_taken_mods(env, cfg, kind);
    let res = Resistance {
        resist,
        pen: if cannot_ignore { 0.0 } else { pen },
        taken_inc,
        taken_more,
        source: None,
        use_res: use_res > 0.0,
        invert_chance,
        effective,
        inverted,
        mult: (1.0 - effective / 100.0) * ((1.0 + taken_inc / 100.0) * taken_more),
    };
    (res, element)
}

/// Enemy damage taken multiplier of impales: the hit damage taken modifiers
/// (`CalcOffence.lua:5670-5673`).
pub(super) fn impale_damage_taken(env: &Env<'_>) -> f64 {
    let names = ["DamageTaken", "PhysicalDamageTaken", "ReflectedDamageTaken"];
    let cfg = EvalConfig {
        flags: ModFlags::HIT,
        ..EvalConfig::default()
    };
    (1.0 + env.enemy_db.sum(ModType::Inc, &names, &cfg) / 100.0) * env.enemy_db.more(&names, &cfg)
}
