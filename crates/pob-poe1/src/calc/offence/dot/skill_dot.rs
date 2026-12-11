//! Damage over time of the skill itself: `TotalDot`, Decay, and ground effects
//! (`CalcOffence.lua`, "Calculate skill DOT components").

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType};

use super::super::{skill::MainSkill, timing};
use super::{DOT_DPS_CAP, dot_effective_mult_with_taken_cfg, dot_multiplier};
use crate::calc::{
    modlib::{modifier, skill_data_flag, skill_data_num},
    output::Poe1CalcOutput,
    setup::Env,
    weapon::{DAMAGE_TYPES, is_elemental},
};

const DECAY_DURATION: f64 = 8.0;

/// Ground effects and Corrupting Blood: the flag of a skill that creates the effect, and the
/// output with the best damage of the effect.
const GROUND_DOTS: [(&str, &str); 3] = [
    ("dotIsBurningGround", "BurningGroundDPS"),
    ("dotIsCausticGround", "CausticGroundDPS"),
    ("dotIsCorruptingBlood", "CorruptingBloodDPS"),
];

/// Damage of the effects of which an enemy only takes the best: burning ground, caustic ground,
/// and Corrupting Blood.
pub(in crate::calc::offence) fn ground_dots(out: &Poe1CalcOutput) -> [f64; 3] {
    GROUND_DOTS.map(|(_, stat)| out.stat(stat))
}

const fn dot_keyword(kind: usize) -> KeywordFlags {
    [
        KeywordFlags::PHYSICAL_DOT,
        KeywordFlags::LIGHTNING_DOT,
        KeywordFlags::COLD_DOT,
        KeywordFlags::FIRE_DOT,
        KeywordFlags::CHAOS_DOT,
    ][kind]
}

fn skill_dot_flags(db: &dyn ModStore, cfg: &EvalConfig) -> ModFlags {
    let mut bits = (cfg.flags | ModFlags::DOT).bits();
    let dot_is = |key: &str| skill_data_flag(db, cfg, key);
    let is_hit = dot_is("dotIsHit");
    for (flag, allowed) in [
        (ModFlags::AREA, dot_is("dotIsArea")),
        (ModFlags::PROJECTILE, dot_is("dotIsProjectile")),
        (ModFlags::SPELL, dot_is("dotIsSpell")),
        (ModFlags::ATTACK, dot_is("dotIsAttack")),
        (ModFlags::HIT, is_hit),
        (ModFlags::MELEE_HIT, is_hit),
    ] {
        if !allowed {
            bits &= !flag.bits();
        }
    }
    ModFlags::from_bits(bits)
}

fn without_hit(keywords: KeywordFlags) -> KeywordFlags {
    KeywordFlags::from_bits(keywords.bits() & !KeywordFlags::HIT.bits())
}

/// Increased and more damage of one type.
fn damage_mods(db: &dyn ModStore, cfg: &EvalConfig, kind: &str, less_inc: f64) -> f64 {
    let kind_name = format!("{kind}Damage");
    let names: &[&str] = if is_elemental(kind) {
        &["Damage", &kind_name, "ElementalDamage"]
    } else {
        &["Damage", &kind_name]
    };
    let inc = db.sum(ModType::Inc, names, cfg) - less_inc;
    let inc = if less_inc == 0.0 { inc } else { inc.max(0.0) };
    (1.0 + inc / 100.0) * db.more(names, cfg)
}

/// Damage over time of each type for one instance. Sets `<Type>Dot` and `<Type>DotEffMult`.
fn dot_instance(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let base_keywords = without_hit(cfg.keyword_flags);
    let mut dot_cfg = cfg.clone();
    dot_cfg.flags = skill_dot_flags(db, cfg);
    let mut taken_cfg = dot_cfg.clone();
    // Spell damage modifiers of the skill do not apply to the damage that the enemy takes.
    taken_cfg.flags = ModFlags::from_bits(taken_cfg.flags.bits() & !ModFlags::SPELL.bits());
    taken_cfg.keyword_flags = base_keywords;
    let is_aura =
        skill.has_type("Aura") && !skill.has_type("RemoteMined") && !skill.has_type("Banner");
    let is_herald_of_ash = db.flag(&["dotIsHeraldOfAsh"], &EvalConfig::default());
    let mut total = 0.0;
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let base = skill_data_num(db, cfg, &format!("{kind}Dot")).unwrap_or(0.0);
        if base <= 0.0 || db.flag(&[&format!("DealNo{kind}"), "DealNoDamage"], cfg) {
            continue;
        }
        dot_cfg.keyword_flags = base_keywords | dot_keyword(index);
        // Increased damage of the hit already applies to the overkill damage of Herald of Ash.
        let hit_inc = if is_herald_of_ash {
            let kind_name = format!("{kind}Damage");
            db.sum(
                ModType::Inc,
                &["Damage", &kind_name, "ElementalDamage"],
                cfg,
            )
        } else {
            0.0
        };
        let multiplier = dot_multiplier(db, &dot_cfg, &format!("{kind}DotMultiplier"), true);
        let aura = if is_aura {
            modifier(db, &dot_cfg, &["AuraEffect"])
        } else {
            1.0
        };
        let effective = dot_effective_mult_with_taken_cfg(env, &dot_cfg, &taken_cfg, kind);
        out.set(&format!("{kind}DotEffMult"), effective);
        let dot = base * damage_mods(db, &dot_cfg, kind, hit_inc) * multiplier * aura * effective;
        out.set(&format!("{kind}Dot"), dot);
        total += dot;
    }
    total.min(DOT_DPS_CAP)
}

