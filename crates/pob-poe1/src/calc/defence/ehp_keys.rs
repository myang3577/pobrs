//! Per-damage-type taken multipliers, pool internals, and stun stats (`CalcDefence`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::pools::{DAMAGE_TYPES, HitTypeInfo, PoolSpec, apply_bypass_buffer, is_elemental};
use super::{cfg, flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

fn base_sum(env: &Env<'_>, names: &[&str]) -> f64 {
    env.db.sum(ModType::Base, names, &cfg())
}

fn misc_const(env: &Env<'_>, name: &str, default: f64) -> f64 {
    env.constants
        .and_then(|c| c.misc_const(name))
        .unwrap_or(default)
}

/// Enemy overwhelm of `kind` before `SelfIgnore<Type>DamageReduction` applies.
pub(super) fn enemy_overwhelm(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> f64 {
    if kind == "Physical" {
        env.enemy.physical_overwhelm
            + env.enemy_db.sum(ModType::Base, &["PhysicalOverwhelm"], cfg)
            + env.db.sum(ModType::Base, &["EnemyPhysicalOverwhelm"], cfg)
    } else {
        0.0
    }
}

/// Per-type inputs of [`record_hit`].
pub(super) struct HitRecord<'a> {
    pub(super) kind: &'a str,
    pub(super) cfg: &'a EvalConfig,
    pub(super) taken_damage: f64,
    pub(super) taken_hit: f64,
    pub(super) reduct_mult: f64,
    pub(super) info: &'a HitTypeInfo,
}

/// Sets the per-type hit multipliers that `incoming_hit_for_type` computes along the way.
pub(super) fn record_hit(env: &Env<'_>, rec: &HitRecord<'_>, out: &mut Poe1CalcOutput) {
    let kind = rec.kind;
    let info = rec.info;
    let (_, attack, spell) = taken_mult_for(env, rec.cfg, kind);
    let hit_mult = if rec.taken_damage > 0.0 {
        rec.taken_hit / rec.taken_damage
    } else {
        0.0
    };
    out.set(&format!("{kind}TakenHitMult"), hit_mult);
    out.set(&format!("{kind}AttackTakenHitMult"), attack);
    out.set(&format!("{kind}SpellTakenHitMult"), spell);
    // The unprefixed stats keep the value of the last damage type.
    out.set("AttackTakenHitMult", attack);
    out.set("SpellTakenHitMult", spell);
    out.set(
        &format!("{kind}EffectiveAppliedArmour"),
        info.eff_applied_armour,
    );
    out.set(&format!("{kind}ResistTakenHitMulti"), info.resist_mult);
    out.set(
        &format!("{kind}AfterReductionTakenHitMulti"),
        info.after_reduction_taken_mult,
    );
    out.set(
        &format!("{kind}BaseTakenHitMult"),
        info.resist_mult * rec.reduct_mult * info.after_reduction_taken_mult,
    );
    out.set(&format!("{kind}takenFlat"), info.taken_flat);
    // Damage over time has no enemy hit, so it has no penetration or overwhelm.
    let hit_less = env.enemy.damage_type == "DamageOverTime";
    let (pen, overwhelm) = if hit_less {
        (0.0, 0.0)
    } else {
        (
            env.enemy.player_pen(kind),
            enemy_overwhelm(env, rec.cfg, kind),
        )
    };
    out.set(&format!("{kind}EnemyPen"), pen);
    out.set(&format!("{kind}EnemyOverwhelm"), overwhelm);
    out.set(&format!("{kind}EnemyDamageMult"), info.enemy_damage_mult);
}

/// `(1 + inc / 100) * more` over `names`, floored at zero.
fn taken_mult(db: &dyn ModStore, cfg: &EvalConfig, names: &[String]) -> f64 {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let inc = db.sum(ModType::Inc, &names, cfg);
    ((1.0 + inc / 100.0) * db.more(&names, cfg)).max(0.0)
}

fn taken_names(kind: &str, scopes: &[&str]) -> Vec<String> {
    let mut names = Vec::new();
    for scope in scopes {
        names.push(format!("Damage{scope}"));
        names.push(format!("{kind}Damage{scope}"));
        if is_elemental(kind) {
            names.push(format!("ElementalDamage{scope}"));
        }
    }
    names
}

/// Sets `<Type>TakenReflect` and `<Type>TakenDotMult`.
pub(super) fn record_taken_multipliers(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let mut db = ModDB::with_parent(&env.db);
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    out.set_flag("AnyTakenReflect", false);
    for kind in DAMAGE_TYPES {
        let mut reflect = taken_names(kind, &["Taken", "TakenWhenHit"]);
        reflect.push("ReflectedDamageTaken".to_owned());
        reflect.push(format!("{kind}ReflectedDamageTaken"));
        if is_elemental(kind) {
            reflect.push("ElementalReflectedDamageTaken".to_owned());
        }
        out.set(
            &format!("{kind}TakenReflect"),
            taken_mult(&db, &cfg, &reflect),
        );

        let resist = if flag(env, &format!("SelfIgnore{kind}Resistance")) {
            0.0
        } else {
            out.stats
                .get(&format!("{kind}ResistOverTime"))
                .or_else(|| out.stats.get(&format!("{kind}Resist")))
                .copied()
                .unwrap_or(0.0)
        };
        let reduction = if flag(env, &format!("SelfIgnoreBase{kind}DamageReduction")) {
            0.0
        } else {
            out.stat(&format!("Base{kind}DamageReduction"))
        };
        let dot = taken_names(kind, &["Taken", "TakenOverTime"]);
        let mult = (1.0 - resist / 100.0) * (1.0 - reduction / 100.0) * taken_mult(&db, &cfg, &dot);
        out.set(&format!("{kind}TakenDotMult"), mult.max(0.0));
    }
}

fn record_prevented_life_loss(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let prevented = base_sum(env, &["LifeLossPrevented"]).min(100.0);
    let initial = base_sum(env, &["LifeLossBelowHalfPrevented"]);
    let below_half = (1.0 - prevented / 100.0) * initial;
    let total = if env.config.flag("conditionLowLife") {
        prevented + below_half
    } else {
        let portion = (out.stat("Life") * 0.5 / out.stat("LifeRecoverable")).min(1.0);
        prevented + below_half * portion
    };
    out.set("preventedLifeLoss", prevented);
    out.set("preventedLifeLossBelowHalf", below_half);
    out.set("preventedLifeLossTotal", total);
}

fn record_bypass(env: &Env<'_>, spec: &PoolSpec, out: &mut Poe1CalcOutput) {
    let unblocked = flag(env, "UnblockedDamageDoesBypassES");
    let chaos_flag = flag(env, "ChaosNotBypassEnergyShield");
    let mut any = unblocked || chaos_flag;
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        out.set(&format!("{kind}EnergyShieldBypass"), spec.es_bypass[i]);
        let name = format!("{kind}EnergyShieldBypass");
        let raw = env
            .db
            .override_val(&[&name], &cfg())
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| base_sum(env, &[&name]));
        any |= !unblocked && raw != 0.0;
    }
    out.set_flag("AnyBypass", any);
    out.set(
        "MinimumBypass",
        spec.es_bypass.iter().copied().fold(100.0, f64::min),
    );
}

