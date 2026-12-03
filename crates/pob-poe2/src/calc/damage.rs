//! Hit damage of a skill (`CalcOffence.lua` upstream): damage conversion, gain as extra, damage
//! modifiers, and enemy mitigation.

use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore, ModType, ModValue};

use super::config::ConfigView;

/// Damage types in conversion order.
pub(super) const TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];
/// Index of the first elemental type and of the chaos type in [`TYPES`].
const CHAOS: usize = 4;
/// Armour ratio of damage reduction (`data.misc.ArmourRatio`).
const ARMOUR_RATIO: f64 = 10.0;
/// Lowest and highest resistance of the enemy (`ResistFloor`, `MaxResistCap`).
const RESIST_FLOOR: f64 = -200.0;

/// Minimum and maximum damage by type, in [`TYPES`] order.
pub(super) type Damage = [(f64, f64); 5];

/// Index of each elemental type in [`TYPES`].
pub(super) fn is_elemental(index: usize) -> bool {
    (1..=3).contains(&index)
}

/// Conversion and gain tables of a skill.
#[derive(Debug, Default)]
pub(super) struct Tables {
    /// Share of damage of one type that turns into another type.
    pub convert: [[f64; 5]; 5],
    /// Share of damage that stays of its own type.
    pub keep: [f64; 5],
    /// Share of damage of one type that is also gained as another type.
    pub gain: [[f64; 5]; 5],
}

