//! Skill outputs without a hit calculation: burst, warcry, impale and totem durations,
//! projectile/chain/pierce/fork/split counts, melee range, aura/reservation mods, and limits.
//! Also Mirage Archer copies of the main skill, minions of summoning skills, and the `FullDPS`
//! sum of skill groups.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use super::SERVER_TICK_RATE;
use super::skill::MainSkill;
use super::skill_funcs::attached_brands;
use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::ne;

use crate::calc::breakdown::calcs::offence::damage::Burst;
use crate::calc::breakdown::calcs::offence::skill_stats;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num, value};
use crate::calc::offence::skill::groups::skill_groups;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

pub(super) mod corpse;
pub(super) mod full_dps;
pub(super) mod mirage;
mod pacts;
mod projectiles;
pub(super) mod self_hit;
pub(super) mod skill_state;

pub(super) use pacts::apply_pacts;
pub(super) use projectiles::{calc_projectiles_and_chains, is_chaining};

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
        if let Some(b) = out.skill_breakdown() {
            skill_stats::set_mod(b, "AuraEffectMod", (db, cfg), names);
        }
    }
    if skill.has_type("HasReservation") && !skill.has_type("ReservationBecomesCost") {
        let support_mult = MainSkill::support_mana_multiplier(db, cfg);
        for pool in ["Life", "Mana"] {
            let val = reservation_mod_for(db, cfg, pool, support_mult);
            out.set(&format!("{pool}ReservedMod"), val);
            if let Some(b) = out.skill_breakdown() {
                reserved_mod_breakdown(b, (db, cfg), pool, val);
            }
        }
    }
}

/// `breakdown[pool.."ReservedMod"]` (`CalcOffence.lua:1204-1217`).
fn reserved_mod_breakdown(
    b: &mut Breakdowns,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    pool: &str,
    total: f64,
) {
    let reserved = format!("{pool}Reserved");
    let names = [reserved.as_str(), "Reserved", "SupportManaMultiplier"];
    let efficiency = format!("{pool}ReservationEfficiency");
    let mods = (
        db.sum(ModType::Inc, &names, cfg),
        db.more(&names, cfg),
        modifier(db, cfg, &[&efficiency, "ReservationEfficiency"]),
    );
    skill_stats::reserved_mod(b, pool, mods, total);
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

/// Base duration of impales in seconds (`impaled_debuff_base_duration_ms`).
const IMPALE_DURATION: f64 = 8.0;

/// Effect modifiers of links and heralds.
fn calc_effect_mods(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    out: &mut Poe1CalcOutput,
) {
    if skill.has_type("Link") {
        let names = ["LinkEffect", "BuffEffect"];
        out.set("LinkEffectMod", modifier(db, cfg, &names));
        if let Some(b) = out.skill_breakdown() {
            skill_stats::set_mod(b, "LinkEffectMod", (db, cfg), &names);
        }
    }
    if skill.has_type("Buff") && skill.has_type("Herald") {
        let names = ["BuffEffect", "BuffEffectOnSelf"];
        out.set("HeraldBuffEffectMod", modifier(db, cfg, &names));
        // Upstream shows the modifiers of the player (`CalcOffence.lua:1256`).
        if let Some(b) = out.skill_breakdown() {
            skill_stats::set_mod(b, "HeraldBuffEffectMod", (&env.db, cfg), &names);
        }
    }
}

/// `breakdown.ImpaleDuration`, `breakdown.TotemDuration`, and their modifiers
/// (`CalcOffence.lua:1631-1662`).
fn duration_breakdowns(
    b: &mut Breakdowns,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    (impale_mod, debuff, impale): (f64, f64, f64),
    (totem_base, totem_mod, totem): (f64, f64, f64),
) {
    skill_stats::set_mod(b, "TotemDurationMod", (db, cfg), &["TotemDuration"]);
    let totem = skill_stats::Duration {
        base: totem_base,
        modifier: ne(totem_mod, 1.0).then_some(totem_mod),
        debuff: None,
        debuff_first: false,
        total: totem,
    };
    skill_stats::duration(b, "TotemDuration", &totem);
    skill_stats::set_mod(b, "ImpaleDurationMod", (db, cfg), &["ImpaleDuration"]);
    let impale = skill_stats::Duration {
        base: IMPALE_DURATION,
        modifier: ne(impale_mod, 1.0).then_some(impale_mod),
        debuff: Some(debuff),
        debuff_first: true,
        total: impale,
    };
    skill_stats::duration(b, "ImpaleDuration", &impale);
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
        if let Some(b) = out.skill_breakdown() {
            skill_stats::radius_only(b, "WeaponRange", weapon_range);
        }
        out.set(
            "StrikeTargets",
            1.0 + db.sum(ModType::Base, &["AdditionalStrikeTarget"], cfg),
        );
    }
    calc_aura_and_reservation(skill, db, cfg, out);
    calc_effect_mods(env, skill, (db, cfg), out);
    let impale_mod = modifier(db, cfg, &["ImpaleDuration"]).max(0.0);
    out.set("ImpaleDurationMod", impale_mod);
    let debuff_mult = super::timing::debuff_duration_mult(env, cfg);
    let impale =
        (IMPALE_DURATION * impale_mod * SERVER_TICK_RATE * debuff_mult).ceil() / SERVER_TICK_RATE;
    out.set("ImpaleDuration", impale);
    let totem_mod = modifier(db, cfg, &["TotemDuration"]).max(0.0);
    out.set("TotemDurationMod", totem_mod);
    let totem_base = db.sum(ModType::Base, &["TotemDuration"], cfg);
    let totem = (totem_base * totem_mod * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE;
    out.set("TotemDuration", totem);
    if let Some(b) = out.skill_breakdown() {
        let impale = (impale_mod, debuff_mult, impale);
        duration_breakdowns(b, (db, cfg), impale, (totem_base, totem_mod, totem));
    }
    // Minions have no base limit.
    let base = if env.is_minion { 0.0 } else { 15.0 };
    for name in ["ActiveTrapLimit", "ActiveMineLimit"] {
        out.set(name, base + db.sum(ModType::Base, &[name], cfg));
    }
}
