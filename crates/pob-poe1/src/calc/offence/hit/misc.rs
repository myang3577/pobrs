//! Hit stats of the main skill that other stats build on: base damage ranges, critical strike
//! effect, double and triple damage, ailment and knockback chances, stun, ruthless/fist of war,
//! non-damaging ailments, and enemy regeneration.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::damage::{base_range, double_triple};
use super::super::skill::MainSkill;
use super::super::timing::warcry::fist_of_war_effect;
use super::ailment_rules::{elemental_share, final_share, only_from_crit};
use super::ruthless::RuthlessBlows;
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

const KNOCKBACK_DISTANCE: f64 = 4.0;
/// Chill effect of a chilling area, and the highest chill effect, in percent.
const CHILL_BASE: f64 = 10.0;
const CHILL_CAP: f64 = 30.0;

/// Static base-damage output keys for each damage type in `DAMAGE_TYPES` order.
const BASE_DAMAGE_KEYS: [(&str, &str); 5] = [
    ("PhysicalMinBase", "PhysicalMaxBase"),
    ("LightningMinBase", "LightningMaxBase"),
    ("ColdMinBase", "ColdMaxBase"),
    ("FireMinBase", "FireMaxBase"),
    ("ChaosMinBase", "ChaosMaxBase"),
];

/// Static enemy regeneration modifier and output keys.
const ENEMY_REGEN_KEYS: [(&str, &str); 3] = [
    ("LifeRegen", "EnemyLifeRegen"),
    ("ManaRegen", "EnemyManaRegen"),
    ("EnergyShieldRegen", "EnemyEnergyShieldRegen"),
];

/// Static modifier and output keys for one non-damaging elemental ailment.
struct AilmentMeta {
    name: &'static str,
    associated: &'static str,
    base_dur: f64,
    is_alt: bool,
    cannot: &'static str,
    enemy_chance: &'static str,
    self_chance: &'static str,
    crits_dont_always: &'static str,
    chance_on_hit: &'static str,
    chance_on_crit: &'static str,
    chance: &'static str,
    enemy_duration: &'static str,
    self_duration: &'static str,
    duration: &'static str,
    enemy_effect: &'static str,
    self_effect: &'static str,
    effect_mod: &'static str,
}

macro_rules! ailment_meta {
    ($name:literal, $assoc:literal, $dur:expr, $alt:expr) => {
        AilmentMeta {
            name: $name,
            associated: $assoc,
            base_dur: $dur,
            is_alt: $alt,
            cannot: concat!("Cannot", $name),
            enemy_chance: concat!("Enemy", $name, "Chance"),
            self_chance: concat!("Self", $name, "Chance"),
            crits_dont_always: concat!("CritsDontAlways", $name),
            chance_on_hit: concat!($name, "ChanceOnHit"),
            chance_on_crit: concat!($name, "ChanceOnCrit"),
            chance: concat!($name, "Chance"),
            enemy_duration: concat!("Enemy", $name, "Duration"),
            self_duration: concat!("Self", $name, "Duration"),
            duration: concat!($name, "Duration"),
            enemy_effect: concat!("Enemy", $name, "Effect"),
            self_effect: concat!("Self", $name, "Effect"),
            effect_mod: concat!($name, "EffectMod"),
        }
    };
}

/// Elemental ailments that `CalcOffence.lua` handles beside ignite.
const AILMENTS: [AilmentMeta; 6] = [
    ailment_meta!("Chill", "Cold", 2.0, false),
    ailment_meta!("Freeze", "Cold", 0.0, false),
    ailment_meta!("Shock", "Lightning", 2.0, false),
    ailment_meta!("Scorch", "Fire", 4.0, true),
    ailment_meta!("Brittle", "Cold", 4.0, true),
    ailment_meta!("Sap", "Lightning", 4.0, true),
];

/// Controls which pass-only extras [`calculate`] evaluates.
#[derive(Clone, Copy)]
pub(in crate::calc::offence) struct PassExtras {
    /// Whether to calculate Ruthless Blows, Fist of War effect, and Knockback stats.
    pub(in crate::calc::offence) ruthless_and_knockback: bool,
    /// Whether to calculate chilling area stats for `ChillingArea`/`NonHitChill` skills.
    pub(in crate::calc::offence) chilling_area: bool,
}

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

