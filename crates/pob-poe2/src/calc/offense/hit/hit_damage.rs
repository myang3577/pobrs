//! Damage of the hits of a hand pass.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

use super::damage_effects::damage_effects;
use crate::calc::damage::{self, Damage, HitPass, TYPES};
use crate::calc::items::Weapon;
use crate::calc::offense::extra::ExertedAttacks;
use crate::calc::offense::hands::PassContext;
use crate::calc::offense::mechanics::{ReloadStats, base_damage};
use crate::calc::skill::SkillSetup;

/// The damage range of a hit that uses stored damage, such as Plague Bearer.
pub(in crate::calc) fn unscaled_damage(setup: &SkillSetup) -> Option<Damage> {
    setup
        .data
        .get("unscalableDamage")
        .filter(|&&enabled| enabled != 0.0)?;
    let damage = |kind, end| {
        setup
            .data
            .get(&format!("{kind}{end}"))
            .copied()
            .unwrap_or(0.0)
    };
    Some(TYPES.map(|kind| (damage(kind, "Min"), damage(kind, "Max"))))
}

/// Base, summed, and mitigated hit damage of a pass. The exerted attacks add their modifiers.
pub(in crate::calc::offense) fn evaluate_hit_damage(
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
    let unscaled = unscaled_damage(ctx.setup);
    let modified = unscaled.map_or_else(
        || {
            [false, true].map(|crit| {
                let cfg = damage::crit_cfg(cfg, crit);
                damage::modified(&dmg_db, &cfg, &summed)
            })
        },
        |range| [range; 2],
    );
    let hits = damage::evaluate_hits(
        &dmg_db,
        cfg,
        ctx.enemy,
        &modified,
        if unscaled.is_some() {
            (1.0, 1.0)
        } else {
            (effects.scaled, crit_multiplier)
        },
        ctx.is_trap_or_mine,
    );
    (skill_base, summed, hits)
}

pub(in crate::calc) fn damage_store<'a>(
    db: &'a dyn ModStore,
    exerted: &ExertedAttacks,
    reload: Option<&ReloadStats>,
) -> ModDB<'a> {
    let mut damage = ModDB::with_parent(db);
    let reload_mods = reload.map_or_default(|reload| reload.mods(db));
    for modifier in exerted.mods().into_iter().chain(reload_mods) {
        damage.add_mod(modifier);
    }
    damage
}
