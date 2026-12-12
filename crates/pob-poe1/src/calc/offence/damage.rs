//! Hit damage of the main skill (`calcDamage` and the hit loop of `CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore, ModType};

use super::conversion::{ConversionTable, apply_damage_conversions};
use super::crit::{self, Crit};
use super::hit::ruthless::RuthlessBlows;
use super::mitigation;
use super::skill::MainSkill;
use super::skill_misc;
use crate::calc::breakdown::calcs::offence::damage::{
    self as breakdown, BaseDamage, HitScale, Totals,
};
use pob_core::breakdown::lua_format::{d, f, ne};

use crate::calc::{
    modlib::{modifier, skill_data_num},
    output::Poe1CalcOutput,
    setup::Env,
    weapon::DAMAGE_TYPES,
};

use super::hit::damage_calc::damage_rolls;
pub(super) use super::hit::damage_calc::{DamageCalc, TYPE_FLAGS};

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
    base_damage(env, skill, db, cfg, index).total()
}

/// Parts of the base damage of one type.
pub(super) fn base_damage(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    index: usize,
) -> BaseDamage {
    let kind = DAMAGE_TYPES[index];
    let source = source_range(skill, db, cfg, index);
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
        own + from_enemy
    };
    BaseDamage {
        source,
        from_weapon: skill.is_attack(),
        multiplier,
        added: (added("Min"), added("Max")),
        effectiveness,
        added_mult,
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

/// The breakdown of the hit damage of one type, while it is calculated.
struct TypeTrace<'t> {
    scale: &'t HitScale,
    lines: Vec<String>,
    rows: Vec<Vec<String>>,
    eff_mult: Option<Vec<String>>,
}

/// Average, unmitigated average, minimum, and maximum of one type, and its `DamageRolls`.
type TypeHit = (f64, f64, f64, f64, f64);

fn type_average(
    calc: &DamageCalc<'_>,
    env: &Env<'_>,
    index: usize,
    (crit_mult, hit_scale): (Option<f64>, f64),
    mut trace: Option<&mut TypeTrace<'_>>,
) -> TypeHit {
    let kind = DAMAGE_TYPES[index];
    let rows = trace.as_deref_mut().map(|trace| &mut trace.rows);
    let (min, max) = calc.traced(index, 0, None, rows);
    let kept = calc.table.kept[index];
    if let Some(trace) = trace.as_deref_mut() {
        breakdown::hit_lines(&mut trace.lines, (min, max), kept, trace.scale);
    }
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
        if let Some(trace) = trace {
            trace.lines.push("= 0 to 0".to_owned());
        }
        return (0.0, 0.0, 0.0, 0.0, rolls);
    }
    let mit = match trace.as_deref_mut() {
        Some(trace) if env.mode.effective() => {
            let res = mitigation::hit_resistance(env, calc.db, calc.cfg, kind, raw_avg);
            let shown = ne(res.mult, 1.0) || res.source.as_deref() != Some(kind);
            if shown || res.invert_chance > 0.0 {
                trace
                    .lines
                    .push(format!("x {} ^8(effective DPS modifier)", f(res.mult, 3)));
                trace.eff_mult = Some(breakdown::eff_mult(kind, &res));
            }
            res.mult
        }
        _ if env.mode.effective() => mitigation::multiplier(env, calc.db, calc.cfg, kind, raw_avg),
        _ => 1.0,
    };
    if let Some(trace) = trace {
        trace
            .lines
            .push(format!("= {} to {}", d(raw_min * mit), d(raw_max * mit)));
    }
    (raw_avg * mit, raw_avg, raw_min * mit, raw_max * mit, rolls)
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

/// Writes `breakdown[damageType]` and its effective DPS modifier. Without a trace, the skill cannot
/// deal the type.
fn record_trace(
    out: &mut Poe1CalcOutput,
    kind: &str,
    trace: Option<TypeTrace<'_>>,
    skill: (&dyn ModStore, &EvalConfig),
) {
    let Some(b) = out.breakdown() else {
        return;
    };
    let Some(trace) = trace else {
        breakdown::cannot_deal(b, kind, skill);
        return;
    };
    breakdown::set_type(b, kind, trace.lines, trace.rows);
    if let Some(lines) = trace.eff_mult {
        b.set(format!("{kind}EffMult"), lines);
    }
}

/// Sets `allMult` and the rolls of a type of the hit of a skill that is not an attack.
fn record_rolls(out: &mut Poe1CalcOutput, all_mult: f64, rolls: f64, crit_mult: Option<f64>) {
    out.set("allMult", all_mult);
    out.set("DamageRolls", rolls);
    if crit_mult.is_some() {
        out.set("CritDamageRolls", rolls);
    }
}

/// The base damage lines of each type and the hit multipliers, for the breakdowns of a pass.
struct PassTrace<'t> {
    base_lines: [Vec<String>; 5],
    scale: &'t HitScale,
}

