//! The enabled warcries of the build: their timing, and the attacks that they exert or empower
//! (`CalcPerform.lua:2264-2286` and `CalcOffence.lua:3600-3650`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::super::super::mechanics::skill_cooldown;
use super::super::super::{prepare_skill_setup, skill_cfg, unarmed_weapon};
use super::super::mod_mult_full;
use super::{AncestralCry, InfernalCry, Warcries, WarcryTiming, base_cast_speed, is_instant};
use crate::calc::breakdown::calcs::offense::warcries;
use crate::calc::setup::Env;
use crate::calc::{defense, skill};

/// Finds the enabled warcries of a name and calculates the part of them that does not depend on
/// the exerted attack.
fn find_warcries<T>(
    (env, doc, data, constants): (&Env, &BuildDocument, &GameDataBundle, &Poe2Constants),
    name: Option<&str>,
    build: impl Fn(&str, WarcryTiming, &dyn ModStore, &EvalConfig) -> T,
) -> Vec<T> {
    let mut found = Vec::new();
    for group in skill::enabled_groups(doc) {
        let env = env.of_group(doc, group);
        let unarmed = unarmed_weapon(env, constants);
        let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
        for entry in skill::group_active_skills(group, data) {
            let warcry = entry.skill.skill_types.iter().any(|kind| kind == "Warcry");
            if name.map_or(!warcry, |name| entry.skill.name != name) {
                continue;
            }
            let (db, setup, level) =
                prepare_skill_setup(env, &entry, weapon, group.slot.as_deref(), data, constants);
            let cfg = skill_cfg(
                env,
                entry.skill,
                &setup,
                Some(weapon),
                None,
                group.slot.clone(),
            );
            let level_def = skill::level_def(entry.skill, level);
            let tick_rate = env.misc.server_tick_rate;
            let duration_names = ["Duration", "PrimaryDuration", "DamagingAilmentDuration"];
            let duration = (setup.data.get("duration").copied().unwrap_or(0.0)
                + db.sum(ModType::Base, &["Duration", "PrimaryDuration"], &cfg))
                * mod_mult_full(&db, &cfg, &duration_names).max(0.0);
            let stored_uses = level_def.and_then(|l| l.stored_uses).map_or_else(
                || db.sum(ModType::Base, &["AdditionalCooldownUses"], &cfg),
                f64::from,
            );
            let timing = WarcryTiming {
                duration,
                cooldown: skill_cooldown(&db, &cfg, &setup, level_def, tick_rate)
                    .map_or(0.0, |cooldown| cooldown.value),
                cast_speed: base_cast_speed(&db, &cfg),
                instant: is_instant(&db, &cfg, &setup),
                stored_uses,
            };
            found.push(build(&entry.skill.name, timing, &db, &cfg));
        }
    }
    found
}

/// Finds the enabled Infernal Cry and Ancestral Cry.
pub(in crate::calc) fn warcries(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Warcries {
    let inputs = (env, doc, data, constants);
    Warcries {
        // The first warcry sets the timing. All of them empower attacks.
        infernal: find_warcries(inputs, Some("Infernal Cry"), |_, timing, db, cfg| {
            InfernalCry {
                timing,
                empowered_count: empowered_attacks(env, db, cfg),
                extra_fire_percent: db.sum(
                    ModType::Base,
                    &["InfernalExtraFireDamageMultiplier"],
                    cfg,
                ),
            }
        })
        .into_iter()
        .reduce(|first, other| InfernalCry {
            empowered_count: first.empowered_count + other.empowered_count,
            ..first
        }),
        ancestral: find_warcries(inputs, Some("Ancestral Cry"), |_, timing, _, _| {
            AncestralCry {
                timing,
                exerts_count: env.db.sum(
                    ModType::Base,
                    &["NumAncestralExerts"],
                    &EvalConfig::default(),
                ),
            }
        })
        .into_iter()
        .next(),
        empowering: find_warcries(inputs, None, |name, _, db, cfg| {
            empowering_warcry(env, name, db, cfg)
        })
        .into_iter()
        .flatten()
        .collect(),
    }
}

/// The attacks that a warcry empowers, if it empowers any (`CalcPerform.lua:2264-2286`).
fn empowering_warcry(
    env: &Env,
    name: &str,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<warcries::EmpoweringWarcry> {
    let short = name.replace(" Cry", "").replace("'s", "").replace(' ', "");
    let power = defense::warcry_power(env).min(db.sum(ModType::Base, &["WarcryPowerCap"], cfg));
    let per = db.sum(ModType::Base, &["WarcryPowerPer"], cfg);
    let base =
        db.sum(ModType::Base, &[&format!("{short}EmpoweredAttacks")], cfg) + (power / per).floor();
    (per > 0.0 && base > 0.0).then(|| warcries::EmpoweringWarcry {
        name: short,
        power,
        per,
        base,
        extra: db.sum(
            ModType::Base,
            &["ExtraEmpoweredAttacks"],
            &EvalConfig::default(),
        ),
        more: db.more(&["ExtraEmpoweredAttacks"], &EvalConfig::default()),
    })
}

/// Attacks that the warcry empowers: one per `WarcryPowerPer` of enemy power up to
/// `WarcryPowerCap`, plus the extra empowered attacks (`CalcPerform.lua:2200-2210`).
fn empowered_attacks(env: &Env, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let power = defense::warcry_power(env);
    let per = db.sum(ModType::Base, &["WarcryPowerPer"], cfg);
    let cap = db.sum(ModType::Base, &["WarcryPowerCap"], cfg);
    if per <= 0.0 {
        return 0.0;
    }
    let base = (power.min(cap) / per).floor();
    if base <= 0.0 {
        return 0.0;
    }
    let extra = db.sum(ModType::Base, &["ExtraEmpoweredAttacks"], cfg);
    (base + extra) * db.more(&["ExtraEmpoweredAttacks"], cfg)
}
