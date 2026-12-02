//! Evasion, damage reduction, maximum hit, and effective hit pool (`CalcDefence.lua`).

mod pools;

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;

use super::output::CalcOutput;
use super::setup::Env;
use pools::{effective_pool, max_hit_for_type, number_of_hits_to_die, pools_info};

/// Default enemy damage of the config placeholders when `monsterDamageTable` is absent.
const FALLBACK_ENEMY_DAMAGE: f64 = 965.0;
/// Default enemy chaos damage: 40% of the fallback main damage.
const FALLBACK_CHAOS_DAMAGE: f64 = 386.0;
/// Default enemy critical hit chance in percent.
const ENEMY_CRIT_CHANCE: f64 = 5.0;
/// Default enemy critical damage bonus in percent.
const ENEMY_CRIT_DAMAGE: f64 = 30.0;
/// Armour ratio of the armour formula (`data.misc.ArmourRatio`).
pub(super) const ARMOUR_RATIO: f64 = 10.0;
/// Number of incoming hit damage types in `[Physical, Lightning, Cold, Fire, Chaos]`.
pub(super) const TYPE_COUNT: usize = 5;

pub(super) const TYPE_NAMES: [&str; TYPE_COUNT] =
    ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

fn is_ele(index: usize) -> bool {
    (1..=3).contains(&index)
}

pub(super) fn cfg() -> EvalConfig {
    EvalConfig::default()
}

fn modifier(env: &Env, names: &[&str]) -> f64 {
    (1.0 + env.db.sum(ModType::Inc, names, &cfg()) / 100.0) * env.db.more(names, &cfg())
}

pub(super) fn number(out: &CalcOutput, name: &str) -> f64 {
    out.number(name).unwrap_or(0.0)
}

fn monster_hit_chance(evasion: f64, accuracy: f64) -> f64 {
    if accuracy < 0.0 {
        return 5.0;
    }
    let denom = evasion + 4.0 * accuracy;
    if denom <= 0.0 {
        return 100.0;
    }
    ((1.0 - 0.95 * evasion / denom) * 100.0)
        .round()
        .clamp(5.0, 100.0)
}

fn armour_reduction(armour: f64, raw: f64) -> f64 {
    if armour <= 0.0 || raw <= 0.0 {
        return 0.0;
    }
    (armour / (armour + raw * ARMOUR_RATIO) * 100.0).round()
}

fn apply_unlucky_worst_of(mut chance: f64, worst_of: f64) -> f64 {
    if worst_of > 1.0 {
        chance = chance / 100.0 * chance;
        if (worst_of - 4.0).abs() < f64::EPSILON {
            chance = chance / 100.0 * chance;
        }
    }
    chance
}

fn evasion(env: &Env, accuracy: f64, max_evade: f64, out: &mut CalcOutput) -> (f64, f64) {
    let c = cfg();
    let flat = env.db.sum(ModType::Base, &["EvadeChance"], &c);
    let max = env.db.max_val(&["EvadeChanceMax"], &c).unwrap_or(max_evade);
    let base = number(out, "Evasion");
    let chance = |evasion: f64, extra: &[&str]| {
        let mut names = vec!["EvadeChance"];
        names.extend_from_slice(extra);
        ((100.0 - (monster_hit_chance(evasion, accuracy) - flat)) * modifier(env, &names))
            .clamp(0.0, max)
    };
    let scaled = |name: &str| (base * modifier(env, &[name])).round();
    let melee = chance(scaled("MeleeEvasion"), &["MeleeEvadeChance"]);
    let projectile = chance(scaled("ProjectileEvasion"), &["ProjectileEvadeChance"]);
    let spell = chance(scaled("SpellEvasion"), &["SpellEvadeChance"]);
    let spell_projectile = chance(
        scaled("SpellProjectileEvasion"),
        &["ProjectileEvadeChance", "SpellProjectileEvadeChance"],
    );
    let avg = (melee + projectile + spell + spell_projectile) / 4.0;
    let worst_of = env.config.number("EHPUnluckyWorstOf").unwrap_or(1.0);
    let configured_base = match env.config.text("enemyDamageType").unwrap_or("Average") {
        "Melee" => melee,
        "Projectile" => projectile,
        "Spell" => spell,
        "SpellProjectile" => spell_projectile,
        "Untyped" => 0.0,
        _ => avg,
    };
    let configured_evade = apply_unlucky_worst_of(configured_base, worst_of);
    let configured_not_hit = apply_unlucky_worst_of(configured_base, worst_of);
    for (name, value) in [
        ("MeleeEvadeChance", melee),
        ("ProjectileEvadeChance", projectile),
        ("SpellEvadeChance", spell),
        ("SpellProjectileEvadeChance", spell_projectile),
        ("EvadeChance", melee),
        ("AverageEvadeChance", avg),
        ("AverageNotHitChance", avg),
        ("ConfiguredNotHitChance", configured_not_hit),
    ] {
        out.set(name, value);
    }
    (configured_evade, configured_not_hit)
}

