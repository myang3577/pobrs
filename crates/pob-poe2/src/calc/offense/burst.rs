//! Repeats, burst damage, and the `DPS` multiplier of a skill (`CalcOffence.lua:1129-1140` and
//! `4570-4576`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::hands::PassContext;
use super::mechanics::round_to;
use crate::calc::breakdown::calcs::offense::combine;
use crate::calc::output::CalcOutput;
use crate::calc::skill::SkillSetup;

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
    /// Whether the skill attacks with both weapons while dual wielding
    /// (`skillFlags.bothWeaponAttack`).
    pub both_weapon_attack: bool,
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

/// Multiplier of the damage of a repeat of a sealed skill (`repeatPenalty`).
pub(in crate::calc) fn repeat_penalty(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if has_damage_seals(db, cfg) {
        lib_mod(db, &["SealRepeatPenalty"], cfg)
    } else {
        1.0
    }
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

/// Times that the skill repeats for each use, with the first time (`output.Repeats`).
pub(in crate::calc) fn repeats(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
) -> f64 {
    let can_repeat = !NO_REPEAT_TYPES.iter().any(|t| types.contains(*t))
        && !db.flag(&["CannotRepeat"], cfg)
        && (types.contains("Attack") || types.contains("Spell"));
    if can_repeat {
        1.0 + db.sum(ModType::Base, &["RepeatCount"], cfg)
    } else {
        1.0
    }
}

/// Applies the modifiers of repeats in the `repeatMode` of the config
/// (`CalcOffence.lua:1285-1332` and `:3312`).
pub(super) fn apply_repeats(
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
    mode: Option<&str>,
) {
    let repeats = repeats(db, cfg, types);
    let mode = mode.unwrap_or("AVERAGE");
    let only_final = db.flag(&["OnlyFinalRepeat"], cfg);
    let (later, last) = if mode == "AVERAGE" {
        ((repeats - 1.0) / repeats, 1.0 / repeats)
    } else {
        (1.0, 1.0)
    };
    let last_damage = if only_final { 1.0 } else { last };
    let mut added = Vec::new();
    if repeats > 1.0 && mode != "NONE" {
        let (area, increased) = ("AreaOfEffect", ModType::Inc);
        added.extend(renamed_mods(
            db,
            cfg,
            increased,
            ("RepeatAreaOfEffect", area),
            later,
        ));
        added.extend(renamed_mods(
            db,
            cfg,
            increased,
            ("RepeatFinalAreaOfEffect", area),
            last,
        ));
        let damage = ("RepeatFinalDamage", "Damage");
        added.extend(renamed_mods(db, cfg, ModType::More, damage, last_damage));
    }
    if mode == "FINAL" || only_final {
        added.push(Mod::number("DPS", ModType::More, -100.0 / repeats));
    }
    db.add_list(&added);
}

/// The modifiers `from` as modifiers `to`, with a `share` of their value.
fn renamed_mods(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    mod_type: ModType,
    (from, to): (&str, &str),
    share: f64,
) -> Vec<Mod> {
    let rows = db.tabulate(Some(mod_type), &[from], cfg);
    let renamed = rows.into_iter().map(|row| {
        let mut modifier = row.source_mod;
        if let ModValue::Number(value) = &mut modifier.value {
            *value *= share;
        }
        to.clone_into(&mut modifier.name);
        modifier
    });
    renamed.collect()
}

/// Applies the bonuses of the seals of a sealed skill (`CalcOffence.lua:1437-1470`). The `DPS`
/// multiplier of a skill that the player casts as soon as a seal exists is in
/// [`dps_multiplier`].
pub(super) fn apply_seals(
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    cast_time: Option<f64>,
    data: &mut BTreeMap<String, f64>,
) {
    let Some(cast_time) = cast_time.filter(|time| *time > 0.0) else {
        return;
    };
    if !db.flag(&["HasSeals"], cfg) || db.flag(&["NoRepeatBonuses"], cfg) {
        return;
    }
    let total_cast_speed = lib_mod(db, &["Speed"], cfg) / cast_time;
    let cooldown = seal_cooldown(db, cfg, cast_time);
    let max = seal_max(db, cfg);
    let repeat = lib_mod(db, &["SealRepeatPenalty"], cfg);
    let max_seals = db.flag(&["UseMaxUnleash"], cfg);
    let mut mods = Vec::new();
    let damage_seals = db.flag(&["DamageSeal"], cfg) && !data.contains_key("hitTimeOverride");
    if damage_seals && max_seals {
        let crit = db.sum(ModType::Inc, &["MaxSealCrit"], &EvalConfig::default());
        mods.push(Mod::number("CritChance", ModType::Inc, crit));
        mods.push(Mod::number("DPS", ModType::More, max * repeat * 100.0));
    }
    let area_seals = db.flag(&["AreaSeal"], cfg);
    if area_seals {
        let per_seal = (repeat - 1.0) * 100.0;
        let area = if max_seals {
            max * per_seal
        } else {
            round_to(per_seal / cooldown / total_cast_speed, 2)
        };
        mods.push(Mod::number("AreaOfEffect", ModType::Inc, area));
    }
    if max_seals && (damage_seals || area_seals) {
        let time = (cooldown * max).max(total_cast_speed * 1.1);
        data.insert("hitTimeOverride".to_owned(), time);
    }
    db.add_list(&mods);
}

/// Surpassing aftershock chance allows more than one additional hit per use.
pub(super) fn aftershock_chance(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    setup: &SkillSetup,
) -> Option<f64> {
    let blocked = setup
        .data
        .get("cannotCauseAftershock")
        .is_some_and(|&value| value != 0.0);
    (setup.types.contains("Slam") && !blocked)
        .then(|| db.sum(ModType::Base, &["AftershockChance"], cfg))
}

/// The `DPS` multiplier of a hand: skill data, `DPS` more modifiers, seals, grenades that
/// activate twice (`CalcOffence.lua:1281-1311`), and hazards that rearm (`:1785`).
pub(super) fn dps_multiplier(ctx: &PassContext<'_>, cfg: &EvalConfig) -> f64 {
    // Skills with a fixed hit time get no seal bonus (`CalcOffence.lua:1301`). Minions get none.
    let seal_more = ctx
        .main
        .skill
        .cast_time
        .filter(|_| !ctx.env.is_minion && !ctx.setup.data.contains_key("hitTimeOverride"))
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
        1.0 + chance / 100.0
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
    let aftershock = 1.0 + aftershock_chance(ctx.db, cfg, ctx.setup).unwrap_or(0.0) / 100.0;
    data("dpsMultiplier") * dps_more * data("triggerOverlaps") * aftershock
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
    if let Some(b) = out.breakdown() {
        let (db, cfg) = (input.db, input.cfg);
        let seal = combine::SealGain {
            cast_time,
            frequency: (
                db.sum(ModType::Inc, &["SealGainFrequency"], cfg),
                db.sum(ModType::Base, &["SealGainFrequency"], cfg),
            ),
            speed: lib_mod(db, &["Speed"], cfg),
            cooldown,
        };
        combine::seal_gain_time(b, &seal);
    }
}

/// Sets `Repeats`, `AverageBurstHits`, `AverageBurstDamage`, and `ShowBurst`.
pub(super) fn record(input: &BurstInput, out: &mut CalcOutput) {
    let repeats = repeats(input.db, input.cfg, input.types);
    out.set("Repeats", repeats);
    if repeats > 1.0 {
        out.set("RepeatCount", repeats);
    }
    let seals = has_damage_seals(input.db, input.cfg);
    let mut hits = match input.data.get("averageBurstHits") {
        Some(hits) => *hits,
        None if repeats > 1.0 => repeats,
        None if seals => seal_max(input.db, input.cfg),
        None => 1.0,
    };
    if input.both_weapon_attack
        && input
            .data
            .get("doubleHitsWhenDualWielding")
            .is_some_and(|v| *v != 0.0)
    {
        // AverageDamage is the average of both weapons, but each strike hits once with each of
        // them.
        hits *= 2.0;
    }
    let penalty = repeat_penalty(input.db, input.cfg);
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
                both_weapon_attack: false,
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
    fn repeats_increase_the_area_in_the_repeat_mode() {
        let cfg = EvalConfig::default();
        let types = BTreeSet::from(["Spell".to_owned()]);
        let area = |mode: Option<&str>| {
            let mut db = ModDB::new();
            db.add_list(&[
                Mod::number("RepeatCount", ModType::Base, 3.0),
                Mod::number("RepeatAreaOfEffect", ModType::Inc, 40.0),
            ]);
            apply_repeats(&mut db, &cfg, &types, mode);
            db.sum(ModType::Inc, &["AreaOfEffect"], &cfg)
        };
        // Three of the four casts have more area.
        assert_eq!(area(None), 30.0);
        assert_eq!(area(Some("FINAL_DPS")), 40.0);
        assert_eq!(area(Some("NONE")), 0.0);
    }

    #[test]
    fn area_seals_increase_the_area() {
        let cfg = EvalConfig::default();
        let area = |extra: Mod| {
            let mut db = ModDB::new();
            db.add_list(&[
                Mod::flag("HasSeals"),
                Mod::flag("AreaSeal"),
                Mod::number("SealGainFrequency", ModType::Base, 200.0),
                Mod::number("SealCount", ModType::Base, 3.0),
                Mod::number("SealRepeatPenalty", ModType::More, 30.0),
                extra,
            ]);
            let mut data = BTreeMap::new();
            apply_seals(&mut db, &cfg, Some(0.7), &mut data);
            let area = db.sum(ModType::Inc, &["AreaOfEffect"], &cfg);
            (area, data.get("hitTimeOverride").copied())
        };
        assert_eq!(area(Mod::flag("Other")), (15.0, None));
        let (full, time) = area(Mod::flag("UseMaxUnleash"));
        assert!((full - 90.0).abs() < 1e-9);
        // Three seals that take 1.4 seconds each.
        assert!(time.is_some_and(|time| (time - 4.2).abs() < 1e-9));
    }

    #[test]
    fn burst_hits_prefer_skill_data_then_repeats_then_seals_and_double_for_dual_wield() {
        let mut db = unleash_db();
        db.add_list(&[Mod::number("RepeatCount", ModType::Base, 3.0)]);
        let cfg = EvalConfig::default();
        let types = BTreeSet::from(["Spell".to_owned()]);
        let hits = |data: &BTreeMap<String, f64>, both_weapon_attack: bool| {
            let mut out = CalcOutput::default();
            record(
                &BurstInput {
                    db: &db,
                    cfg: &cfg,
                    types: &types,
                    data,
                    average_damage: 100.0,
                    cast_time: Some(0.7),
                    both_weapon_attack,
                },
                &mut out,
            );
            out.number("AverageBurstHits")
        };
        let average = BTreeMap::from([("averageBurstHits".to_owned(), 7.0)]);
        let double = BTreeMap::from([
            ("averageBurstHits".to_owned(), 7.0),
            ("doubleHitsWhenDualWielding".to_owned(), 1.0),
        ]);
        assert_eq!(hits(&BTreeMap::new(), false), Some(4.0));
        assert_eq!(hits(&average, false), Some(7.0));
        assert_eq!(hits(&double, false), Some(7.0));
        assert_eq!(hits(&double, true), Some(14.0));
    }

    #[test]
    fn skills_without_damage_seals_get_no_seal_bonus() {
        let db = ModDB::new();
        assert_eq!(seal_dps_more(&db, &EvalConfig::default(), 0.7), None);
    }
}
