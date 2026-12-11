//! Seals of the Unleash supports (`CalcOffence.lua:948-985`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::super::skill::MainSkill;
use super::dps_multiplier;
use super::triggers::sources::Candidate;
use crate::calc::modlib::{modifier, skill_data, skill_data_num};
use crate::calc::output::Poe1CalcOutput;

/// Supported spells cast this much faster when they release seals.
const RELEASE_SPEED: f64 = 1.1;

/// Seals that a spell gains.
struct Seals {
    /// Time to gain one seal.
    cooldown: f64,
    max: f64,
    /// Effect of the repeats on the DPS of the skill.
    mods: Vec<Mod>,
}

fn has_seals(skill: &MainSkill<'_>, db: &dyn ModStore) -> bool {
    skill.has_type("CanRapidFire") && db.flag(&["HasSeals"], &EvalConfig::default())
}

fn seals(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    action_speed: f64,
) -> Option<Seals> {
    let global = EvalConfig::default();
    if !has_seals(skill, db) || db.flag(&["NoRepeatBonuses"], &global) {
        return None;
    }
    let cooldown = db.sum(ModType::Base, &["SealGainFrequency"], cfg)
        / modifier(db, cfg, &["SealGainFrequency"]);
    let max = db.sum(ModType::Base, &["SealCount"], cfg);
    let penalty = modifier(db, cfg, &["SealRepeatPenalty"]);
    let cast_rate = RELEASE_SPEED * modifier(db, cfg, &["Speed"]) * action_speed
        / skill.skill.cast_time.unwrap_or(1.0);
    let number = |key: &str, value: f64| skill_data(key, ModValue::Number(value));
    let mods = if skill_data_num(db, cfg, "hitTimeOverride").is_some() {
        Vec::new()
    } else if db.flag(&["UseMaxUnleash"], &global) {
        let mut mods = max_seal_mods(db, max);
        mods.push(number("dpsMultiplier", 1.0 + max * penalty));
        mods.push(number("hitTimeOverride", (cooldown * max).max(cast_rate)));
        mods
    } else {
        let repeats = penalty / cooldown / cast_rate;
        vec![number("dpsMultiplier", 1.0 + repeats)]
    };
    Some(Seals {
        cooldown,
        max,
        mods,
    })
}

/// Modifiers of a spell that always releases the maximum number of seals.
fn max_seal_mods(db: &dyn ModStore, max: f64) -> Vec<Mod> {
    let global = EvalConfig::default();
    let mut mods = Vec::new();
    for (name, kind, target, factor) in [
        ("MaxSealCrit", ModType::Inc, "CritChance", 1.0),
        ("MaxSealDamage", ModType::More, "Damage", max),
    ] {
        for entry in db.tabulate(Some(kind), &[name], &global) {
            let mut m = entry.source_mod;
            target.clone_into(&mut m.name);
            if let ModValue::Number(value) = &mut m.value {
                *value *= factor;
            }
            mods.push(m);
        }
    }
    mods
}

/// Sets the seal outputs of a spell, and adds the effect of the repeats to its modifiers.
pub(super) fn calculate(
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let Some(seals) = seals(skill, db, cfg, out.stat("ActionSpeedMod")) else {
        return;
    };
    out.set("SealCooldown", seals.cooldown);
    out.set("SealMax", seals.max);
    out.set("AverageBurstHits", seals.max);
    out.set("TimeMaxSeals", seals.cooldown * seals.max);
    for m in seals.mods {
        db.add_mod(m);
    }
}

/// DPS multiplier of a spell with seals that triggers another skill. `None` for other skills.
pub(super) fn source_multiplier(candidate: &Candidate<'_>, action_speed: f64) -> Option<f64> {
    let Candidate { skill, db, cfg } = candidate;
    if !has_seals(skill, db) {
        return None;
    }
    let mut with_seals = ModDB::with_parent(db);
    for m in seals(skill, db, cfg, action_speed).map_or_default(|seals| seals.mods) {
        with_seals.add_mod(m);
    }
    Some(dps_multiplier(skill, &with_seals, cfg))
}
