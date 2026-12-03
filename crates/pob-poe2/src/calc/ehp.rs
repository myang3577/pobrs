//! Evasion, damage reduction, maximum hit, and effective hit pool (`CalcDefence.lua`).
//!
//! The enemy hit is the default hit of the config placeholders. Damage conversion of incoming
//! hits, ward, and life recovery pools are not modelled.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

use super::output::CalcOutput;
use super::setup::Env;

/// Highest enemy level (`data.misc.MaxEnemyLevel`).
const MAX_ENEMY_LEVEL: u32 = 85;
/// Enemy level of the config placeholders when the build sets none.
const DEFAULT_ENEMY_LEVEL: u32 = 82;
/// Default enemy damage of the config placeholders for the four main damage types.
const ENEMY_DAMAGE: f64 = 965.0;
/// Default enemy chaos damage: 40% of the main damage.
const ENEMY_CHAOS_DAMAGE: f64 = 386.0;
/// Default enemy critical hit chance in percent.
const ENEMY_CRIT_CHANCE: f64 = 5.0;
/// Default enemy critical damage bonus in percent.
const ENEMY_CRIT_DAMAGE: f64 = 30.0;
/// Default enemy penetration of elemental resistances.
const ENEMY_PENETRATION: f64 = 3.0;
/// Armour ratio of the armour formula (`data.misc.ArmourRatio`).
const ARMOUR_RATIO: f64 = 10.0;

/// A damage type of an incoming hit.
struct Kind {
    name: &'static str,
    elemental: bool,
    damage: f64,
}

const KINDS: [Kind; 5] = [
    Kind {
        name: "Physical",
        elemental: false,
        damage: ENEMY_DAMAGE,
    },
    Kind {
        name: "Lightning",
        elemental: true,
        damage: ENEMY_DAMAGE,
    },
    Kind {
        name: "Cold",
        elemental: true,
        damage: ENEMY_DAMAGE,
    },
    Kind {
        name: "Fire",
        elemental: true,
        damage: ENEMY_DAMAGE,
    },
    Kind {
        name: "Chaos",
        elemental: false,
        damage: ENEMY_CHAOS_DAMAGE,
    },
];

fn cfg() -> EvalConfig {
    EvalConfig::default()
}

/// `(1 + inc / 100) * more` for the named stats (`calcLib.mod`).
fn modifier(env: &Env, names: &[&str]) -> f64 {
    (1.0 + env.db.sum(ModType::Inc, names, &cfg()) / 100.0) * env.db.more(names, &cfg())
}

fn number(out: &CalcOutput, name: &str) -> f64 {
    out.number(name).unwrap_or(0.0)
}

/// Chance of a monster to hit (`calcs.monsterHitChance`).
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

/// Armour damage reduction in percent (`calcs.armourReduction`).
fn armour_reduction(armour: f64, raw: f64) -> f64 {
    if armour <= 0.0 || raw <= 0.0 {
        return 0.0;
    }
    (armour / (armour + raw * ARMOUR_RATIO) * 100.0).round()
}

/// Sets the evade chances and returns the average of them.
fn evasion(env: &Env, accuracy: f64, max_evade: f64, out: &mut CalcOutput) -> f64 {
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
    for (name, value) in [
        ("MeleeEvadeChance", melee),
        ("ProjectileEvadeChance", projectile),
        ("SpellEvadeChance", spell),
        ("SpellProjectileEvadeChance", spell_projectile),
        ("EvadeChance", melee),
    ] {
        out.set(name, value);
    }
    (melee + projectile + spell + spell_projectile) / 4.0
}

/// Damage taken of one type before pools: `(taken damage, taken multiplier, reduction)`.
struct Hit {
    /// Incoming damage of the type, with the enemy critical effect.
    damage: f64,
    /// Armour that applies to the type, with its own and flat reduction in percent.
    applied_armour: f64,
    flat_reduction: f64,
    /// Resistance multiplier, and the damage taken multiplier.
    resist: f64,
    taken: f64,
    max_reduction: f64,
    reduction: f64,
}