/// Effective-life and hit pools through Mind over Matter, per type.
pub(super) struct MomPools {
    pub(super) effective_life: [f64; 5],
    pub(super) shared_effective_life: f64,
    pub(super) hit_pools: [f64; 5],
    pub(super) shared_hit_pool: f64,
}

fn record_mind_over_matter(
    env: &Env<'_>,
    spec: &PoolSpec,
    mom: &MomPools,
    out: &mut Poe1CalcOutput,
) {
    let shared = base_sum(env, &["DamageTakenFromManaBeforeLife"]).min(100.0);
    let min_bypass = out.stat("MinimumBypass");
    let mut any_specific = false;
    out.set("sharedMindOverMatter", shared);
    out.set("sharedManaEffectiveLife", mom.shared_effective_life);
    if mom.shared_hit_pool.is_finite() {
        out.set("sharedMoMHitPool", mom.shared_hit_pool);
    }
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let typed =
            base_sum(env, &[&format!("{kind}DamageTakenFromManaBeforeLife")]).min(100.0 - shared);
        any_specific |= typed > 0.0 || (spec.es_bypass[i] > min_bypass && shared > 0.0);
        out.set(&format!("{kind}MindOverMatter"), typed);
        out.set(&format!("{kind}ManaEffectiveLife"), mom.effective_life[i]);
        if mom.hit_pools[i].is_finite() {
            out.set(&format!("{kind}MoMHitPool"), mom.hit_pools[i]);
        }
    }
    out.set_flag("AnySpecificMindOverMatter", any_specific);
    out.set_flag("OnlySharedMindOverMatter", false);
}

