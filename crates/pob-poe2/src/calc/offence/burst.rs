//! Repeats and burst damage of the main skill (`CalcOffence.lua:1129-1140` and `4570-4576`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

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
    let hits = match input.data.get("averageBurstHits") {
        Some(hits) => *hits,
        None if repeats > 1.0 => repeats,
        None => 1.0,
    };
    let seals = input.db.flag(&["HasSeals"], input.cfg)
        && input.db.flag(&["DamageSeal"], input.cfg)
        && !input.db.flag(&["NoRepeatBonuses"], input.cfg);
    let penalty = if seals {
        let names = ["SealRepeatPenalty"];
        (1.0 + input.db.sum(ModType::Inc, &names, input.cfg) / 100.0)
            * input.db.more(&names, input.cfg)
    } else {
        1.0
    };
    out.set("AverageBurstHits", hits);
    out.set(
        "AverageBurstDamage",
        input.average_damage + input.average_damage * (hits - 1.0) * penalty,
    );
    out.set_flag("ShowBurst", hits > 1.0);
}
