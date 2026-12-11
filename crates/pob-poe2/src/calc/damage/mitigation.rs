//! Enemy mitigation of one damage type: resistance, penetration, armour, and damage taken
//! (`CalcOffence.lua:4340-4400`).

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::{ARMOUR_RATIO, CHAOS, Enemy, TYPES, as_strs, is_elemental};

/// Resistance of the enemy after penetration (`calcPenResist`).
fn after_penetration(resist: f64, minimum: f64, pen: f64) -> f64 {
    if resist > minimum {
        (resist - pen).max(minimum)
    } else {
        resist
    }
}

/// `calcHitResist`: `IgnoreNonNegativeEleRes` ignores a resistance that is not negative
/// (`CalcOffence.lua:470`).
fn hit_resist(resist: f64, minimum: f64, pen: f64, ignore_non_negative: bool) -> f64 {
    if ignore_non_negative && resist >= 0.0 {
        0.0
    } else {
        after_penetration(resist, minimum, pen)
    }
}

/// Effective resistance index and value considering lowest/highest elemental resist overrides.
fn resolve_resist_type(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    index: usize,
    can_deal: [bool; 5],
) -> (usize, f64) {
    let mut resist = enemy.calc_resist(cfg, index);
    let mut used = index;
    let ele_lowest = is_elemental(index) && db.flag(&["ElementalDamageUsesLowestResistance"], cfg);
    let chaos_lowest = index == CHAOS && db.flag(&["ChaosDamageUsesLowestResistance"], cfg);
    let chaos_highest = index == CHAOS && db.flag(&["ChaosDamageUsesHighestResistance"], cfg);
    if !ele_lowest && !chaos_lowest && !chaos_highest {
        return (used, resist);
    }
    for (ele, allowed) in can_deal.iter().enumerate().take(4).skip(1) {
        if !*allowed || ele == index {
            continue;
        }
        let cand = enemy.calc_resist(cfg, ele);
        let better = if chaos_highest {
            cand > resist
        } else {
            cand < resist
        };
        if better {
            resist = cand;
            used = ele;
        }
    }
    (used, resist)
}

fn eval_taken_mult(
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    index: usize,
    is_trap_or_mine: bool,
) -> f64 {
    let kind = TYPES[index];
    let mut taken_names = vec!["DamageTaken".to_owned(), format!("{kind}DamageTaken")];
    if is_elemental(index) {
        taken_names.push("ElementalDamageTaken".to_owned());
    }
    let taken_strs = as_strs(&taken_names);
    let mut taken_inc = enemy.db.sum(ModType::Inc, &taken_strs, cfg);
    if cfg.flags.contains(ModFlags::PROJECTILE) {
        taken_inc += enemy.db.sum(ModType::Inc, &["ProjectileDamageTaken"], cfg);
        if cfg.flags.contains(ModFlags::ATTACK) {
            taken_inc += enemy
                .db
                .sum(ModType::Inc, &["ProjectileAttackDamageTaken"], cfg);
        }
    }
    if is_trap_or_mine {
        taken_inc += enemy.db.sum(ModType::Inc, &["TrapMineDamageTaken"], cfg);
    }
    let taken_more = enemy.db.more(&taken_strs, cfg);
    ((1.0 + taken_inc / 100.0) * taken_more).max(0.0)
}

fn physical_mitigation(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    average: f64,
) -> f64 {
    if db.flag(&["IgnoreEnemyPhysicalDamageReduction"], cfg) {
        return 1.0;
    }
    let enemy_armour = if db.flag(&["IgnoreEnemyArmour"], cfg) {
        0.0
    } else {
        let ignored = enemy.db.combine(&["IgnoreArmour"], cfg);
        if enemy.armour > 0.0 {
            (enemy.armour - ignored).max(0.0)
        } else {
            enemy.armour
        }
    };
    let armour_reduction = if enemy_armour == 0.0 && average == 0.0 {
        0.0
    } else if enemy_armour < 0.0 {
        let a = -enemy_armour;
        -(a / (a + average * ARMOUR_RATIO) * 100.0)
    } else {
        enemy_armour / (enemy_armour + average * ARMOUR_RATIO) * 100.0
    };
    let flat = enemy
        .db
        .sum(ModType::Base, &["PhysicalDamageReduction"], cfg)
        + db.sum(ModType::Base, &["EnemyPhysicalDamageReduction"], cfg);
    let ignore_armour_chance = db.sum(ModType::Base, &["ChanceToIgnoreEnemyArmour"], cfg) / 100.0;
    let resist = (flat + armour_reduction * (1.0 - ignore_armour_chance.min(1.0)))
        .max(-enemy.neg_armour_bonus_cap)
        .min(enemy.physical_cap);
    apply_reduction_ignore_chance(db, cfg, enemy, resist)
}