fn record_guard_and_aegis(env: &Env<'_>, spec: &PoolSpec, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let shared_rate = base_sum(env, &["GuardAbsorbRate"]).min(100.0);
    out.set("sharedGuardAbsorbRate", shared_rate);
    if shared_rate > 0.0 {
        out.set_flag("OnlySharedGuard", true);
        out.set("sharedGuardAbsorb", spec.shared_guard);
    }
    let mut any_guard = false;
    let mut any_aegis = spec.shared_aegis > 0.0 || spec.shared_ele_aegis > 0.0;
    let mut typed_aegis = false;
    out.set("sharedAegis", spec.shared_aegis);
    out.set("sharedElementalAegis", spec.shared_ele_aegis);
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let rate = base_sum(env, &[&format!("{kind}GuardAbsorbRate")]).min(100.0);
        out.set(&format!("{kind}GuardAbsorbRate"), rate);
        if rate > 0.0 {
            any_guard = true;
            out.set_flag("OnlySharedGuard", false);
            out.set(&format!("{kind}GuardAbsorb"), spec.typed_guard[i]);
        }
        let aegis = env
            .db
            .max_val(&[&format!("{kind}AegisValue")], &cfg)
            .unwrap_or(0.0);
        let aegis = if aegis > 0.0 { aegis } else { 0.0 };
        any_aegis |= aegis > 0.0;
        typed_aegis |= aegis > 0.0;
        out.set(&format!("{kind}Aegis"), aegis);
        if is_elemental(kind) {
            out.set(
                &format!("{kind}AegisDisplay"),
                aegis + spec.shared_ele_aegis,
            );
        }
    }
    out.set_flag("AnyGuard", any_guard);
    out.set_flag("AnyAegis", any_aegis);
    let mom_specific = out.flags.get("AnySpecificMindOverMatter") == Some(&true);
    out.set_flag(
        "ehpSectionAnySpecificTypes",
        mom_specific || any_guard || typed_aegis || spec.shared_ele_aegis > 0.0,
    );
}

/// Allies and effects that take damage before the player.
pub(super) fn record_allies(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let category = env.enemy.damage_type.as_str();
    for (name, redirect, melee_only) in [
        ("Minion", "takenFromMinionBeforeYou", false),
        (
            "RadianceSentinel",
            "takenFromRadianceSentinelBeforeYou",
            false,
        ),
        ("Spectre", "takenFromSpectresBeforeYou", false),
        ("Totem", "takenFromTotemsBeforeYou", false),
        (
            "VaalRejuvenationTotem",
            "takenFromVaalRejuvenationTotemsBeforeYou",
            false,
        ),
        ("VoidSpawn", "takenFromVoidSpawnBeforeYou", false),
        ("StoneGolem", "takenFromStoneGolemBeforeYou", true),
    ] {
        let mut mitigation = base_sum(env, &[redirect]);
        if melee_only {
            mitigation = match category {
                "Melee" => mitigation,
                "Average" => mitigation / 4.0,
                _ => 0.0,
            };
        }
        out.set(&format!("{name}AllyDamageMitigation"), mitigation);
    }
    out.set("FrostShieldLife", base_sum(env, &["FrostGlobeHealth"]));
    out.set(
        "FrostShieldDamageMitigation",
        base_sum(env, &["FrostGlobeDamageMitigation"]),
    );
    let mut soul_link = base_sum(env, &["TakenFromParentESBeforeYou"]);
    if soul_link == 0.0 {
        soul_link = base_sum(env, &["TakenFromPartyMemberESBeforeYou"]);
    }
    out.set("SoulLinkMitigation", soul_link);
    out.set(
        "VaalArcticArmourLife",
        base_sum(env, &["VaalArcticArmourMaxHits"]),
    );
    let arctic = env
        .db
        .sum(ModType::More, &["VaalArcticArmourMitigation"], &cfg());
    out.set("VaalArcticArmourMitigation", (-arctic / 100.0).min(1.0));
}

