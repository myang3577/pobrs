//! Hit stats of the main skill that other stats build on: base damage ranges, critical strike
//! effect, double and triple damage, ailment and knockback chances, stun, ruthless/fist of war,
//! non-damaging ailments, and enemy regeneration.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::damage::{base_range, double_triple};
use super::super::skill::MainSkill;
use super::ailment_rules::{elemental_share, final_share, only_from_crit};
use super::ruthless::RuthlessBlows;
use crate::calc::modlib::{modifier, round, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

const KNOCKBACK_DISTANCE: f64 = 4.0;
/// Chill effect of a chilling area, and the highest chill effect, in percent.
const CHILL_BASE: f64 = 10.0;
const CHILL_CAP: f64 = 30.0;

/// Elemental ailments that `CalcOffence.lua` handles beside ignite:
/// `(name, associated_damage_type, base_duration, is_alt)`.
const AILMENTS: [(&str, &str, f64, bool); 6] = [
    ("Chill", "Cold", 2.0, false),
    ("Freeze", "Cold", 0.0, false),
    ("Shock", "Lightning", 2.0, false),
    ("Scorch", "Fire", 4.0, true),
    ("Brittle", "Cold", 4.0, true),
    ("Sap", "Lightning", 4.0, true),
];

/// Effect of an area that chills without a hit.
fn chilling_area(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let enemy_cfg = EvalConfig::default();
    let player = [
        "EnemyChillDuration",
        "EnemyAilmentDuration",
        "EnemyElementalAilmentDuration",
    ];
    let enemy = [
        "SelfChillDuration",
        "SelfAilmentDuration",
        "SelfElementalAilmentDuration",
    ];
    let inc =
        db.sum(ModType::Inc, &player, cfg) + env.enemy_db.sum(ModType::Inc, &enemy, &enemy_cfg);
    let more = db.more(&player, cfg) * env.enemy_db.more(&enemy, &enemy_cfg);
    out.set("ChillDurationMod", (1.0 + inc / 100.0) * more);
    let effect = modifier(db, cfg, &["EnemyChillEffect"])
        * modifier(&env.enemy_db, &enemy_cfg, &["SelfChillEffect"]);
    out.set("ChillEffectMod", effect);
    let cap = db
        .override_val(&["ChillMax"], &enemy_cfg)
        .and_then(|value| value.as_number())
        .unwrap_or_else(|| CHILL_CAP + db.sum(ModType::Base, &["ChillMax"], &enemy_cfg));
    out.set("ChillSourceEffect", (CHILL_BASE * effect).floor().min(cap));
}

fn non_attack_misc(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    out.set("FistOfWarDamageEffect", 1.0);
    let ruthless = RuthlessBlows::new(env, db, cfg);
    out.set("RuthlessBlowMaxCount", ruthless.max_count);
    out.set("RuthlessBlowChance", ruthless.chance);
    out.set("RuthlessBlowHitMultiplier", ruthless.hit_multiplier);
    out.set("RuthlessBlowAilmentMultiplier", ruthless.ailment_multiplier);
    out.set("RuthlessBlowHitEffect", ruthless.hit_effect());
    out.set("RuthlessBlowAilmentEffect", ruthless.ailment_effect());

    let cc = out.stat("CritChance") / 100.0;
    let kb_hit = out.stat("KnockbackChanceOnHit");
    let kb_crit = out.stat("KnockbackChanceOnCrit");
    let self_kb = env
        .enemy_db
        .sum(ModType::Base, &["SelfKnockbackChance"], cfg);
    out.set(
        "KnockbackChance",
        (kb_hit * (1.0 - cc) + kb_crit * cc + self_kb).min(100.0),
    );
    if out.stat("KnockbackChance") > 0.0 {
        let distance = KNOCKBACK_DISTANCE * modifier(db, cfg, &["EnemyKnockbackDistance"]);
        out.set("KnockbackDistance", round(distance));
    }
}

/// Stun threshold and stun duration of the enemy.
fn enemy_stun(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let cc = out.stat("CritChance") / 100.0;
    let stun_red = -db.sum(ModType::Inc, &["EnemyStunThreshold"], cfg);
    let thresh_mod = if stun_red > 75.0 {
        1.0 - (75.0 + (stun_red - 75.0) * 25.0 / (stun_red - 50.0)) / 100.0
    } else {
        1.0 - stun_red / 100.0
    };
    out.set("EnemyStunThresholdMod", thresh_mod);
    let base_stun = skill_data_num(db, cfg, "baseStunDuration").unwrap_or(0.35);
    let inc_dur = db.sum(ModType::Inc, &["EnemyStunDuration"], cfg);
    let inc_crit = db.sum(ModType::Inc, &["EnemyStunDurationOnCrit"], cfg);
    let more_dur = db.more(&["EnemyStunDuration"], cfg);
    let dbl_chance = (db.sum(ModType::Base, &["DoubleEnemyStunDurationChance"], cfg)
        + env
            .enemy_db
            .sum(ModType::Base, &["SelfDoubleStunDurationChance"], cfg))
    .min(100.0);
    let inc_recov = env.enemy_db.sum(ModType::Inc, &["StunRecovery"], cfg);
    let mut stun_dur = base_stun * more_dur / (1.0 + inc_recov / 100.0);
    stun_dur *= 1.0 + (inc_dur + inc_crit * cc) / 100.0;
    if dbl_chance != 0.0 {
        stun_dur *= 1.0 + dbl_chance / 100.0;
    }
    out.set("EnemyStunDuration", stun_dur);
}

pub(in crate::calc::offence) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let hit = cfg.flags.contains(ModFlags::HIT);
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let (min, max) = base_range(env, skill, db, cfg, index);
        out.set(&format!("{kind}MinBase"), min);
        out.set(&format!("{kind}MaxBase"), max);
    }
    let crit = out.stat("CritChance") / 100.0;
    out.set("CritEffect", 1.0 - crit + crit * out.stat("CritMultiplier"));
    out.set(
        "BonusCritDotMultiplier",
        (sum("CritMultiplier") - 50.0) * sum("CritMultiplierAppliesToDegen") / 10_000.0,
    );
    let (double, triple) = double_triple(env, db, cfg, out.stat("CritChance"), out);
    out.set("DoubleDamageChance", double);
    out.set("TripleDamageChance", triple);
    out.set(
        "DoubleDamageChanceOnCrit",
        sum("DoubleDamageChanceOnCrit").min(100.0),
    );
    out.set(
        "TripleDamageChanceOnCrit",
        sum("TripleDamageChanceOnCrit").min(100.0),
    );
    out.set("DoubleDamageEffect", double / 100.0);
    out.set("TripleDamageEffect", 2.0 * triple / 100.0);
    out.set(
        "ScaledDamageEffect",
        1.0 + double / 100.0 + 2.0 * triple / 100.0,
    );
    ailment_chances(env, skill, db, cfg, out);
    let knockback = if hit && !db.flag(&["CannotKnockback"], cfg) {
        sum("EnemyKnockbackChance")
    } else {
        0.0
    };
    out.set("KnockbackChanceOnHit", knockback);
    out.set("KnockbackChanceOnCrit", knockback);
    if !skill.is_attack() {
        non_attack_misc(env, db, cfg, out);
        if skill.has_type("ChillingArea") || skill.has_type("NonHitChill") {
            chilling_area(env, db, cfg, out);
        }
    }
    enemy_stun(env, db, cfg, out);
    for resource in ["Life", "Mana", "EnergyShield"] {
        let regen = env
            .enemy_db
            .sum(ModType::Inc, &[&format!("{resource}Regen")], cfg);
        out.set(&format!("Enemy{resource}Regen"), regen);
    }
}

