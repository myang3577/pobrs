//! Enemy mitigation of one damage type: resistance, penetration, armor, and damage taken
//! (`CalcOffence.lua:4340-4400`).

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::{CHAOS, Enemy, TYPES, as_strs, is_elemental};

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

/// Increased and more damage taken of the enemy from one type.
fn eval_taken(
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    index: usize,
    is_trap_or_mine: bool,
) -> (f64, f64) {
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
    (taken_inc, enemy.db.more(&taken_strs, cfg))
}

/// Physical damage reduction of the enemy in percent.
fn physical_reduction(db: &dyn ModStore, cfg: &EvalConfig, enemy: &Enemy<'_>, average: f64) -> f64 {
    if db.flag(&["IgnoreEnemyPhysicalDamageReduction"], cfg) {
        return 0.0;
    }
    let enemy_armor = if db.flag(&["IgnoreEnemyArmour"], cfg) {
        0.0
    } else {
        let ignored = enemy.db.combine(&["IgnoreArmour"], cfg);
        if enemy.armor > 0.0 {
            (enemy.armor - ignored).max(0.0)
        } else {
            enemy.armor
        }
    };
    let armor_reduction = if enemy_armor == 0.0 && average == 0.0 {
        0.0
    } else if enemy_armor < 0.0 {
        let a = -enemy_armor;
        -(a / (a + average * enemy.misc.armor_ratio) * 100.0)
    } else {
        enemy_armor / (enemy_armor + average * enemy.misc.armor_ratio) * 100.0
    };
    let flat = enemy
        .db
        .sum(ModType::Base, &["PhysicalDamageReduction"], cfg)
        + db.sum(ModType::Base, &["EnemyPhysicalDamageReduction"], cfg);
    let ignore_armor_chance = db.sum(ModType::Base, &["ChanceToIgnoreEnemyArmour"], cfg) / 100.0;
    let resist = (flat + armor_reduction * (1.0 - ignore_armor_chance.min(1.0)))
        .max(-enemy.misc.neg_armor_dmg_bonus_cap)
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
        return 0.0;
    }
    let partial = db.sum(
        ModType::Base,
        &["PartialIgnoreEnemyPhysicalDamageReduction"],
        &EvalConfig::default(),
    );
    resist.min(0.0) + resist.max(0.0) * (1.0 - (ignore_reduction + partial) / 100.0)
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

/// Enemy mitigation of one damage type, with the values that upstream's breakdown shows
/// (`breakdown.effMult`).
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct Mitigation {
    /// Resistance (or physical damage reduction) of the enemy, before penetration.
    pub resist: f64,
    /// Penetration.
    pub pen: f64,
    /// Lowest resistance that penetration gives.
    pub min_pen: f64,
    /// Increased damage taken.
    pub taken_inc: f64,
    /// More damage taken.
    pub taken_more: f64,
    /// Whether the resistance applies.
    pub uses_resist: bool,
    /// Whether penetration and ignoring cannot change the resistance (`CannotElePenIgnore`).
    pub cannot_pen_ignore: bool,
    /// Whether non-negative elemental resistance is ignored (`IgnoreNonNegativeEleRes`).
    pub ignore_non_negative_ele_res: bool,
    /// Chance to invert the resistance, from 0 to 1.
    pub invert: f64,
    /// Resistance of a hit that does not invert it, after penetration.
    pub normal: f64,
    /// Resistance of a hit that inverts it, after penetration.
    pub inverted: f64,
    /// Resistance that applies.
    pub effective: f64,
    /// Index of the type whose resistance applies.
    pub source: usize,
    /// Damage multiplier.
    pub mult: f64,
}

/// Enemy damage multiplier of one type (resistance/armor and `DamageTaken` INC/MORE).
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
    mitigation_parts(db, cfg, enemy, (index, average), can_deal, is_trap_or_mine).mult
}

/// Enemy mitigation of the damage of type `index` of a hit with `average` damage.
pub(in crate::calc) fn mitigation_parts(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    (index, average): (usize, f64),
    can_deal: [bool; 5],
    is_trap_or_mine: bool,
) -> Mitigation {
    let (taken_inc, taken_more) = eval_taken(cfg, enemy, index, is_trap_or_mine);
    let eff_taken = ((1.0 + taken_inc / 100.0) * taken_more).max(0.0);
    let mut parts = Mitigation {
        taken_inc,
        taken_more,
        source: index,
        uses_resist: true,
        ..Mitigation::default()
    };
    if index == 0 {
        let resist = physical_reduction(db, cfg, enemy, average);
        parts.resist = resist;
        parts.normal = resist;
        parts.effective = resist;
        parts.mult = (1.0 - resist / 100.0) * eff_taken;
        return parts;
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
    let (ignore, min_used, pen_used) = if full_resist {
        (false, 0.0, 0.0)
    } else {
        let ignore = is_elemental(index) && db.flag(&["IgnoreNonNegativeEleRes"], cfg);
        (ignore, minimum, pen)
    };
    let normal = hit_resist(resist, min_used, pen_used, ignore);
    let invert = if is_elemental(index) {
        db.sum(ModType::Base, &["HitsInvertEleResChance"], cfg)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inverted = hit_resist(-resist, min_used, pen_used, ignore);
    let effective = if invert > 0.0 {
        normal * (1.0 - invert) + inverted * invert
    } else {
        normal
    };
    let uses_resist = !ignores_resistance(db, cfg, enemy, index);
    Mitigation {
        resist,
        pen,
        min_pen: minimum,
        taken_inc,
        taken_more,
        uses_resist,
        cannot_pen_ignore: full_resist,
        ignore_non_negative_ele_res: ignore,
        invert,
        normal,
        inverted,
        effective,
        source: used_idx,
        mult: if uses_resist {
            (1.0 - effective / 100.0) * eff_taken
        } else {
            eff_taken
        },
    }
}