fn as_strs(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// Sums the `Base` modifiers of names that `format` builds for each source type.
fn sum_names(db: &dyn ModStore, cfg: &EvalConfig, names: &[String]) -> f64 {
    let list: Vec<&str> = names.iter().map(String::as_str).collect();
    db.sum(ModType::Base, &list, cfg).max(0.0)
}

/// Conversion shares from one type, scaled down when they pass 100% (`processDamageConversion`).
fn process_conversion(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    from: usize,
    skill: bool,
) -> ([f64; 5], f64) {
    let source = TYPES[from];
    let mut shares = [0.0; 5];
    let mut total = 0.0;
    for (to, target) in TYPES.iter().enumerate() {
        let mut names = if skill {
            vec![
                format!("SkillDamageConvertTo{target}"),
                format!("Skill{source}DamageConvertTo{target}"),
            ]
        } else {
            vec![
                format!("DamageConvertTo{target}"),
                format!("{source}DamageConvertTo{target}"),
            ]
        };
        if !skill && is_elemental(from) {
            names.push(format!("ElementalDamageConvertTo{target}"));
        }
        if !skill && from != CHAOS {
            names.push(format!("NonChaosDamageConvertTo{target}"));
        }
        shares[to] = sum_names(db, cfg, &names);
        total += shares[to];
    }
    if total > 100.0 {
        let factor = 100.0 / total;
        for share in &mut shares {
            *share *= factor;
        }
        total = 100.0;
    }
    for share in &mut shares {
        *share /= 100.0;
    }
    (shares, total)
}

/// A global conversion of a type: target type, share that it keeps, and shares it passes on.
type Staged = Vec<(usize, f64, [f64; 5])>;

/// Global conversions of the damage of `from`: of what is left unconverted and of what the skill
/// converted into other types.
fn stage_global(db: &dyn ModStore, cfg: &EvalConfig, tables: &Tables, from: usize) -> Staged {
    let mut staged = Vec::new();
    let unconverted = tables.keep[from];
    if unconverted > 0.0 {
        let (shares, total) = process_conversion(db, cfg, from, false);
        if total > 0.0 {
            staged.push((
                from,
                unconverted * (1.0 - total / 100.0),
                shares.map(|s| s * unconverted),
            ));
        }
    }
    for (to, amount) in tables.convert[from].iter().enumerate() {
        if *amount <= 0.0 {
            continue;
        }
        let (shares, total) = process_conversion(db, cfg, to, false);
        if total > 0.0 {
            staged.push((
                to,
                amount * (1.0 - total / 100.0),
                shares.map(|s| s * amount),
            ));
        }
    }
    staged
}

/// Applies the staged conversions of `from` at once and rounds each share to a whole percent,
/// as the game stores them.
fn apply_staged(tables: &mut Tables, from: usize, staged: Staged) {
    for (target, kept, shares) in staged {
        if target == from {
            tables.keep[from] = kept;
        } else {
            tables.convert[from][target] = kept;
        }
        for (slot, share) in tables.convert[from].iter_mut().zip(shares) {
            *slot += share;
        }
    }
    let mut whole = 0.0;
    for share in &mut tables.convert[from] {
        *share = (*share * 100.0).round() / 100.0;
        whole += *share * 100.0;
    }
    tables.keep[from] = 1.0 - (whole / 100.0).min(1.0);
}

/// Builds the conversion table of a skill.
fn conversion(db: &dyn ModStore, cfg: &EvalConfig) -> Tables {
    let mut tables = Tables::default();
    for from in 0..5 {
        let (shares, total) = process_conversion(db, cfg, from, true);
        tables.convert[from] = shares;
        tables.keep[from] = 1.0 - (total / 100.0).min(1.0);
    }
    for from in 0..5 {
        let staged = stage_global(db, cfg, &tables, from);
        apply_staged(&mut tables, from, staged);
    }
    tables
}

/// Share of `DamageGainAsRandom` that goes to element `to` for the `physMode` config value
/// (`CalcOffence.lua:1337-1353`). `Average` splits it in thirds over fire, cold, and lightning.
fn random_gain_share(db: &dyn ModStore, cfg: &EvalConfig, phys_mode: &str, to: usize) -> f64 {
    let value = match (phys_mode, TYPES[to]) {
        ("FIRE", "Fire") | ("COLD", "Cold") | ("LIGHTNING", "Lightning") => 1.0,
        ("AVERAGE", "Fire" | "Cold" | "Lightning") => 1.0 / 3.0,
        _ => 0.0,
    };
    let gain = db.sum(ModType::Base, &["DamageGainAsRandom"], cfg);
    if gain > 0.0 { value * gain } else { 0.0 }
}

/// Share of damage of `from` that is also gained as `to` (`gainTable`).
fn gain_share(db: &dyn ModStore, cfg: &EvalConfig, phys_mode: &str, from: usize, to: usize) -> f64 {
    let (source, target) = (TYPES[from], TYPES[to]);
    let mut names = vec![
        format!("DamageAs{target}"),
        format!("DamageGainAs{target}"),
        format!("{source}DamageAs{target}"),
        format!("{source}DamageGainAs{target}"),
    ];
    let mut skill = vec![
        format!("SkillDamageGainAs{target}"),
        format!("Skill{source}DamageGainAs{target}"),
    ];
    if is_elemental(from) {
        names.push(format!("ElementalDamageAs{target}"));
        names.push(format!("ElementalDamageGainAs{target}"));
        skill.push(format!("SkillElementalDamageGainAs{target}"));
    }
    if from != CHAOS {
        names.push(format!("NonChaosDamageAs{target}"));
        names.push(format!("NonChaosDamageGainAs{target}"));
        skill.push(format!("SkillNonChaosDamageGainAs{target}"));
    }
    let random = random_gain_share(db, cfg, phys_mode, to);
    let global = (db.sum(ModType::Base, &as_strs(&names), cfg) + random).max(0.0);
    (global + sum_names(db, cfg, &skill)) / 100.0
}

/// Builds the conversion and gain tables of a skill.
pub(super) fn tables(db: &dyn ModStore, cfg: &EvalConfig, phys_mode: &str) -> Tables {
    let mut tables = conversion(db, cfg);
    for (from, row) in tables.gain.iter_mut().enumerate() {
        for (to, share) in row.iter_mut().enumerate() {
            *share = gain_share(db, cfg, phys_mode, from, to);
        }
    }
    tables
}

/// Base damage after conversion and gain (`SummedMinBase` and `SummedMaxBase`).
pub(super) fn summed(base: &Damage, tables: &Tables) -> Damage {
    let converted = |to: usize| -> (f64, f64) {
        (0..5).fold((0.0, 0.0), |(lo, hi), from| {
            let share = tables.convert[from][to];
            (lo + base[from].0 * share, hi + base[from].1 * share)
        })
    };
    let mut result = [(0.0, 0.0); 5];
    for (to, slot) in result.iter_mut().enumerate() {
        let (conv_lo, conv_hi) = converted(to);
        let (mut gain_lo, mut gain_hi) = (0.0, 0.0);
        for from in 0..5 {
            let share = tables.gain[from][to];
            if share > 0.0 {
                let (c_lo, c_hi) = converted(from);
                gain_lo += (base[from].0 * tables.keep[from] + c_lo) * share;
                gain_hi += (base[from].1 * tables.keep[from] + c_hi) * share;
            }
        }
        *slot = (
            base[to].0 * tables.keep[to] + conv_lo + gain_lo,
            base[to].1 * tables.keep[to] + conv_hi + gain_hi,
        );
    }
    result
}

/// The enemy that the skill hits.
#[derive(Debug, Clone)]
pub(super) struct Enemy<'a> {
    /// Enemy modifier store (`enemyDB` upstream).
    pub db: &'a ModDB<'static>,
    /// Active build configuration (for configured resist max cap checks).
    pub config: &'a ConfigView,
    /// Effective enemy armour.
    pub armour: f64,
    /// Highest physical damage reduction.
    pub physical_cap: f64,
    /// Maximum damage bonus from negative enemy armour (`NegArmourDmgBonusCap`).
    pub neg_armour_bonus_cap: f64,
    /// Default maximum resistance in percent (`EnemyMaxResist`, 75).
    pub max_resist_base: f64,
}