/// Whether the hits that inflict the ailment deal damage.
fn ailment_source_damage(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &str,
    associated: &str,
    out: &Poe1CalcOutput,
) -> bool {
    let crit = out.stat("CritChance") / 100.0;
    let chance = |stat: &str| out.stat(&format!("{ailment}{stat}"));
    let from_hit = chance("ChanceOnHit") * (1.0 - crit);
    let from_crit = chance("ChanceOnCrit") * crit;
    let (hit, crit) = average_source_damage(db, cfg, (ailment, associated), out);
    hit * from_hit + crit * from_crit > 0.0
}

/// The average source damage of hits and of critical strikes that inflict `ailment`
/// (`calcAverageSourceDamage`).
pub(super) fn average_source_damage(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (ailment, associated): (&str, &str),
    out: &Poe1CalcOutput,
) -> (f64, f64) {
    let mut damage = (0.0, 0.0);
    for kind in DAMAGE_TYPES {
        if db.flag(&[&format!("DealNo{kind}"), "DealNoDamage"], cfg) {
            continue;
        }
        let allowed = if kind == associated {
            !db.flag(&[&format!("{kind}Cannot{ailment}")], cfg)
        } else {
            db.flag(&[&format!("{kind}Can{ailment}")], cfg)
        };
        if allowed {
            damage.0 += out.stat(&format!("{kind}HitAverage"));
            damage.1 += out.stat(&format!("{kind}CritAverage"));
        }
    }
    damage
}

