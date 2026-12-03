//! Hit damage of the main skill (`calcDamage` and the hit loop of `CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::conversion::ConversionTable;
use super::mitigation;
use super::skill::MainSkill;
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

/// Type flags of `dmgTypeFlags` in the order of [`DAMAGE_TYPES`].
pub(super) const TYPE_FLAGS: [u8; 5] = [0x01, 0x02, 0x04, 0x08, 0x10];
const ELEMENTAL_FLAGS: u8 = 0x0E;

/// Spell base damage from the skill stats (`spell_minimum_base_*_damage`).
fn spell_base(skill: &MainSkill<'_>, env: &Env<'_>, kind: &str) -> (f64, f64) {
    let stats = skill.stats(env);
    let value = |prefix: &str| {
        let key = format!("{prefix}_{}_damage", kind.to_lowercase());
        stats.get(&key).copied().unwrap_or(0.0)
    };
    (value("spell_minimum_base"), value("spell_maximum_base"))
}

/// Base damage of the skill source and the added damage, for one type (`<Type>MinBase`).
pub(super) fn base_range(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    index: usize,
) -> (f64, f64) {
    let kind = DAMAGE_TYPES[index];
    let (min, max) = if skill.is_attack() {
        skill
            .weapon
            .as_ref()
            .map_or((0.0, 0.0), |w| w.damage[index])
    } else {
        spell_base(skill, env, kind)
    };
    let multiplier = skill.level.and_then(|l| l.base_multiplier).unwrap_or(1.0);
    let effectiveness = skill
        .level
        .and_then(|l| l.damage_effectiveness)
        .or(skill.skill.damage_effectiveness)
        .unwrap_or(1.0);
    let added_mult = modifier(db, cfg, &[&format!("Added{kind}Damage"), "AddedDamage"]);
    let added = |suffix: &str| {
        db.sum(ModType::Base, &[&format!("{kind}{suffix}")], cfg) * effectiveness * added_mult
    };
    (
        min * multiplier + added("Min"),
        max * multiplier + added("Max"),
    )
}

/// Everything that `calcDamage` reads.
pub(super) struct DamageCalc<'a> {
    pub(super) db: &'a dyn ModStore,
    pub(super) cfg: &'a EvalConfig,
    pub(super) table: &'a ConversionTable,
    pub(super) base: [(f64, f64); 5],
}

impl DamageCalc<'_> {
    /// Names of the damage modifiers that apply along a conversion path.
    fn mod_names(flags: u8) -> Vec<String> {
        let mut names = vec!["Damage".to_owned()];
        for (kind, flag) in DAMAGE_TYPES.iter().zip(TYPE_FLAGS) {
            if flags & flag != 0 {
                names.push(format!("{kind}Damage"));
            }
            if *kind == "Fire" && flags & ELEMENTAL_FLAGS != 0 {
                names.push("ElementalDamage".to_owned());
            }
        }
        names
    }

    /// Damage of one type, including damage converted from earlier types. Paths that are still
    /// converting stay fractional.
    pub(super) fn damage(&self, kind: usize, path: u8, converting: bool) -> (f64, f64) {
        let path = path | TYPE_FLAGS[kind];
        let (mut add_min, mut add_max) = (0.0, 0.0);
        for source in 0..kind {
            let mult = self.table.to[source][kind];
            if mult > 0.0 {
                let (min, max) = self.damage(source, path, true);
                add_min += min * mult;
                add_max += max * mult;
            }
        }
        let (base_min, base_max) = self.base[kind];
        if base_min == 0.0 && base_max == 0.0 {
            return Self::finish((add_min, add_max), converting);
        }
        let names = Self::mod_names(path);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (db, cfg) = (self.db, self.cfg);
        let inc = 1.0 + db.sum(ModType::Inc, &names, cfg) / 100.0;
        let more = db.more(&names, cfg);
        let name = DAMAGE_TYPES[kind];
        let side = |generic: &str, prefix: &str, base: f64, added: f64| {
            let specific = [format!("{prefix}{name}Damage")];
            let specific: Vec<&str> = specific.iter().map(String::as_str).collect();
            let inc_side = 1.0 + db.sum(ModType::Inc, &specific, cfg) / 100.0;
            (base * inc * more * db.more(&[generic], cfg) + added)
                * db.more(&specific, cfg)
                * inc_side
        };
        let min = side("MinDamage", "Min", base_min, add_min);
        let max = side("MaxDamage", "Max", base_max, add_max);
        Self::finish((min, max), converting)
    }

    fn finish((min, max): (f64, f64), converting: bool) -> (f64, f64) {
        if converting {
            (min, max)
        } else {
            (round(min), round(max))
        }
    }
}