impl Enemy<'_> {
    /// Calculates enemy resistance for `index` (`calcResistForType` upstream).
    pub(super) fn calc_resist(&self, cfg: &EvalConfig, index: usize) -> f64 {
        let kind = TYPES[index];
        let max_resist = if self.db.flag(&["DoNotChangeMaxResFromConfig"], cfg) {
            self.max_resist_base
        } else {
            self.config
                .number(&format!("enemy{kind}Resist"))
                .unwrap_or(self.max_resist_base)
                .max(self.max_resist_base)
                .min(90.0)
        };
        let raw = if let Some(ModValue::Number(n)) =
            self.db.override_val(&[&format!("{kind}Resist")], cfg)
        {
            n
        } else {
            let mut names = vec![format!("{kind}Resist")];
            if is_elemental(index) {
                names.push("ElementalResist".to_owned());
            }
            let strs = as_strs(&names);
            let base = self.db.sum(ModType::Base, &strs, cfg);
            let scale = ((1.0 + self.db.sum(ModType::Inc, &strs, cfg) / 100.0)
                * self.db.more(&strs, cfg))
            .max(0.0);
            base * scale
        };
        raw.clamp(RESIST_FLOOR, max_resist)
    }
}

/// Pre-mitigation stored hit/crit ranges and mitigated hit averages by damage type.
#[derive(Debug, Clone, Default)]
pub(super) struct HitPass {
    /// Pre-mitigation non-crit min/max/avg per type.
    pub stored_hit_min: [f64; 5],
    pub stored_hit_max: [f64; 5],
    pub stored_hit_avg: [f64; 5],
    /// Pre-mitigation crit min/max/avg per type.
    pub stored_crit_min: [f64; 5],
    pub stored_crit_max: [f64; 5],
    pub stored_crit_avg: [f64; 5],
    /// Mitigation multiplier per type of a non-crit hit (`effMult` including resistance).
    pub normal_mult: [f64; 5],
    /// Mitigation multiplier per type of a crit hit.
    pub crit_mult: [f64; 5],
    /// Total mitigated average damage of a non-crit hit.
    pub normal_mitigated: f64,
    /// Total mitigated average damage of a crit hit.
    pub crit_mitigated: f64,
    /// Whether the skill is allowed to deal each damage type (`not DealNo<Type>`).
    pub can_deal: [bool; 5],
}

/// Modifier names of a damage type: `Damage`, `<Type>Damage`, and `ElementalDamage`.
fn damage_names(index: usize) -> Vec<String> {
    let mut names = vec!["Damage".to_owned(), format!("{}Damage", TYPES[index])];
    if is_elemental(index) {
        names.push("ElementalDamage".to_owned());
    }
    names
}

/// Scales the damage of each type with its modifiers, as whole numbers (`calcDamage`).
pub(super) fn modified(db: &dyn ModStore, cfg: &EvalConfig, summed: &Damage) -> Damage {
    let mut result = [(0.0, 0.0); 5];
    for (index, (low, high)) in summed.iter().enumerate() {
        if *low == 0.0 && *high == 0.0 {
            continue;
        }
        let kind = TYPES[index];
        if db.flag(&[&format!("DealNo{kind}")], cfg) {
            continue;
        }
        let names = damage_names(index);
        let list: Vec<&str> = names.iter().map(String::as_str).collect();
        let scale = (1.0 + db.sum(ModType::Inc, &list, cfg) / 100.0) * db.more(&list, cfg);
        let min_more = db.more(&[&format!("Min{kind}Damage")], cfg);
        let max_more = db.more(&[&format!("Max{kind}Damage")], cfg);
        result[index] = (
            (low * scale * min_more).round(),
            (high * scale * max_more).round(),
        );
    }
    result
}