fn set_ailment_timing(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &str,
    base_dur: f64,
    out: &mut Poe1CalcOutput,
) {
    if ailment == "Freeze" {
        let inc_dur = db.sum(
            ModType::Inc,
            &[
                "EnemyFreezeDuration",
                "EnemyAilmentDuration",
                "EnemyElementalAilmentDuration",
            ],
            cfg,
        ) + env.enemy_db.sum(
            ModType::Inc,
            &[
                "SelfFreezeDuration",
                "SelfElementalAilmentDuration",
                "SelfAilmentDuration",
                "HoarfrostFreezeDuration",
            ],
            &EvalConfig::default(),
        );
        out.set("FreezeDurationMod", 1.0 + inc_dur / 100.0);
        return;
    }
    if base_dur <= 0.0 {
        return;
    }
    let enemy_mod = format!("Enemy{ailment}Duration");
    let self_mod = format!("Self{ailment}Duration");
    let player_duration = [
        enemy_mod.as_str(),
        "EnemyElementalAilmentDuration",
        "EnemyAilmentDuration",
    ];
    let enemy_duration = [
        self_mod.as_str(),
        "SelfElementalAilmentDuration",
        "SelfAilmentDuration",
    ];
    let enemy_cfg = EvalConfig::default();
    let inc = db.sum(ModType::Inc, &player_duration, cfg)
        + env.enemy_db.sum(ModType::Inc, &enemy_duration, &enemy_cfg);
    let dur_mod = (1.0 + inc / 100.0)
        * db.more(&player_duration, cfg)
        * env.enemy_db.more(&enemy_duration, &enemy_cfg);
    out.set(
        &format!("{ailment}Duration"),
        base_dur * dur_mod * super::super::timing::debuff_duration_mult(env, cfg),
    );
    let eff_mod = modifier(db, cfg, &[&format!("Enemy{ailment}Effect")])
        * modifier(
            &env.enemy_db,
            &EvalConfig::default(),
            &[&format!("Self{ailment}Effect")],
        );
    out.set(&format!("{ailment}EffectMod"), eff_mod);
}

