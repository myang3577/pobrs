//! Additional offence outputs: `AoE`, weapon range, projectiles, movement, buildups, and spell hit
//! extras (`CalcOffence.lua`).

mod ailment_chances;
mod area;
mod buildup;
mod projectiles;
mod spell_hit;

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

use super::{CombinedHandStats, HandResult};
use crate::calc::damage::Enemy;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

/// Inputs for emitting secondary offence outputs.
pub(super) struct ExtraOffenceInput<'a> {
    pub env: &'a Env,
    pub db: &'a ModDB<'a>,
    pub setup: &'a SkillSetup,
    pub enemy: &'a Enemy<'a>,
    pub constants: Option<&'a GameConstantsBundle>,
    pub passes: &'a [HandResult],
    pub comb: &'a CombinedHandStats,
    pub is_attack: bool,
}

fn mod_mult_full(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

/// Emits secondary offence outputs (`AoE`, range, projectiles, buildups, and spell hit extras).
pub(super) fn record(inp: &ExtraOffenceInput<'_>, out: &mut CalcOutput) {
    // Buff attacks like Herald of Thunder cannot hit with the weapon, so upstream stops before
    // these outputs (`skillFlags.disable`). Other buff skills still emit them with zero values.
    if inp.setup.types.contains("Buff") && inp.setup.types.contains("Attack") {
        return;
    }
    let _ = inp.comb.dps_multiplier;
    area::record_weapon_range_and_area(inp, out);
    projectiles::record_projectile_and_chaining(inp, out);
    projectiles::record_movement_while_using(inp, out);
    buildup::record_buildups(inp, out);
    if !inp.is_attack {
        spell_hit::record_spell_hit_scaling(inp, out);
        ailment_chances::record_spell_ailments_and_stun(inp, out);
    }
}