fn enemy_crit(env: &Env, configured_evade: f64, out: &mut CalcOutput) -> f64 {
    let c = cfg();
    let crit_extra_red = env
        .db
        .sum(ModType::Base, &["ReduceCritExtraDamage"], &c)
        .min(100.0);
    out.set("CritExtraDamageReduction", crit_extra_red);

    let mut crit_chance = if env.enemy_db.flag(&["NeverCrit"], &c) {
        0.0
    } else if env.enemy_db.flag(&["AlwaysCrit"], &c) {
        100.0
    } else {
        let base = match env.db.override_val(&["enemyCritChance"], &c) {
            Some(ModValue::Number(n)) => n,
            _ => env
                .config
                .number("enemyCritChance")
                .unwrap_or(ENEMY_CRIT_CHANCE),
        };
        let inc = 1.0
            + env.db.sum(ModType::Inc, &["EnemyCritChance"], &c) / 100.0
            + env.enemy_db.sum(ModType::Inc, &["CritChance"], &c) / 100.0;
        (base * inc * (1.0 - configured_evade / 100.0)).clamp(0.0, 100.0)
    };
    if env.db.flag(&["EnemyUnluckyCrit"], &c) {
        crit_chance = crit_chance / 100.0 * crit_chance;
    }

    let hit_cfg = EvalConfig {
        flags: ModFlags::HIT,
        ..EvalConfig::default()
    };
    let crit_dmg_base = env
        .config
        .number("enemyCritDamage")
        .unwrap_or(ENEMY_CRIT_DAMAGE)
        + env.enemy_db.sum(ModType::Base, &["CritMultiplier"], &c);
    let crit_dmg_inc = 1.0
        + env
            .enemy_db
            .sum(ModType::Inc, &["CritMultiplier"], &hit_cfg)
            / 100.0;
    let enemy_crit_damage = (crit_dmg_base * crit_dmg_inc).max(0.0);
    let crit_effect =
        1.0 + crit_chance / 100.0 * (enemy_crit_damage / 100.0) * (1.0 - crit_extra_red / 100.0);
    out.set("EnemyCritChance", crit_chance);
    out.set("EnemyCritEffect", crit_effect);
    crit_effect
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Mitigation {
    pub applied_armour: f64,
    pub flat_reduction: f64,
    pub resist_mult: f64,
    pub taken: f64,
    pub max_reduction: f64,
    pub total_dr: f64,
    pub overwhelm: f64,
}

impl Mitigation {
    pub(super) fn base_mult(self) -> f64 {
        self.resist_mult * (1.0 - self.total_dr / 100.0) * self.taken
    }

    pub(super) fn mult_for_raw(self, raw_damage: f64) -> f64 {
        let total_reduct = (armour_reduction(self.applied_armour, raw_damage)
            + self.flat_reduction)
            .min(self.max_reduction);
        let dr = (total_reduct - self.overwhelm).clamp(0.0, self.max_reduction);
        self.resist_mult * (1.0 - dr / 100.0) * self.taken
    }
}

fn enemy_damages(env: &Env, constants: &GameConstantsBundle) -> ([f64; TYPE_COUNT], f64) {
    let boss = env.config.text("enemyIsBoss").unwrap_or("Pinnacle");
    let dps_mult = match boss {
        "None" => env.misc("normalEnemyDPSMult", 0.227_272_727_272_727_27),
        "Boss" => env.misc("stdBossDPSMult", 0.909_090_909_090_909_1),
        "Uber" => env.misc("uberBossDPSMult", 2.352_941_176_470_588_3),
        _ => env.misc("pinnacleBossDPSMult", 1.818_181_818_181_818_1),
    };
    let chaos_div = if boss == "Uber" { 4.0 } else { 2.5 };
    let (default_ele, default_chaos) = constants
        .monster_stat_at_level("monsterDamageTable", env.enemy_level)
        .map_or((FALLBACK_ENEMY_DAMAGE, FALLBACK_CHAOS_DAMAGE), |base| {
            let ele = (base * 1.5 * dps_mult).round();
            (ele, (ele / chaos_div).round())
        });
    let mut damages = [0.0; TYPE_COUNT];
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let fallback = if idx == 4 { default_chaos } else { default_ele };
        damages[idx] = env
            .config
            .number(&format!("enemy{name}Damage"))
            .unwrap_or(fallback)
            .max(0.0);
    }
    let default_pen = match boss {
        "Pinnacle" => env.misc("pinnacleBossPen", 3.0),
        "Uber" => env.misc("uberBossPen", 8.0),
        _ => 0.0,
    };
    (damages, default_pen)
}