fn apply_reduction_ignore_chance(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    resist: f64,
) -> f64 {
    let ignore_reduction = db
        .sum(
            ModType::Base,
            &["ChanceToIgnoreEnemyPhysicalDamageReduction"],
            cfg,
        )
        .min(100.0);
    let ignore_reduction = if ignore_reduction > 0.0 && ignore_reduction < 100.0 {
        match enemy
            .config
            .text("ChanceToIgnoreEnemyPhysicalDamageReductionMode")
        {
            Some("MAX") => 100.0,
            Some("MIN") => 0.0,
            _ => ignore_reduction,
        }
    } else {
        ignore_reduction
    };
    if ignore_reduction >= 100.0 {
        return 1.0;
    }
    let partial = db.sum(
        ModType::Base,
        &["PartialIgnoreEnemyPhysicalDamageReduction"],
        &EvalConfig::default(),
    );
    let reduction =
        resist.min(0.0) + resist.max(0.0) * (1.0 - (ignore_reduction + partial) / 100.0);
    1.0 - reduction / 100.0
}

/// Whether hits ignore the resistance of the enemy to a damage type (`CalcOffence.lua:3575`).
fn ignores_resistance(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    index: usize,
) -> bool {
    let kind = TYPES[index];
    let elemental = is_elemental(index);
    if elemental && db.flag(&["CannotElePenIgnore"], cfg) {
        return false;
    }
    db.flag(&[&format!("Ignore{kind}Resistance")], cfg)
        || elemental && db.flag(&["IgnoreElementalResistances"], cfg)
        || enemy.db.flag(
            &[&format!("SelfIgnore{kind}Resistance")],
            &EvalConfig::default(),
        )
}

/// Enemy damage multiplier of one type (resistance/armour and `DamageTaken` INC/MORE).
pub(super) fn mitigation(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    index: usize,
    average: f64,
    can_deal: [bool; 5],
    is_trap_or_mine: bool,
) -> f64 {
    if !enemy.mitigates {
        return 1.0;
    }
    let eff_taken = eval_taken_mult(cfg, enemy, index, is_trap_or_mine);
    if index == 0 {
        return physical_mitigation(db, cfg, enemy, average) * eff_taken;
    }
    let (used_idx, resist) = resolve_resist_type(db, cfg, enemy, index, can_deal);
    let used_kind = TYPES[used_idx];
    let mut pen_names = vec![format!("{used_kind}Penetration")];
    let mut min_names = vec![format!("{used_kind}PenetrationMinimum")];
    if is_elemental(used_idx) {
        pen_names.push("ElementalPenetration".to_owned());
        min_names.push("ElementalPenetrationMinimum".to_owned());
    }
    let pen = db.sum(ModType::Base, &as_strs(&pen_names), cfg);
    let minimum = db.sum(ModType::Base, &as_strs(&min_names), cfg);
    let full_resist = is_elemental(index) && db.flag(&["CannotElePenIgnore"], cfg);
    let (ignore, minimum, pen) = if full_resist {
        (false, 0.0, 0.0)
    } else {
        let ignore = is_elemental(index) && db.flag(&["IgnoreNonNegativeEleRes"], cfg);
        (ignore, minimum, pen)
    };
    let normal = hit_resist(resist, minimum, pen, ignore);
    let invert = if is_elemental(index) {
        db.sum(ModType::Base, &["HitsInvertEleResChance"], cfg)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let effective = if invert > 0.0 {
        let inverted = hit_resist(-resist, minimum, pen, ignore);
        normal * (1.0 - invert) + inverted * invert
    } else {
        normal
    };
    if ignores_resistance(db, cfg, enemy, index) {
        eff_taken
    } else {
        (1.0 - effective / 100.0) * eff_taken
    }
}
