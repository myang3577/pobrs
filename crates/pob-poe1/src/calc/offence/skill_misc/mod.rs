//! Skill outputs without a hit calculation: burst, warcry, impale and totem durations,
//! projectile/chain/pierce/fork/split counts, melee range, aura/reservation mods, and limits.
//! Also Mirage Archer copies of the main skill, minions of summoning skills, and the `FullDPS`
//! sum of skill groups.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use super::SERVER_TICK_RATE;
use super::skill::MainSkill;
use super::skill_funcs::attached_brands;
use crate::calc::breakdown::calcs::offence::damage::Burst;
use crate::calc::modlib::{modifier, set_skill_data, skill_data_flag, skill_data_num, value};
use crate::calc::offence::skill::groups::skill_groups;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

mod corpse;
pub(super) mod full_dps;
pub(super) mod mirage;
mod pacts;
pub(super) mod self_hit;
pub(super) mod skill_state;

pub(super) use pacts::apply_pacts;

pub(super) fn enabled_skills<'a, 'e>(
    env: &'e Env<'a>,
) -> impl Iterator<Item = (MainSkill<'a>, u32)> + use<'a, 'e> {
    enabled_skills_where(env, |_| true)
}

/// The enabled skills that `accepts` selects. The other skills cost no time. A minion has no skills
/// of the build.
pub(super) fn enabled_skills_where<'a, 'e, F: Fn(&SkillDef) -> bool + Copy>(
    env: &'e Env<'a>,
    accepts: F,
) -> impl Iterator<Item = (MainSkill<'a>, u32)> + use<'a, 'e, F> {
    skill_groups(env.doc)
        .filter(|_| !env.is_minion)
        .flat_map(move |(_, group)| MainSkill::resolve_group_where(env, group, accepts))
}

/// Stored uses of a cooldown skill, including `AdditionalCooldownUses`.
pub(super) fn stored_cooldown_uses(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> f64 {
    skill.stored_uses().map_or(1.0, f64::from)
        + db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg)
}

/// Numbers of Brands.
pub(in crate::calc) struct BrandCounts {
    /// The `ActiveBrand` multiplier: the configured number of active Brands, capped by the largest
    /// Brand limit of the Brand skills (`CalcPerform.lua:1397`).
    pub(in crate::calc) active: f64,
    /// Brands attached to the enemy: the largest number of the Brand skills.
    pub(in crate::calc) attached: f64,
}

/// The numbers of Brands. `None` without a Brand skill.
pub(in crate::calc) fn count_brands(env: &Env<'_>) -> Option<BrandCounts> {
    let configured = |name: &str| env.config.input_number(name).unwrap_or(0.0);
    let active = configured("ActiveBrands");
    let attached = configured("BrandsAttachedToEnemy");
    enabled_skills_where(env, |skill| skill.skill_types.iter().any(|t| t == "Brand"))
        .map(|(skill, _)| {
            let (db, cfg) = (skill.mod_db(env), skill.config());
            let limit = db.sum(ModType::Base, &["ActiveBrandLimit"], &cfg);
            BrandCounts {
                active: active.min(limit),
                attached: attached_brands(attached, &db, &cfg),
            }
        })
        .reduce(|a, b| BrandCounts {
            active: a.active.max(b.active),
            attached: a.attached.max(b.attached),
        })
}

/// The `ActiveTotemLimit` and `TotemsSummoned` outputs, set when any active skill summons a
/// totem (`CalcPerform.lua:1410`). The limit is the one of the main skill. `None` without a
/// totem skill.
pub(in crate::calc) fn totems_summoned(env: &Env<'_>) -> Option<(f64, f64)> {
    let has_totem = enabled_skills(env).any(|(skill, _)| skill.has_flag("totem"));
    if !has_totem {
        return None;
    }
    let main = MainSkill::resolve(env)?;
    let limit = main.mod_db(env).sum(
        ModType::Base,
        &["ActiveTotemLimit", "ActiveBallistaLimit"],
        &main.config(),
    );
    Some((limit, configured_totems(env).unwrap_or(limit)))
}

/// The number of summoned totems that the config sets.
pub(super) fn configured_totems(env: &Env<'_>) -> Option<f64> {
    env.db
        .override_val(&["TotemsSummoned"], &EvalConfig::default())?
        .as_number()
}