/// Uses per second of a skill whose damage over time stacks.
fn stack_rate(skill: &MainSkill<'_>, out: &Poe1CalcOutput) -> f64 {
    let stat = if skill.has_flag("mine") && !skill.has_flag("totem") {
        "MineLayingSpeed"
    } else if skill.has_flag("trap") && !skill.has_flag("totem") {
        "TrapThrowingSpeed"
    } else {
        "Speed"
    };
    out.stat(stat)
}

/// Records that the skill itself created the ground effect.
fn set_ground_source(stat: &str, out: &mut Poe1CalcOutput) {
    match stat {
        "BurningGroundDPS" => out.set_flag("BurningGroundFromIgnite", false),
        "CausticGroundDPS" => out.set_flag("CausticGroundFromPoison", false),
        _ => {}
    }
}

/// Sets `TotalDotInstance`, `TotalDotCalcSection`, `TotalDot`, and the ground effects. Returns
/// `TotalDot`.
pub(in crate::calc::offence) fn calc_skill_dot(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let global = EvalConfig::default();
    calc_decay(env, skill, db, cfg, out);
    calc_dropped_burning_ground(env, db, cfg, out);
    let instance = dot_instance(env, skill, db, cfg, out);
    out.set("TotalDotInstance", instance);
    let ground = GROUND_DOTS
        .iter()
        .find_map(|(flag, stat)| db.flag(&[flag], &global).then_some(*stat));
    let total = if db.flag(&["DotCanStack"], &global) {
        let rate = stack_rate(skill, out) * out.stat("Duration");
        (instance * rate * timing::dps_multiplier(db, cfg)).min(DOT_DPS_CAP)
    } else if let Some(stat) = ground {
        let best = out.stat(stat).max(instance);
        out.set(stat, best);
        set_ground_source(stat, out);
        0.0
    } else {
        let brands = if skill_data_flag(db, cfg, "countsAttachedBrandsInDamage") {
            1.0
        } else {
            out.stats
                .get("AttachedBrandCount")
                .map_or(1.0, |n| n.max(1.0))
        };
        (instance * brands).min(DOT_DPS_CAP)
    };
    out.set("TotalDot", total);
    let shown = if ground.is_some() { instance } else { total };
    out.set("TotalDotCalcSection", shown);
    total
}

/// Burning ground that the player drops while moving.
fn calc_dropped_burning_ground(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let global = EvalConfig::default();
    let base = env.db.sum(ModType::Base, &["DropsBurningGround"], &global);
    if base <= 0.0 || db.flag(&["DealNoFire", "DealNoDamage"], cfg) {
        return;
    }
    let taken_cfg = EvalConfig {
        flags: ModFlags::DOT,
        ..EvalConfig::default()
    };
    let dot_cfg = EvalConfig {
        keyword_flags: KeywordFlags::FIRE_DOT,
        ..taken_cfg.clone()
    };
    let damage = base
        * damage_mods(&env.db, &dot_cfg, "Fire", 0.0)
        * dot_multiplier(&env.db, &dot_cfg, "FireDotMultiplier", false)
        * dot_effective_mult_with_taken_cfg(env, &dot_cfg, &taken_cfg, "Fire");
    if damage > out.stat("BurningGroundDPS") {
        out.set("BurningGroundDPS", damage);
        out.set_flag("BurningGroundFromIgnite", false);
    }
}

/// Decay of the Essence of Delirium (`DecayDPS`).
fn calc_decay(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let Some(base) = skill_data_num(db, cfg, "decay").filter(|_| skill.has_flag("hit")) else {
        return;
    };
    if db.flag(&["DealNoChaos", "DealNoDamage"], cfg) {
        return;
    }
    let dot_cfg = EvalConfig {
        flags: ModFlags::DOT,
        keyword_flags: without_hit(cfg.keyword_flags) | KeywordFlags::CHAOS_DOT,
        ..cfg.clone()
    };
    let effective =
        dot_effective_mult_with_taken_cfg(env, &dot_cfg, &EvalConfig::default(), "Chaos");
    out.set("DecayEffMult", effective);
    let damage = base
        * damage_mods(db, &dot_cfg, "Chaos", 0.0)
        * dot_multiplier(db, &dot_cfg, "ChaosDotMultiplier", false)
        * effective;
    out.set("DecayDPS", damage);
    out.set(
        "DecayDuration",
        DECAY_DURATION * timing::debuff_duration_mult(env, cfg),
    );
}