fn taken_as_matrix(env: &Env) -> [[f64; TYPE_COUNT]; TYPE_COUNT] {
    let c = cfg();
    let mut matrix = [[0.0; TYPE_COUNT]; TYPE_COUNT];
    for (src, s_name) in TYPE_NAMES.iter().enumerate() {
        let mut total = 0.0;
        for (dst, d_name) in TYPE_NAMES.iter().enumerate() {
            if src == dst {
                continue;
            }
            let val = env.db.sum(
                ModType::Base,
                &[
                    &format!("{s_name}DamageTakenAs{d_name}"),
                    &format!("{s_name}DamageFromHitsTakenAs{d_name}"),
                ],
                &c,
            );
            let share = val.max(0.0);
            matrix[src][dst] = share;
            total += share;
        }
        if total > 100.0 {
            let scale = 100.0 / total;
            for cell in &mut matrix[src] {
                *cell *= scale;
            }
            total = 100.0;
        }
        for cell in &mut matrix[src] {
            *cell /= 100.0;
        }
        matrix[src][src] = 1.0 - total / 100.0;
    }
    matrix
}

fn applied_armour_for(env: &Env, out: &CalcOutput, index: usize) -> f64 {
    let c = cfg();
    let name = TYPE_NAMES[index];
    if env
        .db
        .flag(&[&format!("ArmourDoesNotApplyTo{name}DamageTaken")], &c)
    {
        return 0.0;
    }
    let mut pct = env.db.sum(
        ModType::Base,
        &[&format!("ArmourAppliesTo{name}DamageTaken")],
        &c,
    );
    if is_ele(index)
        && !env
            .db
            .flag(&["ArmourDoesNotApplyToElementalDamageTaken"], &c)
    {
        pct += env
            .db
            .sum(ModType::Base, &["ArmourAppliesToElementalDamageTaken"], &c);
    }
    if index == 0 {
        pct += 100.0;
    }
    number(out, "Armour") * pct.max(0.0) / 100.0
}

fn resist_and_taken_mult(
    env: &Env,
    out: &CalcOutput,
    index: usize,
    default_pen: f64,
) -> (f64, f64) {
    let c = cfg();
    let name = TYPE_NAMES[index];
    let elemental = is_ele(index);
    let resist = if env.db.flag(&[&format!("SelfIgnore{name}Resistance")], &c) {
        0.0
    } else {
        number(out, &format!("{name}Resist"))
    };
    let pen = if elemental
        && !env
            .db
            .flag(&[&format!("EnemyCannotPen{name}Resistance")], &c)
    {
        env.config
            .number(&format!("enemy{name}Pen"))
            .unwrap_or(default_pen)
    } else {
        0.0
    };
    let resist_mult = 1.0
        - if resist > 0.0 {
            (resist - pen).max(0.0)
        } else {
            resist
        } / 100.0;
    let mut names = vec![
        "DamageTaken".to_owned(),
        format!("{name}DamageTaken"),
        "DamageTakenWhenHit".to_owned(),
        format!("{name}DamageTakenWhenHit"),
    ];
    if elemental {
        names.push("ElementalDamageTaken".to_owned());
        names.push("ElementalDamageTakenWhenHit".to_owned());
    }
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    (resist_mult, modifier(env, &name_refs).max(0.0))
}

fn mitigation_of(
    env: &Env,
    out: &CalcOutput,
    index: usize,
    incoming: f64,
    default_pen: f64,
    overwhelm: f64,
) -> Mitigation {
    let c = cfg();
    let name = TYPE_NAMES[index];
    let applied_armour = applied_armour_for(env, out, index);
    let cap = env.misc("DamageReductionCap", 90.0);
    let global_max = env.db.max_val(&["DamageReductionMax"], &c).unwrap_or(cap);
    let max_reduction = env
        .db
        .max_val(&[&format!("{name}DamageReductionMax")], &c)
        .unwrap_or(cap)
        .min(global_max)
        .clamp(0.0, 90.0);
    let mut flat_names = vec![format!("{name}DamageReduction")];
    if is_ele(index) {
        flat_names.push("ElementalDamageReduction".to_owned());
    }
    let flat_refs: Vec<&str> = flat_names.iter().map(String::as_str).collect();
    let ignore_dr = env
        .db
        .flag(&[&format!("SelfIgnoreBase{name}DamageReduction")], &c);
    let flat_reduction = if ignore_dr {
        0.0
    } else {
        env.db
            .sum(ModType::Base, &flat_refs, &c)
            .clamp(0.0, max_reduction)
    };
    let ovw = if index == 0 { overwhelm } else { 0.0 };
    let armour_dr = armour_reduction(applied_armour, incoming).min(max_reduction);
    let total_dr = if ignore_dr {
        0.0
    } else {
        ((armour_dr + flat_reduction).min(max_reduction) - ovw).clamp(0.0, max_reduction)
    };
    let (resist_mult, taken) = resist_and_taken_mult(env, out, index, default_pen);
    Mitigation {
        applied_armour,
        flat_reduction,
        resist_mult,
        taken,
        max_reduction,
        total_dr,
        overwhelm: ovw,
    }
}