/// Totals of one pass, and the unmitigated average physical damage.
fn eval_hit_pass(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    base_calc: &DamageCalc<'_>,
    (crit_mult, hit_scale): (Option<f64>, f64),
    out: &mut Poe1CalcOutput,
    pass_trace: Option<&PassTrace<'_>>,
) -> (Totals, f64) {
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
    let mut totals = Totals::default();
    let mut phys_raw = 0.0;
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let blocked = !can_hit
            || base_calc
                .db
                .flag(&[&format!("DealNo{kind}"), "DealNoDamage"], &pass_cfg);
        let mut trace = pass_trace.map(|pass| TypeTrace {
            scale: pass.scale,
            lines: pass.base_lines[index].clone(),
            rows: Vec::new(),
            eff_mult: None,
        });
        let (average, raw_avg, min, max, rolls) = if blocked {
            (0.0, 0.0, 0.0, 0.0, 0.0)
        } else {
            type_average(&calc, env, index, (crit_mult, hit_scale), trace.as_mut())
        };
        if let Some(trace) = trace {
            let skill = (base_calc.db, base_calc.cfg);
            record_trace(out, kind, (!blocked).then_some(trace), skill);
        }
        if !blocked {
            totals.rolls = rolls;
            if !skill.is_attack() {
                record_rolls(
                    out,
                    base_calc.table.kept[index] * hit_scale,
                    rolls,
                    crit_mult,
                );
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
        totals.average += average;
        totals.min += min;
        totals.max += max;
    }
    (totals, phys_raw)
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
            if let Some(b) = out.breakdown() {
                breakdown::cannot_deal(b, kind, (db, cfg));
            }
        }
        out.set("impaleStoredHitAvg", 0.0);
        if !skill.is_attack() {
            out.set("TotalMin", 0.0);
            out.set("TotalMax", 0.0);
        }
        // Upstream also shows the average hit of a skill without hits (`CalcOffence.lua:3852`).
        if out.breakdowns.is_some() {
            let none = Totals::default();
            let crit_lucky = db.flag(&["CritLucky"], cfg);
            average_breakdowns(out, (&none, &none), (crit, crit_mult, crit_lucky), 0.0);
        }
        return 0.0;
    }
    let table = ConversionTable::build(db, cfg);
    let parts: [BaseDamage; 5] =
        std::array::from_fn(|index| base_damage(env, skill, db, cfg, index));
    let base = parts.map(|part| part.total());
    let (double, triple) = double_triple(env, db, cfg, crit, out);
    let ruthless = RuthlessBlows::new(env, db, cfg).hit_effect();
    let (warcry, fist_of_war, max_hit) = super::timing::warcry::hit_effects(db, out);
    let hit_scale =
        (1.0 + double / 100.0 + 2.0 * triple / 100.0) * ruthless * (warcry * fist_of_war);
    let scale = HitScale {
        double,
        triple,
        ruthless,
        fist_of_war,
        warcry: (warcry, max_hit),
    };
    let pass_trace = out.breakdowns.is_some().then(|| PassTrace {
        base_lines: parts.map(|part| breakdown::base_lines(&part)),
        scale: &scale,
    });
    let base_calc = DamageCalc {
        db,
        cfg,
        table: &table,
        base,
    };
    let crit_pass = (Some(crit_mult), hit_scale);
    let (crit_totals, phys_raw_crit) = eval_hit_pass(env, skill, &base_calc, crit_pass, out, None);
    let hit_pass = (None, hit_scale);
    let (hit_totals, phys_raw_hit) =
        eval_hit_pass(env, skill, &base_calc, hit_pass, out, pass_trace.as_ref());
    out.set("TotalMin", hit_totals.min);
    out.set("TotalMax", hit_totals.max);
    let chance = crit / 100.0;
    out.set(
        "impaleStoredHitAvg",
        phys_raw_crit * chance + phys_raw_hit * (1.0 - chance),
    );
    let average = hit_totals.average * (1.0 - chance) + crit_totals.average * chance;
    if out.breakdowns.is_some() {
        let crit_lucky = db.flag(&["CritLucky"], cfg);
        let totals = (&hit_totals, &crit_totals);
        average_breakdowns(out, totals, (crit, crit_mult, crit_lucky), average);
    }
    average
}

/// The portion of each type of the total damage, and `breakdown.AverageHit`.
fn average_breakdowns(
    out: &mut Poe1CalcOutput,
    (hit, crit): (&Totals, &Totals),
    (crit_chance, crit_mult, crit_lucky): (f64, f64, bool),
    average: f64,
) {
    let averages = DAMAGE_TYPES.map(|kind| out.stat(&format!("{kind}HitAverage")));
    let Some(b) = out.breakdown() else {
        return;
    };
    for (kind, own) in DAMAGE_TYPES.into_iter().zip(averages) {
        if own > 0.0 {
            breakdown::portion(b, kind, own / hit.average * 100.0);
        }
    }
    let chance = crit_chance / 100.0;
    if ne(1.0 - chance + chance * crit_mult, 1.0) {
        breakdown::average_hit(b, (hit, crit), (crit_chance, crit_lucky), average);
    }
}