fn ailment_hit_crit(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &str,
    is_alt: bool,
    hit: bool,
) -> (f64, f64) {
    let share = elemental_share(env, ailment);
    if !hit || share == 0.0 || db.flag(&[&format!("Cannot{ailment}")], cfg) {
        return (0.0, 0.0);
    }
    let chance = if ailment == "Chill" {
        100.0
    } else {
        let own = db.sum(ModType::Base, &[&format!("Enemy{ailment}Chance")], cfg);
        let self_chance = format!("Self{ailment}Chance");
        own + env
            .enemy_db
            .sum(ModType::Base, &[&self_chance], &EvalConfig::default())
    };
    let ignites_scorch =
        ailment == "Scorch" && env.db.flag(&["IgniteCanScorch"], &EvalConfig::default());
    let chance = if ignites_scorch {
        let ignite = db.sum(ModType::Base, &["EnemyIgniteChance"], cfg)
            + env
                .enemy_db
                .sum(ModType::Base, &["SelfIgniteChance"], &EvalConfig::default());
        chance + ignite * elemental_share(env, "Ignite")
    } else {
        chance
    };
    let on_hit = (chance * share).min(100.0);
    let fixed = db.flag(&[&format!("CritsDontAlways{ailment}")], cfg)
        || (is_alt && !db.flag(&["CritAlwaysAltAilments"], cfg));
    let on_crit = if fixed && !ignites_scorch {
        on_hit
    } else {
        100.0
    };
    let rest = final_share(env, ailment);
    (on_hit * rest, on_crit * rest)
}

/// Chances, durations, and effect mods of non-damaging elemental ailments.
fn ailment_chances(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let hit = cfg.flags.contains(ModFlags::HIT);
    let cc = out.stat("CritChance") / 100.0;
    let only_from_crit = only_from_crit(env, db, cfg);
    for (ailment, assoc, base_dur, is_alt) in AILMENTS {
        let (mut on_hit, mut on_crit) = ailment_hit_crit(env, db, cfg, ailment, is_alt, hit);
        if only_from_crit {
            on_hit = 0.0;
        }
        // Elemental Overload and Perfect Agony (`CalcOffence.lua:4349`).
        if db.flag(&["AilmentsAreNeverFromCrit"], cfg) {
            on_crit = on_hit;
        }
        out.set(&format!("{ailment}ChanceOnHit"), on_hit);
        out.set(&format!("{ailment}ChanceOnCrit"), on_crit);
        if on_hit + on_crit <= 0.0 {
            continue;
        }
        let eff_chance = on_hit * (1.0 - cc) + on_crit * cc;
        if ailment != "Chill" || !skill.is_attack() {
            out.set(&format!("{ailment}Chance"), eff_chance);
        }
        // Upstream divides the source damage by the chance, so a zero chance gives NaN damage and
        // skips the duration and effect.
        if eff_chance > 0.0 && ailment_source_damage(db, cfg, ailment, assoc, out) {
            set_ailment_timing(env, db, cfg, ailment, base_dur, out);
        }
    }
}

/// Ailment chances on hit and on critical strike of the main skill.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc::offence) struct Chances {
    pub(in crate::calc::offence) bleed_hit: f64,
    pub(in crate::calc::offence) bleed_crit: f64,
    pub(in crate::calc::offence) poison_hit: f64,
    pub(in crate::calc::offence) poison_crit: f64,
    pub(in crate::calc::offence) chaos_poison: f64,
    pub(in crate::calc::offence) ignite_hit: f64,
    pub(in crate::calc::offence) ignite_crit: f64,
    pub(in crate::calc::offence) impale_hit: f64,
    pub(in crate::calc::offence) impale_crit: f64,
}

fn chance_pair(
    db: &dyn ModStore,
    stat: &str,
    hit_cfg: &EvalConfig,
    crit_cfg: &EvalConfig,
    enabled: bool,
    enemy_bonus: f64,
) -> (f64, f64) {
    if !enabled {
        return (0.0, 0.0);
    }
    (
        (db.sum(ModType::Base, &[stat], hit_cfg) + enemy_bonus).clamp(0.0, 100.0),
        (db.sum(ModType::Base, &[stat], crit_cfg) + enemy_bonus).clamp(0.0, 100.0),
    )
}