fn enemy_damage_mult(env: &Env, idx: usize) -> f64 {
    let c = cfg();
    let name = TYPE_NAMES[idx];
    let mut names = vec!["Damage".to_owned(), format!("{name}Damage")];
    if is_ele(idx) {
        names.push("ElementalDamage".to_owned());
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    ((1.0 + env.enemy_db.sum(ModType::Inc, &refs, &c) / 100.0) * env.enemy_db.more(&refs, &c))
        .max(0.0)
}

/// Sets damage reduction, maximum hit, and effective hit pool.
pub(super) fn calculate(env: &Env, constants: &GameConstantsBundle, out: &mut CalcOutput) {
    let c = cfg();
    let table_acc = constants
        .monster_stat_at_level("monsterAccuracyTable", env.enemy_level)
        .unwrap_or(0.0)
        .round();
    let enemy_acc = {
        let v = env.enemy_db.combine(&["Accuracy"], &c);
        if v > 0.0 { v } else { table_acc }
    };
    let max_evade = constants
        .game_constants
        .get("DefaultMaxEvadeChancePercent")
        .copied()
        .unwrap_or(95.0);
    let (configured_evade, configured_not_hit) = evasion(env, enemy_acc, max_evade, out);
    let crit_effect = enemy_crit(env, configured_evade, out);

    let (damages, default_pen) = enemy_damages(env, constants);
    let enemy_dmg_mult: [f64; TYPE_COUNT] = std::array::from_fn(|idx| enemy_damage_mult(env, idx));
    let overwhelm = env.config.number("enemyPhysicalOverwhelm").unwrap_or(0.0);
    let matrix = taken_as_matrix(env);
    let mut converted = [0.0; TYPE_COUNT];
    for src in 0..TYPE_COUNT {
        let inc = damages[src] * enemy_dmg_mult[src] * crit_effect;
        for dst in 0..TYPE_COUNT {
            converted[dst] += inc * matrix[src][dst];
        }
    }
    let mut mits = [Mitigation {
        applied_armour: 0.0,
        flat_reduction: 0.0,
        resist_mult: 1.0,
        taken: 1.0,
        max_reduction: 90.0,
        total_dr: 0.0,
        overwhelm: 0.0,
    }; TYPE_COUNT];
    let mut taken_dmg = [0.0; TYPE_COUNT];
    for dst in 0..TYPE_COUNT {
        let m = mitigation_of(env, out, dst, converted[dst], default_pen, overwhelm);
        out.set(&format!("{}DamageReduction", TYPE_NAMES[dst]), m.total_dr);
        taken_dmg[dst] = converted[dst] * m.base_mult();
        mits[dst] = m;
    }

    let pools = pools_info(env, out);
    for src in 0..TYPE_COUNT {
        let name = TYPE_NAMES[src];
        out.set(
            &format!("{name}TotalHitPool"),
            effective_pool(env, pools, src),
        );
        if let Some(mh) =
            max_hit_for_type(env, pools, &mits, &matrix[src], src, enemy_dmg_mult[src])
        {
            out.set(&format!("{name}MaximumHitTaken"), mh);
        }
    }

    let total_damage: f64 = damages.iter().sum();
    let dmg_hits = number_of_hits_to_die(env, pools, &taken_dmg);
    if dmg_hits.is_finite() {
        out.set("NumberOfDamagingHits", dmg_hits);
    }
    let worst_of = env.config.number("EHPUnluckyWorstOf").unwrap_or(1.0);
    let avg_block =
        apply_unlucky_worst_of(number(out, "EffectiveAverageBlockChance"), worst_of) / 100.0;
    let block_effect =
        ((100.0 - env.db.sum(ModType::Base, &["BlockEffect"], &c)) / 100.0).clamp(0.0, 1.0);
    let avg_block_fail = 1.0 - avg_block * block_effect;
    let mitigated_taken = taken_dmg.map(|d| d * avg_block_fail);
    let mitigated_hits = number_of_hits_to_die(env, pools, &mitigated_taken);
    if mitigated_hits.is_finite() && configured_not_hit < 100.0 {
        let total_hits = mitigated_hits / (1.0 - configured_not_hit / 100.0);
        let ehp = total_hits * total_damage;
        out.set("NumberOfMitigatedDamagingHits", mitigated_hits);
        if total_hits.is_finite() && ehp.is_finite() {
            out.set("TotalNumberOfHits", total_hits);
            out.set("TotalEHP", ehp);
        }
    }
}