/// Resistance of the enemy after penetration (`calcPenResist`).
fn after_penetration(resist: f64, minimum: f64, pen: f64) -> f64 {
    if resist > minimum {
        (resist - pen).max(minimum)
    } else {
        resist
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
    let reduction = if enemy_armour == 0.0 && average == 0.0 {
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
    let resist = (flat + reduction)
        .max(-enemy.neg_armour_bonus_cap)
        .min(enemy.physical_cap);
    1.0 - resist / 100.0
}

/// Enemy damage multiplier of one type (resistance/armour and `DamageTaken` INC/MORE).
fn mitigation(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    index: usize,
    average: f64,
    can_deal: [bool; 5],
    is_trap_or_mine: bool,
) -> f64 {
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
    let normal = after_penetration(resist, minimum, pen);
    let invert = if is_elemental(index) {
        db.sum(ModType::Base, &["HitsInvertEleResChance"], cfg)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let effective = if invert > 0.0 {
        let inverted = after_penetration(-resist, minimum, pen);
        normal * (1.0 - invert) + inverted * invert
    } else {
        normal
    };
    (1.0 - effective / 100.0) * eff_taken
}

fn lucky_chance(db: &dyn ModStore, cfg: &EvalConfig, index: usize, is_crit: bool) -> f64 {
    let kind = TYPES[index];
    if db.flag(&["LuckyHits"], cfg)
        || (is_crit && db.flag(&["CritLucky"], cfg))
        || (!is_crit && index == 1 && db.flag(&["LightningNoCritLucky"], cfg))
        || (is_elemental(index) && db.flag(&["ElementalLuckHits"], cfg))
    {
        return 1.0;
    }
    (db.sum(
        ModType::Base,
        &[&format!("{kind}LuckyHitsChance"), "LuckyHitsChance"],
        cfg,
    ) / 100.0)
        .clamp(0.0, 1.0)
}

fn avg_roll(min: f64, max: f64, lucky: f64) -> f64 {
    let normal = f64::midpoint(min, max);
    let luck = min / 3.0 + 2.0 * max / 3.0;
    normal * (1.0 - lucky) + luck * lucky
}

/// Evaluates pre-mitigation ranges and mitigated normal/crit hit totals (`calcDamage` + `effMult`).
pub(super) fn evaluate_hits(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy<'_>,
    damage: &Damage,
    crit_multiplier: f64,
    is_trap_or_mine: bool,
) -> HitPass {
    let mut pass = HitPass::default();
    for (index, kind) in TYPES.iter().enumerate() {
        pass.can_deal[index] = !db.flag(&[&format!("DealNo{kind}"), "DealNoDamage"], cfg);
    }
    if !cfg.flags.contains(ModFlags::HIT) {
        return pass;
    }
    for (index, (low, high)) in damage.iter().enumerate() {
        if !pass.can_deal[index] || (*low == 0.0 && *high == 0.0) {
            continue;
        }
        let hit_min = *low;
        let hit_max = *high;
        let hit_avg = avg_roll(hit_min, hit_max, lucky_chance(db, cfg, index, false));
        pass.stored_hit_min[index] = hit_min;
        pass.stored_hit_max[index] = hit_max;
        pass.stored_hit_avg[index] = hit_avg;
        pass.normal_mult[index] = mitigation(
            db,
            cfg,
            enemy,
            index,
            hit_avg,
            pass.can_deal,
            is_trap_or_mine,
        );
        pass.normal_mitigated += hit_avg * pass.normal_mult[index];

        let crit_min = hit_min * crit_multiplier;
        let crit_max = hit_max * crit_multiplier;
        let crit_avg = avg_roll(crit_min, crit_max, lucky_chance(db, cfg, index, true));
        pass.stored_crit_min[index] = crit_min;
        pass.stored_crit_max[index] = crit_max;
        pass.stored_crit_avg[index] = crit_avg;
        if crit_multiplier > 0.0 {
            pass.crit_mult[index] = mitigation(
                db,
                cfg,
                enemy,
                index,
                crit_avg,
                pass.can_deal,
                is_trap_or_mine,
            );
            pass.crit_mitigated += crit_avg * pass.crit_mult[index];
        }
    }
    pass
}
