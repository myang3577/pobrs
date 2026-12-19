//! Stats of the speed loop that upstream sets for the hit pass of an attack only in some branches
//! (`CalcOffence.lua:2208-2519`). The skill output has its own values of them.

use pob_core::mod_db::{EvalConfig, ModStore};

use super::super::super::skill::MainSkill;
use super::super::super::timing::Timing;
use crate::calc::modlib::{skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;

const AVERAGE_BURST_HITS: usize = 0;
const BRAND_TICKS: usize = 1;
const CAST_RATE: usize = 2;
const COOLDOWN: usize = 3;
const HIT_SPEED: usize = 4;
const HIT_TIME: usize = 5;
const REPEATS: usize = 6;
const TOTEM_ACTION_SPEED: usize = 7;
const TRIGGER_TIME: usize = 8;

/// The stats of [`BranchStats`]. The hand tables take them from there, not from the output of the
/// pass.
pub(in crate::calc::offense) const BRANCH_STATS: [&str; 9] = [
    "AverageBurstHits",
    "BrandTicks",
    "CastRate",
    "Cooldown",
    "HitSpeed",
    "HitTime",
    "Repeats",
    "TotemActionSpeed",
    "TriggerTime",
];

/// Precomputed `MainHand.<stat>` and `OffHand.<stat>` keys for [`BranchStats`].
const BRANCH_KEYS: [[&str; 2]; 9] = [
    ["MainHand.AverageBurstHits", "OffHand.AverageBurstHits"],
    ["MainHand.BrandTicks", "OffHand.BrandTicks"],
    ["MainHand.CastRate", "OffHand.CastRate"],
    ["MainHand.Cooldown", "OffHand.Cooldown"],
    ["MainHand.HitSpeed", "OffHand.HitSpeed"],
    ["MainHand.HitTime", "OffHand.HitTime"],
    ["MainHand.Repeats", "OffHand.Repeats"],
    ["MainHand.TotemActionSpeed", "OffHand.TotemActionSpeed"],
    ["MainHand.TriggerTime", "OffHand.TriggerTime"],
];

/// Fixed-slot storage for the pass speed stats that upstream sets only in some branches.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc::offense) struct BranchStats {
    values: [Option<f64>; 9],
}

impl BranchStats {
    fn set(&mut self, slot: usize, value: f64) {
        self.values[slot] = value.is_finite().then_some(value);
    }

    /// Iterates the recorded stats with their precomputed `MainHand.` (`0`) or `OffHand.` (`1`)
    /// keys.
    pub(super) fn entries(&self, hand: usize) -> impl Iterator<Item = (&'static str, f64)> + '_ {
        self.values
            .iter()
            .enumerate()
            .filter_map(move |(slot, value)| value.map(|v| (BRANCH_KEYS[slot][hand], v)))
    }

    #[cfg(test)]
    pub(super) fn set_cast_rate(&mut self, value: f64) {
        self.set(CAST_RATE, value);
    }
}

/// How a pass finds its speed.
#[derive(Clone, Copy)]
pub(in crate::calc::offense::hit) enum SpeedBranch {
    /// A fixed time, a skill without a use time, or a trap or mine throw.
    Fixed,
    /// The time of a trigger.
    Triggered(f64),
    /// The speed of the skill and its modifiers: the cast rate and the action speed of a totem.
    General(f64, Option<f64>),
}

/// Stats that the pass of an attack has apart from its output. The pass of another skill is the
/// skill output.
pub(in crate::calc::offense::hit) fn branch_stats(
    store: (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    branch: SpeedBranch,
    timing: &Timing,
    out: &Poe1CalcOutput,
) -> BranchStats {
    if store.0.is_attack() {
        stats(store, branch, timing, out.stat("Time"), out)
    } else {
        BranchStats::default()
    }
}

/// Returns the stats of a pass that upstream sets only in some branches. `time` is the time of
/// one use of the pass.
fn stats(
    (skill, db, cfg): (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    branch: SpeedBranch,
    timing: &Timing,
    time: f64,
    out: &Poe1CalcOutput,
) -> BranchStats {
    let mut stats = BranchStats::default();
    if let Some(hits) = skill_data_num(db, cfg, "averageBurstHits") {
        stats.set(AVERAGE_BURST_HITS, hits);
    }
    let mut cooldown = None;
    match branch {
        SpeedBranch::Fixed => {}
        SpeedBranch::Triggered(time) => stats.set(TRIGGER_TIME, time),
        SpeedBranch::General(cast_rate, totem) => {
            stats.set(REPEATS, timing.repeats);
            stats.set(CAST_RATE, cast_rate);
            if let Some(totem) = totem {
                stats.set(TOTEM_ACTION_SPEED, totem);
                if skill_data_flag(db, cfg, "totemFireOnce") {
                    let hit_time = 1.0 / cast_rate + out.stat("TotemPlacementTime");
                    stats.set(HIT_TIME, hit_time);
                    stats.set(HIT_SPEED, 1.0 / hit_time);
                }
            }
            cooldown = timing.cooldown;
            if let Some(cooldown) = cooldown {
                stats.set(COOLDOWN, cooldown);
            }
        }
    }
    if !skill_data_flag(db, cfg, "triggeredOnDeath") {
        record_hit_time((skill, db, cfg), time, cooldown, out, &mut stats);
    }
    stats
}

/// Sets the time between the hits of a skill with a hit time (`CalcOffence.lua:2501-2517`).
fn record_hit_time(
    (skill, db, cfg): (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    time: f64,
    cooldown: Option<f64>,
    out: &Poe1CalcOutput,
    stats: &mut BranchStats,
) {
    if let Some(hit_time) = skill_data_num(db, cfg, "hitTimeOverride") {
        stats.set(HIT_TIME, hit_time);
        stats.set(HIT_SPEED, 1.0 / hit_time);
        let brand = skill.has_type("Brand")
            && !db.flag(&["UnlimitedBrandDuration"], &EvalConfig::default());
        if brand {
            stats.set(BRAND_TICKS, (out.stat("Duration") / hit_time).floor());
        }
    } else if let Some(multiplier) = skill_data_num(db, cfg, "hitTimeMultiplier") {
        let hit_time = time * multiplier;
        let interval = match cooldown {
            Some(cooldown) if skill_data_flag(db, cfg, "triggered") => hit_time.max(cooldown),
            Some(cooldown) => hit_time + cooldown,
            None => hit_time,
        };
        stats.set(HIT_TIME, hit_time);
        stats.set(HIT_SPEED, 1.0 / interval);
    }
}

/// Stats of the pass of Frozen Sweep, which waits for `statues` statues. Its skill function sets
/// the cooldown of the pass, and its hit time and burst hits as skill data, which the speed loop
/// of the next calculation reads (`act_str.lua:4679-4713`).
pub(in crate::calc::offense::hit) fn frozen_sweep(
    statues: f64,
    out: &Poe1CalcOutput,
    stats: &mut BranchStats,
) {
    let hit_time = out.stat("HitTime");
    stats.set(COOLDOWN, out.stat("Cooldown"));
    stats.set(HIT_TIME, hit_time);
    stats.set(HIT_SPEED, 1.0 / hit_time);
    stats.set(AVERAGE_BURST_HITS, statues);
}
