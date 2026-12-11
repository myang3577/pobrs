//! Repeats, burst damage, and the `DPS` multiplier of a skill (`CalcOffence.lua:1129-1140` and
//! `4570-4576`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::hands::PassContext;
use super::mechanics::round_to;
use crate::calc::output::CalcOutput;

/// Skill types that stop a skill from repeating.
const NO_REPEAT_TYPES: [&str; 5] = [
    "Instant",
    "Channel",
    "Triggered",
    "Retaliation",
    "NonRepeatable",
];

/// Inputs of the burst calculation.
pub(super) struct BurstInput<'a> {
    pub db: &'a ModDB<'a>,
    pub cfg: &'a EvalConfig,
    pub types: &'a BTreeSet<String>,
    pub data: &'a BTreeMap<String, f64>,
    pub average_damage: f64,
    /// Cast time of the skill, in seconds.
    pub cast_time: Option<f64>,
}

/// `calcLib.mod`: increased and more modifiers of the stats combined.
fn lib_mod(db: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

/// True when the skill is sealed and its seals repeat the damage (`DamageSeal` upstream).
fn has_damage_seals(db: &dyn ModStore, cfg: &EvalConfig) -> bool {
    db.flag(&["HasSeals"], cfg)
        && db.flag(&["DamageSeal"], cfg)
        && !db.flag(&["NoRepeatBonuses"], cfg)
}

/// Maximum number of seals of a damage seal skill (`SealMax` upstream).
fn seal_max(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    db.sum(ModType::Base, &["SealCount"], cfg)
}

/// Seconds between two seals (`SealCooldown` upstream) of a skill with the given cast time.
fn seal_cooldown(db: &dyn ModStore, cfg: &EvalConfig, cast_time: f64) -> f64 {
    cast_time * db.sum(ModType::Base, &["SealGainFrequency"], cfg)
        / lib_mod(db, &["SealGainFrequency"], cfg)
        / 100.0
}

/// The `DPS` more multiplier in percent that the seals of a skill that the player casts as soon
/// as a seal exists give (`CalcOffence.lua:1311`). `None` when the skill has no damage seals.
pub(super) fn seal_dps_more(db: &dyn ModStore, cfg: &EvalConfig, cast_time: f64) -> Option<f64> {
    if !has_damage_seals(db, cfg) || cast_time <= 0.0 {
        return None;
    }
    let total_cast_speed = lib_mod(db, &["Speed"], cfg) / cast_time;
    let cooldown = seal_cooldown(db, cfg, cast_time);
    let penalty = lib_mod(db, &["SealRepeatPenalty"], cfg);
    let value = 1.0 / cooldown / (total_cast_speed * 1.1) * penalty * 100.0;
    Some((value * 100.0).round() / 100.0)
}

/// The `DPS` multiplier of a hand: skill data, `DPS` more modifiers, seals, grenades that
/// activate twice (`CalcOffence.lua:1281-1311`), and hazards that rearm (`:1785`).
pub(super) fn dps_multiplier(ctx: &PassContext<'_>, cfg: &EvalConfig) -> f64 {
    // Skills with a fixed hit time get no seal bonus (`CalcOffence.lua:1301`).
    let seal_more = ctx
        .main
        .skill
        .cast_time
        .filter(|_| !ctx.setup.data.contains_key("hitTimeOverride"))
        .and_then(|time| seal_dps_more(ctx.db, cfg, time))
        .map_or(1.0, |percent| 1.0 + percent / 100.0);
    // Grenades that activate twice deal their damage again (`CalcOffence.lua:1281`).
    let grenade_more = if ctx.setup.types.contains("Grenade") {
        1.0 + ctx
            .db
            .sum(ModType::Base, &["GrenadeActivateTwice"], cfg)
            .min(100.0)
            / 100.0
    } else {
        1.0
    };
    let rearm_more = if ctx.db.flag(&["CanCreateHazards"], cfg) {
        let chance = ctx.db.sum(ModType::Base, &["HazardRearmChance"], cfg);
        1.0 + chance.min(100.0) / 100.0
    } else {
        1.0
    };
    // Upstream adds these as `DPS` more modifiers, and `ModDB:More` rounds the product of all
    // the modifiers of a stat to two decimals.
    let extra_more = seal_more * grenade_more * rearm_more;
    let dps_more = ctx.db.more(&["DPS"], cfg);
    let dps_more = if (extra_more - 1.0).abs() < f64::EPSILON {
        dps_more
    } else {
        round_to(dps_more * extra_more, 2)
    };
    let data = |key: &str| ctx.setup.data.get(key).copied().unwrap_or(1.0);
    data("dpsMultiplier") * dps_more * data("triggerOverlaps")
}

/// Sets `SealCooldown`, `SealMax`, and `TimeMaxSeals` (`CalcOffence.lua:1291-1296`).
fn record_seals(input: &BurstInput, out: &mut CalcOutput) {
    let Some(cast_time) = input.cast_time.filter(|time| *time > 0.0) else {
        return;
    };
    if !input.db.flag(&["HasSeals"], input.cfg) || input.db.flag(&["NoRepeatBonuses"], input.cfg) {
        return;
    }
    let cooldown = seal_cooldown(input.db, input.cfg, cast_time);
    let max = seal_max(input.db, input.cfg);
    out.set("SealCooldown", cooldown);
    out.set("SealMax", max);
    out.set("TimeMaxSeals", cooldown * max);
}

/// Sets `Repeats`, `AverageBurstHits`, `AverageBurstDamage`, and `ShowBurst`.
pub(super) fn record(input: &BurstInput, out: &mut CalcOutput) {
    let can_repeat = !NO_REPEAT_TYPES.iter().any(|t| input.types.contains(*t))
        && !input.db.flag(&["CannotRepeat"], input.cfg)
        && (input.types.contains("Attack") || input.types.contains("Spell"));
    let count = if can_repeat {
        input.db.sum(ModType::Base, &["RepeatCount"], input.cfg)
    } else {
        0.0
    };
    let repeats = 1.0 + count;
    out.set("Repeats", repeats);
    if repeats > 1.0 {
        out.set("RepeatCount", repeats);
    }
    let seals = has_damage_seals(input.db, input.cfg);
    // Seals set the hits first, then `averageBurstHits` and `Repeats` overwrite them
    // (`CalcOffence.lua:1299`, `2701-2705`).
    let hits = match input.data.get("averageBurstHits") {
        Some(hits) => *hits,
        None if repeats > 1.0 => repeats,
        None if seals => seal_max(input.db, input.cfg),
        None => 1.0,
    };
    let penalty = if seals {
        lib_mod(input.db, &["SealRepeatPenalty"], input.cfg)
    } else {
        1.0
    };
    record_seals(input, out);
    out.set("AverageBurstHits", hits);
    out.set(
        "AverageBurstDamage",
        input.average_damage + input.average_damage * (hits - 1.0) * penalty,
    );
    out.set_flag("ShowBurst", hits > 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pob_core::mod_db::Mod;

    fn unleash_db() -> ModDB<'static> {
        let mut db = ModDB::new();
        db.add_list(&[
            Mod::flag("HasSeals"),
            Mod::flag("DamageSeal"),
            Mod::number("SealGainFrequency", ModType::Base, 200.0),
            Mod::number("SealGainFrequency", ModType::Inc, 45.0),
            Mod::number("SealCount", ModType::Base, 2.0),
            Mod::number("SealRepeatPenalty", ModType::More, -50.0),
            Mod::number("Speed", ModType::Inc, 100.0),
        ]);
        db
    }

    #[test]
    fn unleash_seals_scale_dps_and_burst_hits() {
        let db = unleash_db();
        let cfg = EvalConfig::default();
        // 1 / 0.9655s per seal / (2 / 0.7s * 1.1) * 0.5 * 100, rounded to two decimals.
        assert_eq!(seal_dps_more(&db, &cfg, 0.7), Some(16.48));
        let types = BTreeSet::new();
        let data = BTreeMap::new();
        let mut out = CalcOutput::default();
        record(
            &BurstInput {
                db: &db,
                cfg: &cfg,
                types: &types,
                data: &data,
                average_damage: 100.0,
                cast_time: Some(0.7),
            },
            &mut out,
        );
        assert_eq!(out.number("SealMax"), Some(2.0));
        assert_eq!(out.number("AverageBurstHits"), Some(2.0));
        assert_eq!(out.number("AverageBurstDamage"), Some(150.0));
        let time = out.number("TimeMaxSeals").unwrap_or_default();
        assert!((time - 2.0 * 0.7 * 2.0 / 1.45).abs() < 1e-9);
    }

    #[test]
    fn burst_hits_prefer_skill_data_then_repeats_then_seals() {
        let mut db = unleash_db();
        db.add_list(&[Mod::number("RepeatCount", ModType::Base, 3.0)]);
        let cfg = EvalConfig::default();
        let types = BTreeSet::from(["Spell".to_owned()]);
        let hits = |data: &BTreeMap<String, f64>| {
            let mut out = CalcOutput::default();
            record(
                &BurstInput {
                    db: &db,
                    cfg: &cfg,
                    types: &types,
                    data,
                    average_damage: 100.0,
                    cast_time: Some(0.7),
                },
                &mut out,
            );
            out.number("AverageBurstHits")
        };
        assert_eq!(hits(&BTreeMap::new()), Some(4.0));
        assert_eq!(
            hits(&BTreeMap::from([("averageBurstHits".to_owned(), 7.0)])),
            Some(7.0)
        );
    }

    #[test]
    fn skills_without_damage_seals_get_no_seal_bonus() {
        let db = ModDB::new();
        assert_eq!(seal_dps_more(&db, &EvalConfig::default(), 0.7), None);
    }
}
