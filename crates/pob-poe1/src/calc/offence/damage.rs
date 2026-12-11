//! Hit damage of the main skill (`calcDamage` and the hit loop of `CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore, ModType};

use super::conversion::{ConversionTable, apply_damage_conversions};
use super::crit::{self, Crit};
use super::hit::ruthless::RuthlessBlows;
use super::mitigation;
use super::skill::MainSkill;
use super::skill_misc;
use crate::calc::{
    modlib::{modifier, round, skill_data_num},
    output::Poe1CalcOutput,
    setup::Env,
    weapon::DAMAGE_TYPES,
};

/// Type flags of `dmgTypeFlags` in the order of [`DAMAGE_TYPES`].
pub(super) const TYPE_FLAGS: [u8; 5] = [0x01, 0x02, 0x04, 0x08, 0x10];
const ELEMENTAL_FLAGS: u8 = 0x0E;

/// Keeps the projectile stats of the skill for its modifiers, for example those that apply when
/// its projectiles pierce.
pub(super) fn share_projectile_stats(db: &mut ModDB<'_>, out: &Poe1CalcOutput) {
    // Skill modifiers (e.g. Arc `PerStat("ChainRemaining")`) read these before hit damage.
    for stat in [
        "ChainMax",
        "Chain",
        "ChainRemaining",
        "PierceCount",
        "PiercedCount",
        "ProjectileCount",
    ] {
        if out.stats.contains_key(stat) {
            db.state.set_stat(stat, out.stat(stat));
        }
    }
}

/// Applies modifiers that depend on the skill's rate, projectiles, or critical strikes.
pub(super) fn prepare_hit(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    crit: &Crit,
    out: &mut Poe1CalcOutput,
) {
    skill_misc::apply_pacts(env, skill, db, cfg, out);
    share_projectile_stats(db, out);
    crit::apply_pulse_damage(db, skill, cfg, crit);
    apply_damage_conversions(env, db, cfg);
}

/// Base damage of one type from the skill data, for example `FireMin` or `setOffHandPhysicalMin`.
fn skill_range(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    kind: &str,
) -> (f64, f64) {
    let prefix = if skill.has_flag("shieldAttack") {
        "setOffHand"
    } else {
        ""
    };
    let value =
        |suffix: &str| skill_data_num(db, cfg, &format!("{prefix}{kind}{suffix}")).unwrap_or(0.0);
    if prefix.is_empty() {
        (
            value("Min") + value("BonusMin"),
            value("Max") + value("BonusMax"),
        )
    } else {
        (value("Min"), value("Max"))
    }
}

/// Base damage of the skill source, which is the weapon of an attack, for one type.
pub(super) fn source_range(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    index: usize,
) -> (f64, f64) {
    match skill.weapon.as_ref() {
        Some(weapon) if skill.is_attack() && !skill.has_flag("shieldAttack") => {
            weapon.damage[index]
        }
        None if skill.is_attack() => (0.0, 0.0),
        _ => skill_range(skill, db, cfg, DAMAGE_TYPES[index]),
    }
}

/// Type of damage that all added damage of the skill has, instead of its own type.
fn added_damage_type(db: &dyn ModStore, cfg: &EvalConfig) -> Option<&'static str> {
    ["Lightning", "Cold"]
        .into_iter()
        .find(|kind| db.flag(&[&format!("AllAddedDamageAs{kind}")], cfg))
}