/// Conditions that the main skill implies while in combat (`CalcPerform.lua:359-398`).
pub(super) fn recent_conditions(skill: &MainSkill<'_>) -> Vec<&'static str> {
    let has = |name: &str| skill.has_type(name);
    let flag = |name: &str| skill.has_flag(name);
    let (trap, mine, totem) = (flag("trap"), flag("mine"), flag("totem"));
    let (spell, attack, hit) = (flag("spell"), flag("attack"), flag("hit"));
    let ground = skill.is_ground_skill();
    let used = skill.trigger_support().is_none() && !ground;
    let conditions = [
        (used && attack, "AttackedRecently"),
        (used && !attack && spell, "CastSpellRecently"),
        (used && has("Movement"), "UsedMovementSkillRecently"),
        (
            used && skill.has_flag("minion") && !skill.has_flag("permanentMinion"),
            "UsedMinionSkillRecently",
        ),
        (used && has("Vaal"), "UsedVaalSkillRecently"),
        (used && has("Channel"), "Channelling"),
        (hit && !ground, "HitRecently"),
        (hit && !ground && spell, "HitSpellRecently"),
        (totem, "HaveTotem"),
        (totem, "SummonedTotemRecently"),
        (totem && hit, "TotemsHitRecently"),
        (totem && hit && spell, "TotemsSpellHitRecently"),
        (mine, "DetonatedMinesRecently"),
        (trap, "TriggeredTrapsRecently"),
    ];
    conditions
        .into_iter()
        .filter_map(|(applies, name)| applies.then_some(name))
        .collect()
}

fn proj_delta(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if db.flag(&["SingleProjectile"], cfg) {
        0.0
    } else {
        ((db.sum(ModType::Base, &["ProjectileCount"], cfg) - 1.0)
            * db.more(&["ProjectileCount"], cfg))
        .floor()
    }
}

/// `skillFlags.chaining`: chaining skills and projectile skills.
pub(super) fn is_chaining(skill: &MainSkill<'_>) -> bool {
    skill.has_flag("chaining")
}

/// Maximum chains of a chaining skill, or `None` when the skill cannot chain
/// (`CalcOffence.lua:1074`).
fn chain_max(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    if !is_chaining(skill) || db.flag(&["CannotChain", "NoAdditionalChains"], cfg) {
        return None;
    }
    let names: &[&str] = if skill.is_projectile() {
        &["ChainCountMax"]
    } else {
        &["ChainCountMax", "BeamChainCountMax"]
    };
    let mut chain_max = db.sum(ModType::Base, names, cfg);
    if db.flag(&["AdditionalProjectilesAddChainsInstead"], cfg) {
        chain_max += proj_delta(db, cfg);
    }
    Some(chain_max * db.more(&["ChainCountMax"], cfg))
}

/// Sets the chain and projectile outputs, and the chain stats that skill modifiers read.
pub(super) fn calc_projectiles_and_chains(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if is_chaining(skill) {
        calc_chaining(skill, db, cfg, out);
    }
    if skill.is_projectile() {
        calc_projectile(env, skill, db, cfg, out);
        let count = out.stat("ProjectileCount");
        db.state.set_stat("ProjectileCount", count);
        // Projectiles that fire one after the other all hit the same target.
        let sequential = db.flag(&["SequentialProjectiles"], cfg)
            && !db.flag(
                &[
                    "OneShotProj",
                    "NoAdditionalProjectiles",
                    "SingleProjectile",
                    "TriggeredBySnipe",
                ],
                cfg,
            );
        if sequential {
            let count = db.sum(ModType::Base, &["ProjectileCount"], cfg);
            set_skill_data(db, "dpsMultiplier", count);
        }
    }
}

fn calc_chaining(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let Some(chain_max) = chain_max(skill, db, cfg) else {
        out.text
            .insert("ChainMaxString".to_owned(), "Cannot chain".to_owned());
        return;
    };
    let chain = chain_max.min(db.sum(ModType::Base, &["ChainCount"], cfg));
    out.set("ChainMax", chain_max);
    out.set("ChainMaxString", chain_max);
    out.set("Chain", chain);
    out.set("ChainRemaining", (chain_max - chain).max(0.0));
}

fn calc_split(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if db.flag(&["CannotSplit"], cfg) || skill.has_type("ProjectileNumber") {
        return;
    }
    let split = [
        db.sum(ModType::Base, &["SplitCount"], cfg),
        env.enemy_db.sum(ModType::Base, &["SelfSplitCount"], cfg),
        if db.flag(&["AdditionalProjectilesAddSplitsInstead"], cfg) {
            proj_delta(db, cfg)
        } else {
            0.0
        },
        if db.flag(&["AdditionalChainsAddSplitsInstead"], cfg) {
            db.sum(ModType::Base, &["ChainCountMax"], cfg)
        } else {
            0.0
        },
    ]
    .into_iter()
    .sum::<f64>();
    out.set("SplitCount", split);
    out.set("SplitCountString", split);
}

fn calc_fork(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if db.flag(&["CannotFork"], cfg) {
        out.text
            .insert("ForkCountString".to_owned(), "Cannot fork".to_owned());
    } else if db.flag(&["ForkOnce"], cfg) {
        let cap = if db.flag(&["ForkTwice"], cfg) {
            2.0
        } else {
            1.0
        };
        let fork_max = db.sum(ModType::Base, &["ForkCountMax"], cfg).min(cap);
        let forked = fork_max.min(db.sum(ModType::Base, &["ForkedCount"], cfg));
        out.set("ForkCountMax", fork_max);
        out.set("ForkedCount", forked);
        out.set("ForkCountString", fork_max);
        out.set("ForkRemaining", (fork_max - forked).max(0.0));
    } else {
        out.text
            .insert("ForkCountString".to_owned(), "0".to_owned());
    }
}

fn calc_pierce(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if db.flag(&["CannotPierce"], cfg) {
        out.set("PierceCount", 0.0);
        out.text
            .insert("PierceCountString".to_owned(), "Cannot pierce".to_owned());
        return;
    }
    if db.flag(&["PierceAllTargets"], cfg)
        || env
            .enemy_db
            .flag(&["AlwaysPierceSelf"], &EvalConfig::default())
    {
        out.set("PierceCount", 100.0);
        out.text
            .insert("PierceCountString".to_owned(), "All targets".to_owned());
    } else {
        let pierce = db.sum(ModType::Base, &["PierceCount"], cfg);
        out.set("PierceCount", pierce);
        out.set("PierceCountString", pierce);
    }
    let pierced = out
        .stat("PierceCount")
        .min(db.sum(ModType::Base, &["PiercedCount"], cfg));
    out.set("PiercedCount", pierced);
}

fn calc_projectile(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let proj_count = if db.flag(&["NoAdditionalProjectiles", "SingleProjectile"], cfg) {
        1.0
    } else {
        let proj_min = db.sum(ModType::Base, &["ProjectileCountMinimum"], cfg);
        let proj_max = db
            .override_val(&["ProjectileCountMaximum"], cfg)
            .and_then(|v| v.as_number())
            .unwrap_or(f64::INFINITY);
        let proj = (db.sum(ModType::Base, &["ProjectileCount"], cfg)
            * db.more(&["ProjectileCount"], cfg))
        .floor();
        proj.min(proj_max).max(proj_min)
    };
    out.set("ProjectileCount", proj_count);
    if db.flag(&["AdditionalProjectilesAddBouncesInstead"], cfg) {
        let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
        let bounces = if db.flag(&["SingleProjectile"], cfg) {
            0.0
        } else {
            sum("ProjectileCount") + sum("BounceCount") - 1.0
        };
        let more = db.more(&["ProjectileCount"], cfg);
        out.set("BounceCount", (bounces * more).floor());
    }
    calc_split(env, skill, db, cfg, out);
    calc_fork(db, cfg, out);
    calc_pierce(env, db, cfg, out);
    out.set(
        "ProjectileSpeedMod",
        modifier(db, cfg, &["ProjectileSpeed"]),
    );
}

fn reservation_mod_for(db: &dyn ModStore, cfg: &EvalConfig, pool: &str, support_mult: f64) -> f64 {
    let res_mod = modifier(db, cfg, &[&format!("{pool}Reserved"), "Reserved"]);
    if support_mult <= 0.0 || res_mod <= 0.0 {
        return 0.0;
    }
    let eff = modifier(
        db,
        cfg,
        &[
            &format!("{pool}ReservationEfficiency"),
            "ReservationEfficiency",
        ],
    )
    .max(0.0);
    if eff > 0.0 {
        res_mod * support_mult / eff
    } else {
        0.0
    }
}

fn calc_aura_and_reservation(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if skill.has_type("Aura") {
        let on_self = !(skill_data_flag(db, cfg, "auraCannotAffectSelf")
            || skill.has_type("AuraAffectsEnemies"));
        let names: &[&str] = if on_self {
            &["AuraEffect", "SkillAuraEffectOnSelf"]
        } else {
            &["AuraEffect"]
        };
        out.set("AuraEffectMod", modifier(db, cfg, names));
    }
    if skill.has_type("HasReservation") && !skill.has_type("ReservationBecomesCost") {
        let support_mult = MainSkill::support_mana_multiplier(db, cfg);
        for pool in ["Life", "Mana"] {
            let val = reservation_mod_for(db, cfg, pool, support_mult);
            out.set(&format!("{pool}ReservedMod"), val);
        }
    }
}

pub(in crate::calc::offence) fn weapon_range_for(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> f64 {
    match skill.weapon.as_ref().and_then(|w| w.range) {
        Some(r) => {
            r + db.sum(ModType::Base, &["MeleeWeaponRange"], cfg)
                + 10.0 * db.sum(ModType::Base, &["MeleeWeaponRangeMetre"], cfg)
        }
        None => {
            6.0 + db.sum(ModType::Base, &["UnarmedRange"], cfg)
                + 10.0 * db.sum(ModType::Base, &["UnarmedRangeMetre"], cfg)
        }
    }
}

fn calculate_burst(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (average, average_hit, hit_chance): (f64, f64, f64),
    out: &mut Poe1CalcOutput,
) {
    let hits = out
        .stats
        .get("AverageBurstHits")
        .copied()
        .or_else(|| skill_data_num(db, cfg, "averageBurstHits"))
        .unwrap_or_else(|| {
            if skill.is_attack() {
                1.0
            } else {
                out.stat("Repeats")
            }
        });
    out.set("AverageBurstHits", hits);
    let penalty = if db.flag(&["HasSeals"], cfg)
        && skill.has_type("CanRapidFire")
        && !db.flag(&["NoRepeatBonuses"], cfg)
    {
        modifier(db, cfg, &["SealRepeatPenalty"])
    } else {
        1.0
    };
    let total = average * (1.0 + (hits - 1.0) * penalty);
    out.set("AverageBurstDamage", total);
    if let Some(b) = out.skill_breakdown() {
        let burst = Burst {
            average_hit,
            hit_chance,
            average_damage: average,
            hits,
            penalty,
            total,
        };
        crate::calc::breakdown::calcs::offence::damage::burst(b, &burst);
    }
    out.set_flag("ShowBurst", hits > 1.0);
}

fn set_minions_per_cast(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let count = value(db, cfg, "MinionPerCastCount").floor();
    let count = if count == 0.0 { 1.0 } else { count };
    out.set("SummonedMinionsPerCast", count);
}

/// Sets burst, warcry, projectile/range, aura/reservation, duration, and limit stats.
pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    last: (f64, f64, f64),
    out: &mut Poe1CalcOutput,
) {
    calculate_burst(skill, db, cfg, last, out);
    if skill.has_minion_kind(env) {
        set_minions_per_cast(db, cfg, out);
    }
    corpse::calculate(env, skill, db, cfg, out);
    out.set("ReservationDpsMultiplier", 1.0);
    out.set("ReservationDPS", 0.0);
    for key in ["LifeFlaskRecovery", "LifeFlaskCharges"] {
        if let Some(&val) = env.db.state.multipliers.get(key)
            && val > 0.0
        {
            out.set(key, val);
        }
    }
    if skill.is_melee() && skill.has_type("MeleeSingleTarget") {
        let mut range = 100.0_f64.min(weapon_range_for(skill, db, cfg));
        if let Some(off_skill) = skill.off_hand_pass(env) {
            let off_cfg = off_skill.config();
            range = range.min(weapon_range_for(&off_skill, db, &off_cfg));
        }
        let weapon_range = range + 2.0;
        out.set("WeaponRange", weapon_range);
        out.set("WeaponRangeMetre", weapon_range / 10.0);
        out.set(
            "StrikeTargets",
            1.0 + db.sum(ModType::Base, &["AdditionalStrikeTarget"], cfg),
        );
    }
    calc_aura_and_reservation(skill, db, cfg, out);
    if skill.has_type("Link") {
        out.set(
            "LinkEffectMod",
            modifier(db, cfg, &["LinkEffect", "BuffEffect"]),
        );
    }
    if skill.has_type("Buff") && skill.has_type("Herald") {
        let effect = modifier(db, cfg, &["BuffEffect", "BuffEffectOnSelf"]);
        out.set("HeraldBuffEffectMod", effect);
    }
    let impale_mod = modifier(db, cfg, &["ImpaleDuration"]).max(0.0);
    out.set("ImpaleDurationMod", impale_mod);
    let debuff_mult = super::timing::debuff_duration_mult(env, cfg);
    out.set(
        "ImpaleDuration",
        (8.0 * impale_mod * SERVER_TICK_RATE * debuff_mult).ceil() / SERVER_TICK_RATE,
    );
    let totem_mod = modifier(db, cfg, &["TotemDuration"]).max(0.0);
    out.set("TotemDurationMod", totem_mod);
    out.set(
        "TotemDuration",
        (db.sum(ModType::Base, &["TotemDuration"], cfg) * totem_mod * SERVER_TICK_RATE).ceil()
            / SERVER_TICK_RATE,
    );
    // Minions have no base limit.
    let base = if env.is_minion { 0.0 } else { 15.0 };
    for name in ["ActiveTrapLimit", "ActiveMineLimit"] {
        out.set(name, base + db.sum(ModType::Base, &[name], cfg));
    }
}
