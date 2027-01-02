//! Additional offense outputs: `AoE`, weapon range, projectiles, movement, buildups, and spell hit
//! extras (`CalcOffence.lua`).

mod ailment_chances;
pub(in crate::calc) mod ancestral_boost;
mod area;
mod buildup;
pub(in crate::calc) use buildup::{BuildupScale, PoiseDamage};
mod conversions;
mod hit_effects;
mod hit_time;
mod minion;
mod projectiles;
mod skill_dot;
mod skill_functions;
mod skill_types;
mod warcry;
mod weapon;

pub(super) use ailment_chances::enemy_stun;
pub(super) use conversions::{
    apply_cast_speed_to_projectile_speed, apply_light_radius_conversions,
    apply_projectile_speed_to_damage, apply_spell_damage_to_attacks,
};
pub(super) use hit_time::{
    HitTiming, HitTimingInput, detonation, detonation_time, has_fixed_hit_time, has_fixed_use_time,
    has_no_use_time, has_normal_speed, hit_rate, hit_timing,
};
pub(super) use minion::calculate_minion;
use projectiles::ProjectileInput;
pub(super) use projectiles::{apply_far_shot, publish_projectiles};
pub(super) use skill_dot::{SkillDot, dot_flags, generic_skill_dot};
pub(super) use skill_functions::{
    apply_corpse_explosion, apply_monster_explosion, apply_skill_functions, max_stages,
};
pub(super) use warcry::{
    ExertedAttacks, apply_warcry_damage_mods, exerted_attacks, shows_max_hit, warcry_cast_time,
};
pub(in crate::calc) use warcry::{Warcries, warcries};
pub(super) use weapon::shield_weapon;
pub(in crate::calc) use weapon::{
    disable_setup, skill_disable_reason, uses_main_hand_martial_weapon, weapon_disable_reason,
};

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;

use super::hit;
use super::{CombinedHandStats, HandResult};
use crate::calc::breakdown::calcs;
use crate::calc::damage::Enemy;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

/// Inputs for emitting secondary offense outputs.
pub(super) struct ExtraOffenseInput<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a ModDB<'a>,
    pub setup: &'a SkillSetup,
    pub enemy: &'a Enemy<'a>,
    pub constants: &'a Poe2Constants,
    pub passes: &'a [HandResult],
    pub comb: &'a CombinedHandStats,
    pub is_attack: bool,
}

/// The output table of each pass with the pass.
fn pass_tables<'a>(
    inp: &ExtraOffenseInput<'a>,
) -> impl Iterator<Item = (&'static str, &'a HandResult)> {
    let shield = inp.setup.skill_flags.contains("shieldAttack");
    hit::hands::pass_tables(inp.is_attack, shield, inp.passes)
}

fn mod_mult_full(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

/// Writes `SpiritReservedMod` of reservation skills (`CalcOffence.lua:1551-1555`). A reservation
/// efficiency of 0 gives infinity, as upstream.
fn record_spirit_reserved_mod(inp: &ExtraOffenseInput<'_>, out: &mut CalcOutput) {
    let types = &inp.setup.types;
    if !types.contains("HasReservation") || types.contains("ReservationBecomesCost") {
        return;
    }
    let cfg = &inp.passes[0].cfg;
    let multiplier = mod_mult_full(inp.db, cfg, &["ReservationMultiplier"]);
    let reserved = mod_mult_full(inp.db, cfg, &["SpiritReserved", "Reserved"]);
    let efficiency = mod_mult_full(
        inp.db,
        cfg,
        &["SpiritReservationEfficiency", "ReservationEfficiency"],
    )
    .max(0.0);
    let value = if multiplier > 0.0 && reserved > 0.0 {
        reserved * (multiplier * 10_000.0).floor() / 10_000.0 / efficiency
    } else {
        0.0
    };
    out.set("SpiritReservedMod", value);
}

/// Emits secondary offense outputs (`AoE`, range, projectiles, buildups, and spell hit extras).
pub(super) fn record(inp: &ExtraOffenseInput<'_>, out: &mut CalcOutput) {
    let _ = inp.comb.dps_multiplier;
    area::record_weapon_range_and_area(inp, out);
    record_spirit_reserved_mod(inp, out);
    skill_types::record(inp, out);
    let projectiles = ProjectileInput {
        db: inp.db,
        cfg: &inp.passes[0].cfg,
        setup: inp.setup,
        enemy_db: &inp.env.enemy_db,
    };
    projectiles::record_projectile_and_chaining(&projectiles, out);
    projectiles::record_movement_while_using(inp, out);
    buildup::record_buildups(inp, out);
    buildup::record_freeze_duration(inp, out);
    for (prefix, pass) in pass_tables(inp) {
        record_pass(inp, pass, prefix, out);
    }
    if !inp.is_attack {
        hit_effects::record_spell_block(inp, out);
    }
}

/// Writes the outputs of the hits of one pass in the output table `prefix`: empty for a spell,
/// or the table of a weapon (`CalcOffence.lua`, in the loops of the passes).
fn record_pass(inp: &ExtraOffenseInput<'_>, pass: &HandResult, prefix: &str, out: &mut CalcOutput) {
    hit_effects::record_hit_effects(inp, pass, prefix, out);
    ailment_chances::record_pass_ailments(inp, pass, prefix, out);
    let stun = enemy_stun(inp.env, inp.db, inp.setup, pass);
    out.set(
        &format!("{prefix}EnemyStunThresholdMod"),
        stun.threshold_mod,
    );
    out.set(&format!("{prefix}EnemyStunDuration"), stun.duration);
    if let Some(b) = out.breakdown() {
        calcs::offense::stun::enemy_stun_duration(
            b,
            &format!("{prefix}EnemyStunDuration"),
            &stun.parts,
        );
    }
}