/// Chances in percent to deal double and triple damage. Triple damage overrides double damage.
pub(super) fn double_triple(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
) -> (f64, f64) {
    let dd_base = db.sum(ModType::Base, &["DoubleDamageChance"], cfg)
        + db.sum(ModType::Base, &["DoubleDamageChanceOnCrit"], cfg) * crit_chance / 100.0;
    let td_on_crit = db
        .sum(ModType::Base, &["TripleDamageChanceOnCrit"], cfg)
        .min(100.0);
    let td = (db.sum(ModType::Base, &["TripleDamageChance"], cfg)
        + env
            .enemy_db
            .sum(ModType::Base, &["SelfTripleDamageChance"], cfg)
        + td_on_crit * crit_chance / 100.0)
        .clamp(0.0, 100.0);
    let dd = dd_base.clamp(0.0, 100.0);
    ((dd - td * dd / 100.0).max(0.0), td)
}

fn double_triple_mult(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, crit_chance: f64) -> f64 {
    let (dd, td) = double_triple(env, db, cfg, crit_chance);
    1.0 + dd / 100.0 + 2.0 * td / 100.0
}

fn type_average(
    calc: &DamageCalc<'_>,
    env: &Env<'_>,
    index: usize,
    crit_mult: Option<f64>,
    hit_scale: f64,
) -> (f64, f64) {
    let kind = DAMAGE_TYPES[index];
    let (min, max) = calc.damage(index, 0, false);
    let scale = calc.table.kept[index] * crit_mult.unwrap_or(1.0) * hit_scale;
    let raw_avg = f64::midpoint(min * scale, max * scale);
    if raw_avg == 0.0 {
        return (0.0, 0.0);
    }
    let mitigated = raw_avg * mitigation::multiplier(env, calc.db, calc.cfg, kind, raw_avg);
    (mitigated, raw_avg)
}

fn eval_hit_pass(
    env: &Env<'_>,
    base_calc: &DamageCalc<'_>,
    crit_mult: Option<f64>,
    hit_scale: f64,
    out: &mut Poe1CalcOutput,
) -> (f64, f64) {
    let can_hit = base_calc.cfg.flags.contains(ModFlags::HIT);
    let mut pass_cfg = base_calc.cfg.clone();
    pass_cfg
        .conditions
        .insert("CriticalStrike".to_owned(), crit_mult.is_some());
    let calc = DamageCalc {
        db: base_calc.db,
        cfg: &pass_cfg,
        table: base_calc.table,
        base: base_calc.base,
    };
    let key = if crit_mult.is_some() {
        "CritAverage"
    } else {
        "HitAverage"
    };
    let mut total = 0.0;
    let mut phys_raw = 0.0;
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let blocked = !can_hit
            || base_calc
                .db
                .flag(&[&format!("DealNo{kind}"), "DealNoDamage"], &pass_cfg);
        let (average, raw_avg) = if blocked {
            (0.0, 0.0)
        } else {
            type_average(&calc, env, index, crit_mult, hit_scale)
        };
        out.set(&format!("{kind}{key}"), average);
        if *kind == "Physical" {
            phys_raw = raw_avg;
        }
        total += average;
    }
    (total, phys_raw)
}

/// Sets the per-type averages and returns the average hit, including critical strikes.
pub(super) fn average_hit(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (crit, crit_mult): (f64, f64),
    out: &mut Poe1CalcOutput,
) -> f64 {
    if !cfg.flags.contains(ModFlags::HIT) {
        for kind in DAMAGE_TYPES {
            out.set(&format!("{kind}CritAverage"), 0.0);
            out.set(&format!("{kind}HitAverage"), 0.0);
        }
        out.set("impaleStoredHitAvg", 0.0);
        return 0.0;
    }
    let table = ConversionTable::build(db, cfg);
    let mut base = [(0.0, 0.0); 5];
    for (index, slot) in base.iter_mut().enumerate() {
        *slot = base_range(env, skill, db, cfg, index);
    }
    let hit_scale = double_triple_mult(env, db, cfg, crit);
    let base_calc = DamageCalc {
        db,
        cfg,
        table: &table,
        base,
    };
    let (crit_total, phys_raw_crit) =
        eval_hit_pass(env, &base_calc, Some(crit_mult), hit_scale, out);
    let (hit_total, phys_raw_hit) = eval_hit_pass(env, &base_calc, None, hit_scale, out);
    let chance = crit / 100.0;
    out.set(
        "impaleStoredHitAvg",
        phys_raw_crit * chance + phys_raw_hit * (1.0 - chance),
    );
    hit_total * (1.0 - chance) + crit_total * chance
}