fn ignite_chance_pair(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    hit_cfg: &EvalConfig,
    can_hit: bool,
    (self_chance, share): (f64, f64),
) -> (f64, f64) {
    if !can_hit || share == 0.0 || db.flag(&["CannotIgnite"], cfg) {
        return (0.0, 0.0);
    }
    let chance = db.sum(ModType::Base, &["EnemyIgniteChance"], hit_cfg) + self_chance;
    let on_hit = (chance * share).clamp(0.0, 100.0);
    let on_crit = if db.flag(&["CritsDontAlwaysIgnite"], cfg) {
        on_hit
    } else {
        100.0
    };
    (on_hit, on_crit)
}

/// The query context of hits that are, or are not, critical strikes.
fn with_crit(cfg: &EvalConfig, crit: bool) -> EvalConfig {
    let mut cfg = cfg.clone();
    cfg.conditions.insert("CriticalStrike".to_owned(), crit);
    cfg
}

pub(in crate::calc::offence) fn read_chances(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Chances {
    let can_hit = cfg.flags.contains(ModFlags::HIT);
    let [hit_cfg, crit_cfg] = [false, true].map(|crit| with_crit(cfg, crit));
    let enemy_sum = |stat: &str| {
        env.enemy_db
            .sum(ModType::Base, &[stat], &EvalConfig::default())
    };
    let (mut bleed_hit, mut bleed_crit) = chance_pair(
        db,
        "BleedChance",
        &hit_cfg,
        &crit_cfg,
        skill.is_attack() && !db.flag(&["CannotBleed"], cfg),
        enemy_sum("SelfBleedChance"),
    );
    let allow_poison = can_hit && !db.flag(&["CannotPoison"], cfg);
    let (mut poison_hit, mut poison_crit) = chance_pair(
        db,
        "PoisonChance",
        &hit_cfg,
        &crit_cfg,
        allow_poison,
        enemy_sum("SelfPoisonChance"),
    );
    let chaos_poison = if allow_poison {
        db.sum(ModType::Base, &["ChaosPoisonChance"], cfg)
            .clamp(0.0, 100.0)
            * final_share(env, "Poison")
    } else {
        0.0
    };
    let ignite_rules = (
        enemy_sum("SelfIgniteChance"),
        elemental_share(env, "Ignite"),
    );
    let (mut ignite_hit, mut ignite_crit) =
        ignite_chance_pair(db, cfg, &hit_cfg, can_hit, ignite_rules);
    for (ailment, hit, crit) in [
        ("Bleed", &mut bleed_hit, &mut bleed_crit),
        ("Poison", &mut poison_hit, &mut poison_crit),
        ("Ignite", &mut ignite_hit, &mut ignite_crit),
    ] {
        let rest = final_share(env, ailment);
        *hit *= rest;
        *crit *= rest;
    }
    if only_from_crit(env, db, cfg) {
        (bleed_hit, poison_hit, ignite_hit) = (0.0, 0.0, 0.0);
    }
    if db.flag(&["AilmentsAreNeverFromCrit"], cfg) {
        bleed_crit = bleed_hit;
        poison_crit = poison_hit;
        ignite_crit = ignite_hit;
    }
    let (impale_hit, impale_crit) = chance_pair(
        db,
        "ImpaleChance",
        &hit_cfg,
        &crit_cfg,
        can_hit && env.mode.effective(),
        0.0,
    );

    out.set("BleedChanceOnHit", bleed_hit);
    out.set("BleedChanceOnCrit", bleed_crit);
    out.set("PoisonChanceOnHit", poison_hit);
    out.set("PoisonChanceOnCrit", poison_crit);
    out.set("ChaosPoisonChance", chaos_poison);
    out.set("IgniteChanceOnHit", ignite_hit);
    out.set("IgniteChanceOnCrit", ignite_crit);
    out.set("ImpaleChance", impale_hit);
    out.set("ImpaleChanceOnCrit", impale_crit);
    Chances {
        bleed_hit,
        bleed_crit,
        poison_hit,
        poison_crit,
        chaos_poison,
        ignite_hit,
        ignite_crit,
        impale_hit,
        impale_crit,
    }
}
