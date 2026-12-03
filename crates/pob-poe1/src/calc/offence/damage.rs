//! Hit damage of the main skill (`calcDamage` and the hit loop of `CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::conversion::ConversionTable;
use super::mitigation;
use super::skill::MainSkill;
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

/// Type flags of `dmgTypeFlags` in the order of [`DAMAGE_TYPES`].
const TYPE_FLAGS: [u8; 5] = [0x01, 0x02, 0x04, 0x08, 0x10];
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
fn base_range(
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
struct DamageCalc<'a> {
    db: &'a dyn ModStore,
    cfg: &'a EvalConfig,
    table: &'a ConversionTable,
    base: [(f64, f64); 5],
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
    fn damage(&self, kind: usize, path: u8, converting: bool) -> (f64, f64) {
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

/// Average damage of one hit type after conversion, enemy mitigation, and critical strikes.
#[derive(Debug, Clone, Copy, Default)]
struct Averages {
    hit: f64,
    crit: f64,
}

fn type_average(calc: &DamageCalc<'_>, env: &Env<'_>, index: usize, crit_mult: Option<f64>) -> f64 {
    let kind = DAMAGE_TYPES[index];
    let (min, max) = calc.damage(index, 0, false);
    let scale = calc.table.kept[index] * crit_mult.unwrap_or(1.0);
    let average = f64::midpoint(min * scale, max * scale);
    if average == 0.0 {
        return 0.0;
    }
    average * mitigation::multiplier(env, calc.db, calc.cfg, kind, average)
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
    let table = ConversionTable::build(db, cfg);
    let mut base = [(0.0, 0.0); 5];
    for (index, slot) in base.iter_mut().enumerate() {
        *slot = base_range(env, skill, db, cfg, index);
    }
    let mut totals = Averages::default();
    for pass in [true, false] {
        let mut cfg = cfg.clone();
        cfg.conditions.insert("CriticalStrike".to_owned(), pass);
        let calc = DamageCalc {
            db,
            cfg: &cfg,
            table: &table,
            base,
        };
        for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
            if db.flag(&[&format!("DealNo{kind}"), "DealNoDamage"], &cfg) {
                continue;
            }
            let average = type_average(&calc, env, index, pass.then_some(crit_mult));
            let key = if pass { "CritAverage" } else { "HitAverage" };
            out.set(&format!("{kind}{key}"), average);
            if pass {
                totals.crit += average;
            } else {
                totals.hit += average;
            }
        }
    }
    let chance = crit / 100.0;
    totals.hit * (1.0 - chance) + totals.crit * chance
}
