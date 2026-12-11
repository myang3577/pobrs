//! Damage of the hits of a hand pass.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

use super::damage_effects::damage_effects;
use crate::calc::damage::{self, Damage, HitPass};
use crate::calc::items::Weapon;
use crate::calc::offence::extra::ExertedAttacks;
use crate::calc::offence::hands::PassContext;
use crate::calc::offence::mechanics::{ReloadStats, base_damage};

/// Base, summed, and mitigated hit damage of a pass. The exerted attacks add their modifiers.
pub(in crate::calc::offence) fn evaluate_hit_damage(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
    (exerted, reload): (&ExertedAttacks, Option<&ReloadStats>),
    (crit_chance, crit_multiplier): (f64, f64),
) -> (Damage, Damage, HitPass) {
    let effects = damage_effects(ctx.env, ctx.db, cfg, crit_chance);
    let skill_base = base_damage(ctx.db, cfg, ctx.setup, ctx.skill_base_multiplier(), weapon);
    let dmg_db = damage_store(ctx.db, exerted, reload);
    let physical_mode = ctx.env.config.text("physMode").unwrap_or("AVERAGE");
    let tables = damage::tables(&dmg_db, cfg, physical_mode);
    let summed = damage::summed(&skill_base, &tables);
    let modified = [false, true].map(|crit| {
        let cfg = damage::crit_cfg(cfg, crit);
        damage::modified(&dmg_db, &cfg, &summed)
    });
    let hits = damage::evaluate_hits(
        &dmg_db,
        cfg,
        ctx.enemy,
        &modified,
        (effects.scaled, crit_multiplier),
        ctx.is_trap_or_mine,
    );
    (skill_base, summed, hits)
}

pub(in crate::calc::offence) fn damage_store<'a>(
    db: &'a dyn ModStore,
    exerted: &ExertedAttacks,
    reload: Option<&ReloadStats>,
) -> ModDB<'a> {
    let mut damage = ModDB::with_parent(db);
    let reload_mods = reload.map_or_default(ReloadStats::mods);
    for modifier in exerted.mods().into_iter().chain(reload_mods) {
        damage.add_mod(modifier);
    }
    damage
}