/// Sets Mind over Matter, bypass, guard, aegis, ally, and `<Type>TotalPool` stats.
pub(super) fn record_pools(
    env: &Env<'_>,
    spec: &PoolSpec,
    mom: &MomPools,
    out: &mut Poe1CalcOutput,
) {
    record_prevented_life_loss(env, out);
    record_bypass(env, spec, out);
    record_mind_over_matter(env, spec, mom, out);
    record_guard_and_aegis(env, spec, out);
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let pool = mom.effective_life[i];
        let total = if spec.es_bypass[i] < 100.0 && !spec.eb_protects_mana {
            apply_bypass_buffer(pool, spec.es_cap, spec.es_bypass[i])
        } else {
            pool
        };
        out.set(&format!("{kind}TotalPool"), total);
        let dot_ehp = total / out.stat(&format!("{kind}TakenDotMult"));
        if dot_ehp.is_finite() {
            out.set(&format!("{kind}DotEHP"), dot_ehp);
        }
    }
}

fn stun_threshold(env: &Env<'_>, out: &Poe1CalcOutput) -> f64 {
    let es = out.stat("EnergyShield");
    let mut base = if flag(env, "StunThresholdBasedOnEnergyShieldInsteadOfLife") {
        es * base_sum(env, &["StunThresholdEnergyShieldPercent"]) / 100.0
    } else if flag(env, "StunThresholdBasedOnManaInsteadOfLife") {
        out.stat("Mana") * base_sum(env, &["StunThresholdManaPercent"]) / 100.0
    } else if flag(env, "ChaosInoculation") {
        base_sum(env, &["Life"])
    } else {
        out.stat("Life")
    };
    if flag(env, "AddESToStunThreshold") {
        base += es * base_sum(env, &["ESToStunThresholdPercent"]) / 100.0;
    }
    base * (1.0 + env.db.sum(ModType::Inc, &["StunThreshold"], &cfg()) / 100.0)
}

fn stun_durations(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let inc = |names: &[&str]| 1.0 + env.db.sum(ModType::Inc, names, &cfg()) / 100.0;
    let base = misc_const(env, "StunBaseDuration", 0.35);
    let tick = misc_const(env, "ServerTickRate", 30.303_030_303_030_3);
    let duration = inc(&["StunDuration"]);
    // A recovery of -100% or less never ends the stun, which is infinite and so not set.
    let rounded = |divisor: f64| {
        if divisor <= 0.0 {
            f64::INFINITY
        } else {
            (base * duration / divisor * tick).ceil() / tick
        }
    };
    out.set("StunDuration", rounded(inc(&["StunRecovery"])));
    out.set(
        "BlockDuration",
        rounded(inc(&["StunRecovery", "BlockRecovery"])),
    );
}

