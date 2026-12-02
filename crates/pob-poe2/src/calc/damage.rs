//! Hit damage of a skill (`CalcOffence.lua` upstream): damage conversion, gain as extra, damage
//! modifiers, and enemy mitigation.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// Damage types in conversion order.
pub(super) const TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];
/// Index of the first elemental type and of the chaos type in [`TYPES`].
const CHAOS: usize = 4;
/// Armour ratio of damage reduction (`data.misc.ArmourRatio`).
const ARMOUR_RATIO: f64 = 10.0;
/// Lowest and highest resistance of the enemy (`ResistFloor`, `MaxResistCap`).
const RESIST_FLOOR: f64 = -200.0;
/// Lowest enemy damage reduction from armour (`NegArmourDmgBonusCap`).
const ARMOUR_BONUS_CAP: f64 = 90.0;

/// Minimum and maximum damage by type, in [`TYPES`] order.
pub(super) type Damage = [(f64, f64); 5];

fn is_elemental(index: usize) -> bool {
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

/// Share of damage of `from` that is also gained as `to` (`gainTable`).
fn gain_share(db: &dyn ModStore, cfg: &EvalConfig, from: usize, to: usize) -> f64 {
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
    (sum_names(db, cfg, &names) + sum_names(db, cfg, &skill)) / 100.0
}

/// Builds the conversion and gain tables of a skill.
pub(super) fn tables(db: &dyn ModStore, cfg: &EvalConfig) -> Tables {
    let mut tables = conversion(db, cfg);
    for (from, row) in tables.gain.iter_mut().enumerate() {
        for (to, share) in row.iter_mut().enumerate() {
            *share = gain_share(db, cfg, from, to);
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
pub(super) struct Enemy {
    /// Resistance by type in [`TYPES`] order. The physical entry is not used.
    pub resist: [f64; 5],
    /// Highest resistance of the enemy.
    pub max_resist: f64,
    /// Armour.
    pub armour: f64,
    /// Highest physical damage reduction.
    pub physical_cap: f64,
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
        let names = damage_names(index);
        let list: Vec<&str> = names.iter().map(String::as_str).collect();
        let scale = (1.0 + db.sum(ModType::Inc, &list, cfg) / 100.0) * db.more(&list, cfg);
        let kind = TYPES[index];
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

/// Multiplier of the damage of one type from the enemy (resistance, penetration, armour).
fn mitigation(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy,
    index: usize,
    average: f64,
) -> f64 {
    let kind = TYPES[index];
    if index == 0 {
        if db.flag(&["IgnoreEnemyPhysicalDamageReduction"], cfg) {
            return 1.0;
        }
        let ignored = db.sum(ModType::Base, &["IgnoreArmour"], cfg);
        let armour = (enemy.armour - ignored).max(0.0);
        let reduction = if armour == 0.0 && average == 0.0 {
            0.0
        } else {
            armour / (armour + average * ARMOUR_RATIO) * 100.0
        };
        let flat = db.sum(ModType::Base, &["EnemyPhysicalDamageReduction"], cfg);
        let resist = (flat + reduction)
            .max(-ARMOUR_BONUS_CAP)
            .min(enemy.physical_cap);
        return 1.0 - resist / 100.0;
    }
    let elemental = is_elemental(index);
    let mut names = vec![format!("{kind}Penetration")];
    let mut minimum_names = vec![format!("{kind}PenetrationMinimum")];
    if elemental {
        names.push("ElementalPenetration".to_owned());
        minimum_names.push("ElementalPenetrationMinimum".to_owned());
    }
    let pen = db.sum(ModType::Base, &as_strs(&names), cfg);
    let minimum = db.sum(ModType::Base, &as_strs(&minimum_names), cfg);
    let resist = enemy.resist[index].clamp(RESIST_FLOOR, enemy.max_resist);
    let effective = after_penetration(resist, minimum, pen);
    1.0 - effective / 100.0
}

/// Average damage of one hit: `scale` multiplies the damage before enemy mitigation. The
/// physical part of a hit that uses `Hits ignore` flags is handled in [`mitigation`].
pub(super) fn average_hit(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    enemy: &Enemy,
    damage: &Damage,
    scale: f64,
) -> f64 {
    damage
        .iter()
        .enumerate()
        .map(|(index, (low, high))| {
            let average = (low + high) / 2.0 * scale;
            if average == 0.0 {
                0.0
            } else {
                average * mitigation(db, cfg, enemy, index, average)
            }
        })
        .sum()
}