/// Builds the hit of one damage type and sets its damage reduction.
fn hit_of(env: &Env, kind: &Kind, crit_effect: f64, out: &mut CalcOutput) -> Hit {
    let c = cfg();
    let name = kind.name;
    let apply = |extra: f64| {
        env.db.sum(
            ModType::Base,
            &[&format!("ArmourAppliesTo{name}DamageTaken")],
            &c,
        ) + extra
    };
    let physical_default = if name == "Physical" { 100.0 } else { 0.0 };
    let elemental = if kind.elemental {
        env.db
            .sum(ModType::Base, &["ArmourAppliesToElementalDamageTaken"], &c)
    } else {
        0.0
    };
    let percent = apply(elemental) + physical_default;
    let damage = kind.damage * crit_effect;
    let applied_armour = number(out, "Armour") * percent / 100.0;
    let cap = env.misc("DamageReductionCap", 90.0);
    let global_max = env.db.max_val(&["DamageReductionMax"], &c).unwrap_or(cap);
    let max_reduction = env
        .db
        .max_val(&[&format!("{name}DamageReductionMax")], &c)
        .unwrap_or(cap)
        .min(global_max)
        .clamp(0.0, 90.0);
    let mut flat_names = vec![format!("{name}DamageReduction")];
    if kind.elemental {
        flat_names.push("ElementalDamageReduction".to_owned());
    }
    let flat_refs: Vec<&str> = flat_names.iter().map(String::as_str).collect();
    let flat_reduction = env
        .db
        .sum(ModType::Base, &flat_refs, &c)
        .clamp(0.0, max_reduction);
    let reduction = (armour_reduction(applied_armour, damage).min(max_reduction) + flat_reduction)
        .clamp(0.0, max_reduction);
    let resist = number(out, &format!("{name}Resist"));
    let pen = if kind.elemental {
        ENEMY_PENETRATION
    } else {
        0.0
    };
    let resist_mult = 1.0
        - if resist > 0.0 {
            (resist - pen).max(0.0)
        } else {
            resist
        } / 100.0;
    let mut names = vec!["DamageTaken".to_owned(), format!("{name}DamageTaken")];
    if kind.elemental {
        names.push("ElementalDamageTaken".to_owned());
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    out.set(&format!("{name}DamageReduction"), reduction);
    Hit {
        damage,
        applied_armour,
        flat_reduction,
        resist: resist_mult,
        taken: modifier(env, &names).max(0.0),
        max_reduction,
        reduction,
    }
}

/// Hit pool of a damage type: life with mind over matter, plus energy shield.
fn hit_pool(env: &Env, out: &CalcOutput, name: &str) -> f64 {
    let c = cfg();
    let life = number(out, "Life");
    let mana = number(out, "Mana");
    let shared = env
        .db
        .sum(ModType::Base, &["DamageTakenFromManaBeforeLife"], &c);
    let own = env.db.sum(
        ModType::Base,
        &[&format!("{name}DamageTakenFromManaBeforeLife")],
        &c,
    );
    let mom = (shared + own).clamp(0.0, 100.0) / 100.0;
    let mut pool = life;
    if mom >= 1.0 {
        pool += mana;
    } else if mom > 0.0 {
        let protected = mana * (1.0 - mom) / mom;
        pool = (life - protected).max(0.0) + life.min(protected) / (1.0 - mom);
    }
    let bypass = (env
        .db
        .sum(ModType::Base, &[&format!("{name}EnergyShieldBypass")], &c)
        / 100.0)
        .clamp(0.0, 1.0);
    let chaos_double = if name == "Chaos" && !env.db.flag(&["ChaosNotDoubleESDamage"], &c) {
        2.0
    } else {
        1.0
    };
    let shield = number(out, "EnergyShield");
    if bypass >= 1.0 {
        pool
    } else if bypass > 0.0 {
        let protected = shield / (1.0 - bypass) * bypass / chaos_double;
        (pool - protected).max(0.0) + pool.min(protected) / bypass
    } else {
        pool + shield / chaos_double
    }
}

/// Maximum hit of one type that the pool survives (`maxHitCurType` upstream).
/// Returns `None` when the player takes no damage of this type (infinite max hit).
fn max_hit(hit: &Hit, pool: f64) -> Option<f64> {
    let kept = 1.0 - hit.flat_reduction / 100.0;
    let dr_kept = 1.0 - hit.reduction / 100.0;
    let max_dr_kept = 1.0 - hit.max_reduction / 100.0;
    if hit.taken <= 0.0 || hit.resist <= 0.0 || dr_kept <= 0.0 {
        return None;
    }
    let after_taken = pool / hit.taken / hit.resist;
    if hit.applied_armour <= 0.0 {
        let val = (after_taken / dr_kept).round();
        return val.is_finite().then_some(val);
    }
    let a = ARMOUR_RATIO * kept;
    if a <= 0.0 || max_dr_kept <= 0.0 {
        return None;
    }
    let b = hit.applied_armour * kept - hit.applied_armour - after_taken * ARMOUR_RATIO;
    let c = -after_taken * hit.applied_armour;
    let raw = ((b * b - 4.0 * a * c).max(0.0).sqrt() - b) / (2.0 * a);
    let no_reduction = after_taken;
    let most = no_reduction / max_dr_kept;
    let val = raw.min(most).max(no_reduction).floor();
    val.is_finite().then_some(val)
}

/// Sets damage reduction, maximum hit, and effective hit pool.
pub(super) fn calculate(env: &Env, constants: &GameConstantsBundle, out: &mut CalcOutput) {
    let wanted = env.config.number("enemyLevel");
    let level = (1..=MAX_ENEMY_LEVEL)
        .find(|level| wanted.map_or(*level == DEFAULT_ENEMY_LEVEL, |w| f64::from(*level) >= w))
        .unwrap_or(MAX_ENEMY_LEVEL);
    let accuracy = constants
        .monster_tables
        .get("monsterAccuracyTable")
        .and_then(|table| table.get(usize::try_from(level).ok()?.checked_sub(1)?))
        .copied()
        .unwrap_or(0.0)
        .round();
    let max_evade = constants
        .game_constants
        .get("DefaultMaxEvadeChancePercent")
        .copied()
        .unwrap_or(95.0);
    let average_evade = evasion(env, accuracy, max_evade, out);
    let crit_chance = ENEMY_CRIT_CHANCE * (1.0 - average_evade / 100.0);
    let crit_effect = 1.0 + crit_chance / 100.0 * ENEMY_CRIT_DAMAGE / 100.0;
    out.set("EnemyCritChance", crit_chance);
    out.set("EnemyCritEffect", crit_effect);
    let mut taken_per_hit = 0.0;
    let mut total_damage = 0.0;
    let mut physical_pool = 0.0;
    for kind in &KINDS {
        let hit = hit_of(env, kind, crit_effect, out);
        let pool = hit_pool(env, out, kind.name);
        out.set(&format!("{}TotalHitPool", kind.name), pool);
        if let Some(mh) = max_hit(&hit, pool) {
            out.set(&format!("{}MaximumHitTaken", kind.name), mh);
        }
        taken_per_hit += hit.damage * hit.resist * (1.0 - hit.reduction / 100.0) * hit.taken;
        total_damage += kind.damage;
        if kind.name == "Physical" {
            physical_pool = pool;
        }
    }
    if taken_per_hit > 0.0 {
        let hits = physical_pool / taken_per_hit;
        if hits.is_finite() {
            out.set("TotalNumberOfHits", hits);
            out.set("TotalEHP", hits * total_damage);
        }
    }
}