/// Sets the stun stats. It needs `totalTakenHit` and `PhysicalTakenHit`.
pub(super) fn record_stun(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let threshold = stun_threshold(env, out);
    let mut not_avoid = if flag(env, "StunImmune") {
        0.0
    } else {
        100.0 - base_sum(env, &["AvoidStun"]).min(100.0)
    };
    if out.stat("EnergyShield") > out.stat("totalTakenHit")
        && !flag(env, "EnergyShieldProtectsMana")
    {
        not_avoid *= 0.5;
    }
    out.set("StunThreshold", threshold);
    out.set("StunAvoidChance", 100.0 - not_avoid);
    if 100.0 - not_avoid >= 100.0 {
        out.set("StunDuration", 0.0);
        out.set("BlockDuration", 0.0);
    } else {
        stun_durations(env, out);
    }
    out.set(
        "InterruptStunAvoidChance",
        base_sum(env, &["AvoidInterruptStun"]).min(100.0),
    );
    let not_melee = misc_const(env, "StunNotMeleeDamageMult", 0.75);
    let mut damage = out.stat("totalTakenHit") + out.stat("PhysicalTakenHit") * 0.25;
    match env.enemy.damage_type.as_str() {
        "Average" => damage *= not_melee,
        _ => damage *= (1.0 + not_melee * 3.0) / 4.0,
    }
    let base_chance = if damage <= 0.0 {
        0.0
    } else if threshold <= 0.0 {
        100.0
    } else {
        (misc_const(env, "StunBaseMult", 200.0) * damage / threshold).min(100.0)
    };
    let needed = misc_const(env, "MinStunChanceNeeded", 20.0);
    let chance = if base_chance > needed {
        base_chance
    } else {
        0.0
    };
    out.set("SelfStunChance", chance * not_avoid / 100.0);
}

/// Hit, attack, and spell damage taken multipliers of `kind`.
pub(super) fn taken_mult_for(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> (f64, f64, f64) {
    let mut base_names = vec!["DamageTaken".to_owned(), format!("{kind}DamageTaken")];
    if is_elemental(kind) {
        base_names.push("ElementalDamageTaken".to_owned());
    }
    let mut hit_names = base_names.clone();
    hit_names.push("DamageTakenWhenHit".to_owned());
    hit_names.push(format!("{kind}DamageTakenWhenHit"));
    if is_elemental(kind) {
        hit_names.push("ElementalDamageTakenWhenHit".to_owned());
    }
    let hit_refs: Vec<&str> = hit_names.iter().map(String::as_str).collect();
    // Taken modifiers can depend on the state of the enemy, such as `Blinded`.
    let mut db = ModDB::with_parent(&env.db);
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    let taken_inc = db.sum(ModType::Inc, &hit_refs, cfg);
    let taken_more = db.more(&hit_refs, cfg);
    let mult = |extra: &str| {
        let inc = taken_inc + db.sum(ModType::Inc, &[extra], cfg);
        let more = taken_more * db.more(&[extra], cfg);
        ((1.0 + inc / 100.0) * more).max(0.0)
    };
    let hit_mult = ((1.0 + taken_inc / 100.0) * taken_more).max(0.0);
    (
        hit_mult,
        mult("AttackDamageTaken"),
        mult("SpellDamageTaken"),
    )
}

/// Flat damage taken of `kind` for the enemy damage category `cat` (`takenFlat`).
pub(super) fn taken_flat_for(env: &Env<'_>, cfg: &EvalConfig, kind: &str, cat: &str) -> f64 {
    let sum = |names: &[&str]| env.db.sum(ModType::Base, names, cfg);
    let base = sum(&[
        "DamageTaken",
        &format!("{kind}DamageTaken"),
        "DamageTakenWhenHit",
        &format!("{kind}DamageTakenWhenHit"),
    ]);
    let attacks = [
        "DamageTakenFromAttacks",
        &format!("{kind}DamageTakenFromAttacks"),
    ];
    let spells = [
        "DamageTakenFromSpells",
        &format!("{kind}DamageTakenFromSpells"),
    ];
    let spell_projectiles = [
        "DamageTakenFromSpellProjectiles",
        &format!("{kind}DamageTakenFromSpellProjectiles"),
    ];
    let extra = match cat {
        "Melee" | "Projectile" => sum(&[
            attacks[0],
            attacks[1],
            &format!("{kind}DamageTakenFrom{cat}Attacks"),
        ]),
        "Spell" | "SpellProjectile" => sum(&[spells[0], spells[1], spell_projectiles[1]]),
        "Average" => {
            sum(&attacks) / 2.0
                + sum(&[&format!("{kind}DamageTakenFromProjectileAttacks")]) / 4.0
                + sum(&spells) / 2.0
                + sum(&spell_projectiles) / 4.0
        }
        _ => 0.0,
    };
    base + extra
}
