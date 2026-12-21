//! Warcries: cast time, buff effect, and the attacks that they exert
//! (`CalcOffence.lua:311-320,1226-1245,2646-2920`).

use pob_core::breakdown::warcry::{self as breakdown, CryUptime};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use super::super::skill::MainSkill;
use super::super::skill_misc::{enabled_skills_where, stored_cooldown_uses};
use super::duration::raw_duration;
use super::{area, calc_cooldown};
use crate::calc::breakdown::calcs::offense::skill_stats;
use crate::calc::modlib::{modifier, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Skills of these types are never exerted.
const NOT_EXERTABLE: [&str; 6] = [
    "NeverExertable",
    "Triggered",
    "Channel",
    "OtherThingUsesSkill",
    "Retaliation",
    "SummonsTotem",
];

/// Maximum number of nearby allies that Rallying Cry counts.
const MAX_RALLYING_ALLIES: f64 = 5.0;

/// A warcry that exerts attacks, and the prefixes of its outputs.
struct Cry {
    name: &'static str,
    /// Prefix of the duration, cooldown, and cast time.
    timing: &'static str,
    /// Prefix of the number of exerted attacks.
    count: &'static str,
    /// Prefix of the uptime.
    uptime: &'static str,
    /// Prefix of the number of exerts that the warcry buff gives.
    exerts: &'static str,
    /// Skill type that the warcry exerts.
    exerts_type: &'static str,
    /// Whether the timing is calculated for every skill.
    always_timed: bool,
    /// Whether the warcry opens the offensive warcry section.
    offensive: bool,
}

const fn cry(name: &'static str, prefix: &'static str, exerts_type: &'static str) -> Cry {
    Cry {
        name,
        timing: prefix,
        count: prefix,
        uptime: prefix,
        exerts: prefix,
        exerts_type,
        always_timed: false,
        offensive: true,
    }
}

const CRIES: [Cry; 6] = [
    Cry {
        offensive: false,
        ..cry("Ancestral Cry", "Ancestral", "MeleeSingleTarget")
    },
    Cry {
        always_timed: true,
        offensive: false,
        ..cry("Infernal Cry", "Infernal", "Melee")
    },
    cry("Intimidating Cry", "Intimidating", "Melee"),
    cry("Rallying Cry", "Rallying", "Melee"),
    cry("Seismic Cry", "Seismic", "Slam"),
    Cry {
        timing: "BattleMage",
        count: "BattleCry",
        uptime: "Battlemage",
        always_timed: true,
        offensive: false,
        ..cry("Battlemage's Cry", "Battlemage", "Melee")
    },
];

/// Time that one use of a warcry takes (`calcWarcryCastTime`).
pub(in super::super) fn cast_time(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    action_speed: f64,
    tick_rate: f64,
) -> f64 {
    if db.flag(&["InstantWarcry"], cfg)
        || skill_data_num(db, cfg, "triggeredByAutoexertion").is_some()
    {
        return 0.0;
    }
    let base = 1.0 / db.sum(ModType::Base, &["WarcryCastTime"], cfg);
    let speed = base * modifier(db, cfg, &["WarcrySpeed"]) * action_speed;
    1.0 / speed.min(tick_rate)
}

/// Sets the outputs of a warcry that is the main skill.
pub(super) fn record(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if !skill.has_type("Warcry") {
        return;
    }
    let cooldown = super::raw_cooldown(skill, db, cfg).unwrap_or(0.0);
    let uptime = if max_hit(&env.db) || cooldown <= 0.0 {
        1.0
    } else {
        (raw_duration(env, db, cfg) / cooldown).min(1.0)
    };
    let effect = modifier(db, cfg, &["WarcryEffect", "BuffEffect"]);
    out.set("WarcryEffectMod", effect * uptime);
    if let Some(b) = out.skill_breakdown() {
        let max = max_hit(&env.db);
        skill_stats::warcry_effect(b, effect, (uptime, max), effect * uptime);
    }
    out.set(
        "WarcryCastTime",
        cast_time(
            db,
            cfg,
            out.stat("ActionSpeedMod"),
            env.constants.misc.server_tick_rate,
        ),
    );
}

/// Whether warcries can exert the skill.
pub(in super::super) fn exertable(skill: &MainSkill<'_>) -> bool {
    !NOT_EXERTABLE.iter().any(|name| skill.has_type(name))
}

/// Whether the build assumes that every attack is exerted.
pub(in super::super) fn max_hit(db: &dyn ModStore) -> bool {
    db.flag(&["Condition:WarcryMaxHit"], &EvalConfig::default())
}

/// Modifiers of the attacks that the warcries of the player exert: `Num*Exerts` and
/// `Multiplier:ExertingWarcryCount` (`CalcPerform.lua:2465-2475`).
pub(in crate::calc) fn exert_mods(env: &Env<'_>) -> Vec<Mod> {
    let mut mods = Vec::new();
    let Some(main) = MainSkill::resolve(env) else {
        return mods;
    };
    let main_cfg = main.config();
    let global = EvalConfig::default();
    let mut counted = Vec::new();
    let is_warcry = |skill: &SkillDef| skill.skill_types.iter().any(|name| name == "Warcry");
    for (skill, _) in enabled_skills_where(env, is_warcry) {
        let name = skill
            .skill
            .name
            .replace(" Cry", "")
            .replace("'s", "")
            .replace(' ', "");
        let db = skill.mod_db(env);
        let base = db.sum(
            ModType::Base,
            &[&format!("{name}ExertedAttacks")],
            &main_cfg,
        );
        if base <= 0.0 {
            continue;
        }
        let extra = db.sum(ModType::Base, &["ExtraExertedAttacks"], &global);
        let exerts = ((base + extra) * db.more(&["ExtraExertedAttacks"], &global)).floor();
        let source = &skill.skill.name;
        mods.push(
            Mod::number(&format!("Num{name}Exerts"), ModType::Base, exerts).with_source(source),
        );
        if !counted.contains(&name) {
            mods.push(
                Mod::number("Multiplier:ExertingWarcryCount", ModType::Base, 1.0)
                    .with_source(source),
            );
            counted.push(name);
        }
    }
    mods
}

/// What the exert calculation of one attack reads.
struct Exerted<'e, 'a> {
    env: &'e Env<'a>,
    skill: &'e MainSkill<'a>,
    cfg: &'e EvalConfig,
    /// Uses per second of the attack.
    speed: f64,
    action_speed: f64,
}

impl Exerted<'_, '_> {
    /// Sets the timing of a warcry and, when it exerts the attack, its uptime. Returns the uptime.
    fn record_cry(
        &self,
        cry: &Cry,
        warcry: &MainSkill<'_>,
        out: &mut Poe1CalcOutput,
    ) -> Option<f64> {
        let db = warcry.mod_db(self.env);
        let cfg = warcry.config();
        let tick_rate = self.env.constants.misc.server_tick_rate;
        let cooldown = calc_cooldown(warcry, &db, &cfg, tick_rate).unwrap_or(0.0);
        let cast_time = cast_time(&db, &cfg, self.action_speed, tick_rate);
        let timing = cry.timing;
        out.set(
            &format!("{timing}CryDuration"),
            raw_duration(self.env, &db, &cfg),
        );
        out.set(&format!("{timing}CryCooldown"), cooldown);
        out.set(&format!("{timing}CryCastTime"), cast_time);
        out.set_flag(&format!("{timing}CryCalculated"), true);
        if cry.offensive {
            out.set_flag("CreateWarcryOffensiveCalcSection", true);
        }
        if !self.skill.has_type(cry.exerts_type) {
            return None;
        }
        let count = self.env.db.sum(
            ModType::Base,
            &[&format!("Num{}Exerts", cry.exerts)],
            &EvalConfig::default(),
        );
        out.set(&format!("{}ExertsCount", cry.count), count);
        let ratio = ((count / self.speed) / (cooldown + cast_time)).min(1.0) * 100.0;
        let uses = stored_cooldown_uses(warcry, &db, &cfg);
        let uptime = (ratio * uses).min(100.0);
        out.set(&format!("{}UpTimeRatio", cry.uptime), uptime);
        if let Some(b) = out.skill_breakdown() {
            let values = CryUptime {
                count: breakdown::exerts_line(count),
                speed: self.speed,
                cooldown,
                cast_time,
                stored_uses: Some(uses),
                cast: "casttime",
                uptime,
            };
            breakdown::cry_uptime(b, &format!("{}UpTimeRatio", cry.uptime), &values);
        }
        out.set(
            "GlobalWarcryUptimeRatio",
            out.stat("GlobalWarcryUptimeRatio") + uptime,
        );
        Some(uptime)
    }

    /// Sets the hit effect outputs of a warcry that multiplies the damage by `1 + damage`.
    fn record_hit_effect(prefix: &str, damage: f64, uptime: f64, out: &mut Poe1CalcOutput) {
        let (average, max) = (1.0 + damage * uptime / 100.0, 1.0 + damage);
        out.set(&format!("{prefix}AvgDmg"), damage);
        out.set(&format!("{prefix}HitEffect"), average);
        out.set(&format!("{prefix}MaxHitEffect"), max);
        if let Some(b) = out.skill_breakdown() {
            breakdown::hit_effect(b, prefix, damage, uptime, average);
        }
        scale(out, "TheoreticalOffensiveWarcryEffect", average);
        scale(out, "TheoreticalMaxOffensiveWarcryEffect", max);
        if prefix == "Rallying" {
            scale(out, "OffensiveWarcryEffect", average);
            scale(out, "MaxOffensiveWarcryEffect", max);
        }
    }

    /// Chance to not deal double damage, as the bonus of an attack that always deals it.
    fn intimidating_damage(&self, db: &dyn ModStore) -> f64 {
        let chance = db.sum(ModType::Base, &["DoubleDamageChance"], self.cfg)
            + self
                .env
                .enemy_db
                .sum(ModType::Base, &["SelfDoubleDamageChance"], self.cfg)
            + self
                .env
                .db
                .sum(ModType::Base, &["ExertDoubleDamageChance"], self.cfg);
        2.0 * (1.0 - chance.min(100.0) / 100.0)
    }

    /// Damage bonus of the allies near an attack that Rallying Cry exerts, the bonus per ally, and
    /// the allies that count.
    fn rallying_damage(&self, warcry: &MainSkill<'_>) -> (f64, f64, f64) {
        let db = warcry.mod_db(self.env);
        let allies = self
            .env
            .db
            .get_multiplier("NearbyAlly", self.cfg)
            .min(MAX_RALLYING_ALLIES);
        if db.flag(&["CannotShareWarcryBuffs"], &EvalConfig::default()) {
            return (0.0, 0.0, allies);
        }
        let per_ally = db.sum(
            ModType::Base,
            &["RallyingCryExertDamageBonus"],
            &self.skill.config(),
        );
        (allies * per_ally / 100.0, per_ally / 100.0, allies)
    }

    /// Area modifier of an attack that Seismic Cry exerts.
    fn seismic_area(&self, warcry: &MainSkill<'_>, uptime: f64) -> Mod {
        let more = warcry.mod_db(self.env).sum(
            ModType::Base,
            &["SeismicAoEMoreMultiplier"],
            &self.skill.config(),
        );
        let more = if max_hit(&self.env.db) {
            more
        } else {
            (more / 100.0 * uptime).floor()
        };
        Mod::number("AreaOfEffect", ModType::More, more).with_source("Seismic Exert AoE")
    }
}

pub(super) fn scale(out: &mut Poe1CalcOutput, name: &str, factor: f64) {
    out.set(name, out.stat(name) * factor);
}

/// Damage modifiers of exerted attacks, scaled by the part of the attacks that is exerted.
fn exerted_damage(
    env: &Env<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Vec<Mod> {
    let uptime = CRIES
        .iter()
        .map(|cry| out.stat(&format!("{}UpTimeRatio", cry.uptime)))
        .fold(0.0, f64::max);
    out.set("ExertedAttackUptimeRatio", uptime);
    let cries: Vec<(&str, f64)> = CRIES
        .iter()
        .filter_map(|cry| {
            let value = out.stats.get(&format!("{}UpTimeRatio", cry.uptime))?;
            Some((cry.uptime, *value))
        })
        .collect();
    if env.mode.buffs()
        && let Some(b) = out.skill_breakdown()
    {
        breakdown::exerted_uptime(b, &cries, uptime);
    }
    if uptime <= 0.0 {
        return Vec::new();
    }
    let count = env.db.sum(
        ModType::Base,
        &["Multiplier:ExertingWarcryCount"],
        &EvalConfig::default(),
    );
    let (attack_share, warcry_share) = if max_hit(db) {
        (1.0, count)
    } else {
        (uptime / 100.0, out.stat("GlobalWarcryUptimeRatio") / 100.0)
    };
    // Upstream adds the percentages of "more" modifiers (`skillModList:Sum("MORE", ...)`).
    let more = |name: &str| db.sum(ModType::More, &[name], cfg);
    let damage = |kind: ModType, value: f64| {
        Mod::number("Damage", kind, value).with_source("Exerted Attacks")
    };
    let mods = vec![
        damage(
            ModType::Inc,
            db.sum(ModType::Inc, &["ExertIncrease"], cfg) * attack_share,
        ),
        damage(ModType::More, more("ExertIncrease") * attack_share),
        damage(ModType::More, more("ExertAttackIncrease") * attack_share)
            .with_flags(ModFlags::ATTACK),
        damage(
            ModType::More,
            more("OverexertionExertAverageIncrease") * warcry_share,
        ),
        damage(
            ModType::More,
            more("EchoesExertAverageIncrease") * warcry_share,
        ),
    ];
    let average = modifier(db, cfg, &["ExertIncrease"])
        * modifier(
            db,
            cfg,
            &[
                "ExertAttackIncrease",
                "OverexertionExertAverageIncrease",
                "EchoesExertAverageIncrease",
            ],
        );
    out.set("ExertedAttackAvgDmg", average);
    out.set("ExertedAttackHitEffect", average * uptime / 100.0);
    out.set("ExertedAttackMaxHitEffect", average);
    if let Some(b) = out.skill_breakdown() {
        breakdown::exerted_hit_effect(b, average, uptime, average * uptime / 100.0);
    }
    out.set_flag("ExertedAttackUptimeRatioCalculated", true);
    mods
}

/// Sets the effects of exerted attacks to those of a pass without a warcry. Upstream keeps the
/// effects of the last pass, which is the off hand pass of a dual wielded attack.
pub(in super::super) fn reset_effects(out: &mut Poe1CalcOutput) {
    for name in [
        "AilmentWarcryEffect",
        "OffensiveWarcryEffect",
        "MaxOffensiveWarcryEffect",
        "TheoreticalOffensiveWarcryEffect",
        "TheoreticalMaxOffensiveWarcryEffect",
        "RallyingHitEffect",
    ] {
        out.set(name, 1.0);
    }
    out.set("GlobalWarcryUptimeRatio", 0.0);
}

/// Applies the warcries that exert the skill, and Fist of War. `speed` is the number of uses per
/// second with both hands. Returns the modifiers that the skill gets.
pub(in super::super) fn exert<'a>(
    env: &Env<'a>,
    skill: &MainSkill<'a>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    speed: f64,
    out: &mut Poe1CalcOutput,
) -> Vec<Mod> {
    reset_effects(out);
    out.set("ExertedAttackUptimeRatio", 0.0);
    let mut mods = Vec::new();
    if env.mode.buffs() && exertable(skill) {
        let exerted = Exerted {
            env,
            skill,
            cfg,
            speed,
            action_speed: out.stat("ActionSpeedMod"),
        };
        mods = exert_with_cries(&exerted, db, out);
    }
    let boosts_area = !mods.is_empty();
    for m in &mods {
        db.add_mod(m.clone());
    }
    if let Some(boost) = super::fist_of_war::boost(skill, db, cfg, speed, out) {
        db.add_mod(boost.clone());
        mods.push(boost);
    }
    if boosts_area || !mods.is_empty() {
        area::calculate(env, skill, db, cfg, out);
    }
    let damage = exerted_damage_mods(env, skill, db, cfg, out);
    for m in &damage {
        db.add_mod(m.clone());
    }
    mods.extend(damage);
    mods
}

fn exerted_damage_mods(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Vec<Mod> {
    if !exertable(skill) {
        return Vec::new();
    }
    let effect = if max_hit(db) {
        "MaxOffensiveWarcryEffect"
    } else {
        "OffensiveWarcryEffect"
    };
    out.set("AilmentWarcryEffect", out.stat(effect));
    exerted_damage(env, db, cfg, out)
}

fn find_cry(skill: &SkillDef) -> Option<&'static Cry> {
    CRIES.iter().find(|cry| cry.name == skill.name)
}

/// Returns the area modifiers of the warcries that exert the skill.
fn exert_with_cries(
    exerted: &Exerted<'_, '_>,
    db: &ModDB<'_>,
    out: &mut Poe1CalcOutput,
) -> Vec<Mod> {
    let mut mods = Vec::new();
    let warcries = enabled_skills_where(exerted.env, |skill| find_cry(skill).is_some());
    for (warcry, _) in warcries {
        let Some(cry) = find_cry(warcry.skill) else {
            continue;
        };
        let calculated = out
            .flags
            .contains_key(&format!("{}CryCalculated", cry.timing));
        if calculated || !(cry.always_timed || exerted.skill.has_type(cry.exerts_type)) {
            continue;
        }
        let Some(uptime) = exerted.record_cry(cry, &warcry, out) else {
            continue;
        };
        match cry.uptime {
            "Intimidating" => {
                let damage = exerted.intimidating_damage(db);
                if let Some(b) = out.skill_breakdown() {
                    breakdown::intimidating_damage(b, damage / 2.0 * 100.0, damage);
                }
                Exerted::record_hit_effect("Intimidating", damage, uptime, out);
            }
            "Rallying" => {
                let (damage, per_ally, allies) = exerted.rallying_damage(&warcry);
                if let Some(b) = out.skill_breakdown() {
                    breakdown::rallying_damage(b, per_ally, allies, damage);
                }
                Exerted::record_hit_effect("Rallying", damage, uptime, out);
            }
            "Seismic" => mods.push(exerted.seismic_area(&warcry, uptime)),
            _ => {}
        }
    }
    mods
}

/// Damage multipliers of hits from the warcries that exert them and from Fist of War, and whether
/// they are the maximum effects.
pub(in super::super) fn hit_effects(db: &dyn ModStore, out: &Poe1CalcOutput) -> (f64, f64, bool) {
    let max = max_hit(db);
    let (warcry, fist) = if max {
        ("MaxOffensiveWarcryEffect", "MaxFistOfWarDamageEffect")
    } else {
        ("OffensiveWarcryEffect", "AvgFistOfWarDamageEffect")
    };
    (effect(out, warcry), effect(out, fist), max)
}

/// Damage multiplier of ailments from hits that warcries exert and Fist of War boosts.
pub(in super::super) fn ailment_multiplier(db: &dyn ModStore, out: &Poe1CalcOutput) -> f64 {
    ailment_warcry_effect(out) * fist_of_war_effect(db, out)
}

/// `AilmentWarcryEffect`: the effect of the exerting warcries on ailments.
pub(in super::super) fn ailment_warcry_effect(out: &Poe1CalcOutput) -> f64 {
    effect(out, "AilmentWarcryEffect")
}

/// `FistOfWarDamageEffect`: the average or the maximum effect of Fist of War.
pub(in super::super) fn fist_of_war_effect(db: &dyn ModStore, out: &Poe1CalcOutput) -> f64 {
    let fist = if max_hit(db) {
        "MaxFistOfWarDamageEffect"
    } else {
        "AvgFistOfWarDamageEffect"
    };
    effect(out, fist)
}

fn effect(out: &Poe1CalcOutput, name: &str) -> f64 {
    out.stats.get(name).copied().unwrap_or(1.0)
}