/// Ruthless blows, Fist of War, and knockback of a pass (`CalcOffence.lua:3009-3065`).
fn ruthless_and_knockback(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    out.set("FistOfWarDamageEffect", fist_of_war_effect(db, out));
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

pub(in crate::calc::offence) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    extras: PassExtras,
    out: &mut Poe1CalcOutput,
) {
    let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let hit = cfg.flags.contains(ModFlags::HIT);
    for (index, &(min_key, max_key)) in BASE_DAMAGE_KEYS.iter().enumerate() {
        let (min, max) = base_range(env, skill, db, cfg, index);
        out.set(min_key, min);
        out.set(max_key, max);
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
    ailment_chances(env, db, cfg, out);
    if extras.ruthless_and_knockback {
        let knockback = if hit && !db.flag(&["CannotKnockback"], cfg) {
            sum("EnemyKnockbackChance")
        } else {
            0.0
        };
        out.set("KnockbackChanceOnHit", knockback);
        out.set("KnockbackChanceOnCrit", knockback);
        ruthless_and_knockback(env, db, cfg, out);
    }
    if extras.chilling_area && (skill.has_type("ChillingArea") || skill.has_type("NonHitChill")) {
        chilling_area(env, db, cfg, out);
    }
    super::stun::enemy_stun(env, db, cfg, out);
    for &(mod_key, out_key) in &ENEMY_REGEN_KEYS {
        let regen = env.enemy_db.sum(ModType::Inc, &[mod_key], cfg);
        out.set(out_key, regen);
    }
}

/// Whether the hits that inflict the ailment deal damage.
fn ailment_source_damage(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &AilmentMeta,
    out: &Poe1CalcOutput,
) -> bool {
    let crit = out.stat("CritChance") / 100.0;
    let from_hit = out.stat(ailment.chance_on_hit) * (1.0 - crit);
    let from_crit = out.stat(ailment.chance_on_crit) * crit;
    let (hit, crit) = average_source_damage(db, cfg, (ailment.name, ailment.associated), out);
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
    ailment: &AilmentMeta,
    out: &mut Poe1CalcOutput,
) {
    if ailment.name == "Freeze" {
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
    if ailment.base_dur <= 0.0 {
        return;
    }
    let player_duration = [
        ailment.enemy_duration,
        "EnemyElementalAilmentDuration",
        "EnemyAilmentDuration",
    ];
    let enemy_duration = [
        ailment.self_duration,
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
        ailment.duration,
        ailment.base_dur * dur_mod * super::super::timing::debuff_duration_mult(env, cfg),
    );
    let eff_mod = modifier(db, cfg, &[ailment.enemy_effect])
        * modifier(
            &env.enemy_db,
            &EvalConfig::default(),
            &[ailment.self_effect],
        );
    out.set(ailment.effect_mod, eff_mod);
}

fn ailment_hit_crit(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ailment: &AilmentMeta,
    hit: bool,
) -> (f64, f64) {
    let share = elemental_share(env, ailment.name);
    if !hit || share == 0.0 || db.flag(&[ailment.cannot], cfg) {
        return (0.0, 0.0);
    }
    let chance = if ailment.name == "Chill" {
        100.0
    } else {
        let own = db.sum(ModType::Base, &[ailment.enemy_chance], cfg);
        own + env.enemy_db.sum(
            ModType::Base,
            &[ailment.self_chance],
            &EvalConfig::default(),
        )
    };
    let ignites_scorch =
        ailment.name == "Scorch" && env.db.flag(&["IgniteCanScorch"], &EvalConfig::default());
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
    let fixed = db.flag(&[ailment.crits_dont_always], cfg)
        || (ailment.is_alt && !db.flag(&["CritAlwaysAltAilments"], cfg));
    let on_crit = if fixed && !ignites_scorch {
        on_hit
    } else {
        100.0
    };
    let rest = final_share(env, ailment.name);
    (on_hit * rest, on_crit * rest)
}

/// Chances, durations, and effect mods of non-damaging elemental ailments.
fn ailment_chances(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let hit = cfg.flags.contains(ModFlags::HIT);
    let cc = out.stat("CritChance") / 100.0;
    let only_from_crit = only_from_crit(env, db, cfg);
    let never_from_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    for ailment in &AILMENTS {
        let (mut on_hit, mut on_crit) = ailment_hit_crit(env, db, cfg, ailment, hit);
        if only_from_crit {
            on_hit = 0.0;
        }
        // Elemental Overload and Perfect Agony (`CalcOffence.lua:4349`).
        if never_from_crit {
            on_crit = on_hit;
        }
        out.set(ailment.chance_on_hit, on_hit);
        out.set(ailment.chance_on_crit, on_crit);
        if on_hit + on_crit <= 0.0 {
            continue;
        }
        let eff_chance = on_hit * (1.0 - cc) + on_crit * cc;
        out.set(ailment.chance, eff_chance);
        // Upstream divides the source damage by the chance, so a zero chance gives NaN damage and
        // skips the duration and effect.
        if eff_chance > 0.0 && ailment_source_damage(db, cfg, ailment, out) {
            set_ailment_timing(env, db, cfg, ailment, out);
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