/// Added damage of one type (`<Type>Min` or `<Type>Max`).
fn added_damage(db: &dyn ModStore, cfg: &EvalConfig, kind: &str, suffix: &str) -> f64 {
    let total = |kind: &str| db.sum(ModType::Base, &[&format!("{kind}{suffix}")], cfg);
    let Some(target) = added_damage_type(db, cfg) else {
        return total(kind);
    };
    // The added damage of Elemental Hit keeps its type.
    let kept = |kind: &str| -> f64 {
        db.tabulate(Some(ModType::Base), &[&format!("{kind}{suffix}")], cfg)
            .iter()
            .filter(|entry| {
                let source = entry.source_mod.source.as_deref();
                source.is_some_and(|source| source.contains("ElementalHit"))
            })
            .filter_map(|entry| entry.value.as_number())
            .sum()
    };
    if kind != target {
        return kept(kind);
    }
    let others = DAMAGE_TYPES.iter().filter(|other| **other != target);
    total(target) + others.map(|other| total(other) - kept(other)).sum::<f64>()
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
    let (min, max) = source_range(skill, db, cfg, index);
    let multiplier = skill
        .level
        .and_then(|l| l.base_multiplier)
        .or_else(|| skill_data_num(db, cfg, "baseMultiplier"))
        .unwrap_or(1.0);
    let effectiveness = skill
        .level
        .and_then(|l| l.damage_effectiveness)
        .or_else(|| skill_data_num(db, cfg, "damageEffectiveness"))
        .unwrap_or(1.0);
    let added_mult = modifier(db, cfg, &[&format!("Added{kind}Damage"), "AddedDamage"]);
    let added = |suffix: &str| {
        let own = added_damage(db, cfg, kind, suffix);
        let from_enemy = env
            .enemy_db
            .sum(ModType::Base, &[&format!("Self{kind}{suffix}")], cfg);
        (own + from_enemy) * effectiveness * added_mult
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
    pub(super) fn mod_names(flags: u8) -> Vec<String> {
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
    out: &Poe1CalcOutput,
) -> (f64, f64) {
    let enemy_sum = |name: &str| {
        if env.mode.effective() {
            env.enemy_db.sum(ModType::Base, &[name], cfg)
        } else {
            0.0
        }
    };
    let dd_on_crit = db
        .sum(ModType::Base, &["DoubleDamageChanceOnCrit"], cfg)
        .min(100.0);
    let dd_base = db.sum(ModType::Base, &["DoubleDamageChance"], cfg)
        + enemy_sum("SelfDoubleDamageChance")
        + dd_on_crit * crit_chance / 100.0;
    let td_on_crit = db
        .sum(ModType::Base, &["TripleDamageChanceOnCrit"], cfg)
        .min(100.0);
    let td = (db.sum(ModType::Base, &["TripleDamageChance"], cfg)
        + enemy_sum("SelfTripleDamageChance")
        + td_on_crit * crit_chance / 100.0)
        .clamp(0.0, 100.0);
    let dd = match out.stats.get("IntimidatingUpTimeRatio") {
        Some(_) if super::timing::warcry::max_hit(db) => 100.0,
        Some(uptime) => dd_base + uptime,
        None => dd_base,
    };
    let dd = dd.clamp(0.0, 100.0);
    ((dd - td * dd / 100.0).max(0.0), td)
}

fn double_triple_mult(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
    out: &Poe1CalcOutput,
) -> f64 {
    let (dd, td) = double_triple(env, db, cfg, crit_chance, out);
    1.0 + dd / 100.0 + 2.0 * td / 100.0
}

fn type_average(
    calc: &DamageCalc<'_>,
    env: &Env<'_>,
    index: usize,
    crit_mult: Option<f64>,
    hit_scale: f64,
) -> (f64, f64, f64, f64, f64) {
    let kind = DAMAGE_TYPES[index];
    let (min, max) = calc.damage(index, 0, false);
    let kept = calc.table.kept[index];
    let scale = kept * crit_mult.unwrap_or(1.0) * hit_scale;
    let (raw_min, raw_max) = (min * scale, max * scale);
    let (chance, rolls, luck_rolls) = damage_rolls(calc.db, calc.cfg, kind, crit_mult.is_some());
    let not_lucky = f64::midpoint(raw_min, raw_max);
    let raw_avg = if chance >= 0.0 {
        let lucky = (raw_min + (luck_rolls - 1.0) * raw_max) / luck_rolls;
        not_lucky * (1.0 - chance) + lucky * chance
    } else {
        let unlucky = ((luck_rolls - 1.0) * raw_min + raw_max) / luck_rolls;
        let abs = chance.abs();
        not_lucky * (1.0 - abs) + unlucky * abs
    };
    if raw_avg == 0.0 {
        return (0.0, 0.0, 0.0, 0.0, rolls);
    }
    let mit = if env.mode.effective() {
        mitigation::multiplier(env, calc.db, calc.cfg, kind, raw_avg)
    } else {
        1.0
    };
    (raw_avg * mit, raw_avg, raw_min * mit, raw_max * mit, rolls)
}

fn damage_rolls(db: &dyn ModStore, cfg: &EvalConfig, kind: &str, is_crit: bool) -> (f64, f64, f64) {
    let type_flag = match kind {
        "Lightning" => "LightningLuckHits",
        "Chaos" => "ChaosLuckyHits",
        "Fire" => "FireLuckyHits",
        "Cold" => "ColdLuckyHits",
        _ => "",
    };
    let ele_lucky = is_elemental_kind(kind) && db.flag(&["ElementalLuckHits"], cfg);
    let mut chance = if db.flag(&["LuckyHits"], cfg)
        || (!is_crit && kind == "Lightning" && db.flag(&["LightningNoCritLucky"], cfg))
        || (is_crit && db.flag(&["CritLucky"], cfg))
        || (!type_flag.is_empty() && db.flag(&[type_flag], cfg))
        || ele_lucky
    {
        1.0
    } else {
        db.sum(ModType::Base, &["LuckyHitsChance"], cfg).min(100.0) / 100.0
    };
    if db.flag(&["UnluckyHits"], cfg) {
        chance -= 1.0;
    }
    let (mut rolls, mut luck_rolls) = (chance, 1.0);
    if db.flag(&["ExtremeLuck"], cfg) {
        rolls *= 2.0;
        luck_rolls = 2.0;
    }
    if db.flag(&["Unexciting"], cfg) {
        rolls = 0.0;
        luck_rolls = 0.0;
    }
    (chance, rolls, luck_rolls + 2.0)
}

fn is_elemental_kind(kind: &str) -> bool {
    matches!(kind, "Fire" | "Cold" | "Lightning")
}

/// Sets the average of one type of damage after mitigation. For a hit that is not critical, it
/// sets the range and the factor of the mitigation too.
fn record_type(
    out: &mut Poe1CalcOutput,
    (kind, is_crit): (&str, bool),
    (min, max): (f64, f64),
    (average, unmitigated): (f64, Option<f64>),
) {
    if is_crit {
        out.set(&format!("{kind}CritAverage"), average);
        return;
    }
    out.set(&format!("{kind}HitAverage"), average);
    out.set(&format!("{kind}Min"), min);
    out.set(&format!("{kind}Max"), max);
    if let Some(unmitigated) = unmitigated.filter(|value| *value != 0.0) {
        out.set(&format!("{kind}EffMult"), average / unmitigated);
    }
}

fn eval_hit_pass(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    base_calc: &DamageCalc<'_>,
    crit_mult: Option<f64>,
    hit_scale: f64,
    out: &mut Poe1CalcOutput,
) -> (f64, f64, f64, f64) {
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
    let mut total = 0.0;
    let mut phys_raw = 0.0;
    let mut total_min = 0.0;
    let mut total_max = 0.0;
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let blocked = !can_hit
            || base_calc
                .db
                .flag(&[&format!("DealNo{kind}"), "DealNoDamage"], &pass_cfg);
        let (average, raw_avg, min, max, rolls) = if blocked {
            (0.0, 0.0, 0.0, 0.0, 0.0)
        } else {
            type_average(&calc, env, index, crit_mult, hit_scale)
        };
        if !skill.is_attack() && !blocked {
            out.set("allMult", base_calc.table.kept[index] * hit_scale);
            out.set("DamageRolls", rolls);
            if crit_mult.is_some() {
                out.set("CritDamageRolls", rolls);
            }
        }
        let range = (min, max);
        let effective = env.mode.effective().then_some(raw_avg);
        record_type(
            out,
            (kind, crit_mult.is_some()),
            range,
            (average, effective),
        );
        if *kind == "Physical" {
            phys_raw = raw_avg;
        }
        total += average;
        total_min += min;
        total_max += max;
    }
    (total, phys_raw, total_min, total_max)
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
        if !skill.is_attack() {
            out.set("TotalMin", 0.0);
            out.set("TotalMax", 0.0);
        }
        return 0.0;
    }
    let table = ConversionTable::build(db, cfg);
    let mut base = [(0.0, 0.0); 5];
    for (index, slot) in base.iter_mut().enumerate() {
        *slot = base_range(env, skill, db, cfg, index);
    }
    let hit_scale = double_triple_mult(env, db, cfg, crit, out)
        * RuthlessBlows::new(env, db, cfg).hit_effect()
        * super::timing::warcry::hit_multiplier(db, out);
    let base_calc = DamageCalc {
        db,
        cfg,
        table: &table,
        base,
    };
    let (crit_total, phys_raw_crit, _, _) =
        eval_hit_pass(env, skill, &base_calc, Some(crit_mult), hit_scale, out);
    let (hit_total, phys_raw_hit, hit_min, hit_max) =
        eval_hit_pass(env, skill, &base_calc, None, hit_scale, out);
    out.set("TotalMin", hit_min);
    out.set("TotalMax", hit_max);
    let chance = crit / 100.0;
    out.set(
        "impaleStoredHitAvg",
        phys_raw_crit * chance + phys_raw_hit * (1.0 - chance),
    );
    hit_total * (1.0 - chance) + crit_total * chance
}
