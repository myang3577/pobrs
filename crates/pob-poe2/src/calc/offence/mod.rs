//! Core offence of the main skill (`CalcOffence.lua` and `CalcActiveSkill.lua` upstream):
//! skill flags, speed, cooldowns, crossbow reload, hit chance, critical strikes, dual-wield
//! combining, ailments, `DoT`, and `FullDPS`.

mod accuracy;
mod ailments;
mod burst;
mod costs;
mod dot;
mod extra;
mod full_dps;
pub(super) use full_dps::skill_setup_and_level;
mod hands;
mod hit;
mod mechanics;
mod outputs;
mod skill_cfg;
mod skill_stats;
mod triggers;

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use crate::mod_parser::with_gem_types;

pub(super) use self::ailments::DamagingAilmentOut;
use self::burst::{apply_repeats, apply_seals};
pub(super) use self::extra::ancestral_boost::base_mods as ancestral_boost_mods;
pub(super) use self::extra::weapon_disabled;
pub(super) use self::extra::{Warcries, warcries};
use self::extra::{
    apply_cast_speed_to_projectile_speed, apply_corpse_explosion, apply_corrupted_cry_mods,
    apply_projectile_speed_to_bow_damage, apply_skill_functions,
};
use self::full_dps::compute_full_dps;
use self::hands::{CombinedHandStats, HandResult, PassContext};
use self::hit::evaluate::{SkillEvaluation, evaluate_skill};
use self::mechanics::{apply_crossbow_ammo_mods, build_enemy, is_self_cast, unarmed_weapon};
use self::skill_cfg::{is_ranged_weapon, resolve_skill_flags, skill_cfg};
use self::triggers::TriggerContext;
use super::items::Weapon;
use super::output::CalcOutput;
use super::setup::Env;
use super::skill::{self, MainSkill, SkillSetup};

/// Difference between the level that a skill inherits from the skill that its support gem supports
/// and the level of that gem. 0 when the gem supports no skill.
fn inherited_level_offset(
    env: &Env<'_>,
    granted: &MainSkill<'_>,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> f64 {
    let (Some(supported), Some(gem)) = (skill::supported_skill(granted, data), granted.gem) else {
        return 0.0;
    };
    let (_, level) = skill_setup_and_level(env, &supported, group_slot, data, constants);
    f64::from(level) - f64::from(skill::instance_level(gem))
}

fn prepare_skill_setup<'a>(
    env: &'a Env<'a>,
    main: &MainSkill<'_>,
    main_weapon: &Weapon,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> (ModDB<'a>, SkillSetup, u32) {
    let base_setup = SkillSetup {
        types: main.skill.skill_types.iter().cloned().collect(),
        ..SkillSetup::default()
    };
    let mut base_db = env.with_enemy();
    let base_cfg = skill_cfg(
        env,
        main.skill,
        &base_setup,
        Some(main_weapon),
        None,
        group_slot.map(str::to_owned),
    );
    let level_cfg = with_gem_types(
        base_cfg.clone(),
        main.gem.and_then(|gem| skill::gem_def(data, gem)),
    );
    let level_bonus = if main.granted_by_support {
        inherited_level_offset(env, main, group_slot, data, constants)
    } else {
        let default_offset = if main.gem.is_none() {
            f64::from(main.default_level.saturating_sub(1))
        } else {
            0.0
        };
        base_db.sum(ModType::Base, &["GemLevel"], &level_cfg) + default_offset
    };
    let mut setup = skill::build(main, data, constants, level_bonus, env.gemling_quality());
    if setup.skill_flags.contains("totem") {
        let totem = skill::totems::totem_monster(
            main,
            data,
            constants,
            &base_db,
            level_bonus,
            env.gemling_quality(),
        );
        setup.mods.extend(totem.limit);
        setup.data.insert("totemLevel".to_owned(), totem.level);
        setup
            .data
            .insert("totemLifeMult".to_owned(), totem.life_mult);
    }
    setup.apply_scalars(&base_db);
    base_db.add_list(&setup.mods);
    setup.apply_skill_data(&base_db, &base_cfg);
    apply_corrupted_cry_mods(env, &mut base_db, &base_cfg);
    if setup.types.contains("Channel") {
        base_db.state.set_condition("Channelling", true);
    }
    apply_skill_functions(main, &mut base_db, &base_cfg, &mut setup);
    // The stages of the skill change its data.
    setup.apply_skill_data(&base_db, &base_cfg);
    let enemy_life = constants.monster_tables.life.at_level(env.enemy_level);
    apply_corpse_explosion(enemy_life, &mut setup);
    apply_crossbow_ammo_mods(
        main,
        data,
        constants,
        (level_bonus, env.gemling_quality()),
        &mut base_db,
    );
    apply_cast_speed_to_projectile_speed(&mut base_db);
    apply_projectile_speed_to_bow_damage(&mut base_db);
    apply_barrage_repeats(&mut base_db, &setup, &base_cfg);
    apply_repeats(
        &mut base_db,
        &base_cfg,
        &setup.types,
        env.config.text("repeatMode"),
    );
    apply_seals(
        &mut base_db,
        &base_cfg,
        main.skill.cast_time,
        &mut setup.data,
    );
    let level = skill::gem_level(
        main.skill,
        main.gem,
        level_bonus + setup.support_level_bonus,
    );
    (base_db, setup, level)
}

/// Adds the `DPS` more modifier for the repeats of a sequential projectile skill, such as one
/// that Barrage empowers (`CalcOffence.lua:1114-1118`). Upstream passes the multiplier as a
/// percentage, so six repeated projectiles at half damage give `DPS` more 3, which is 1.03.
fn apply_barrage_repeats(db: &mut ModDB<'_>, setup: &SkillSetup, cfg: &EvalConfig) {
    let repeats = db.sum(ModType::Base, &["BarrageRepeats"], cfg);
    if !setup.types.contains("Barrageable")
        || !db.flag(&["SequentialProjectiles"], cfg)
        || db.flag(
            &["OneShotProj", "NoAdditionalProjectiles", "TriggeredBySnipe"],
            cfg,
        )
        || repeats <= 0.0
    {
        return;
    }
    let repeat_damage = (1.0 + db.sum(ModType::Inc, &["BarrageRepeatDamage"], cfg) / 100.0)
        * db.more(&["BarrageRepeatDamage"], cfg);
    db.add_list(&[
        Mod::number("DPS", ModType::More, (1.0 + repeats) * repeat_damage)
            .with_source("Barrage Repeats"),
    ]);
}

fn is_trap_or_mine(setup: &SkillSetup) -> bool {
    setup.skill_flags.contains("trap")
        || setup.skill_flags.contains("mine")
        || setup.types.contains("Trap")
        || setup.types.contains("Mine")
}

/// Whether a fixed time replaces the use time of the skill, also when it is triggered.
fn has_fixed_use_time(setup: &SkillSetup) -> bool {
    ["timeOverride", "fixedCastTime"]
        .iter()
        .any(|name| setup.data.get(*name).is_some_and(|v| *v != 0.0))
}

/// Whether the skill has no use time, so it has no speed (`CalcOffence.lua:2998`).
fn has_no_use_time(skill: &SkillDef, setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    skill.cast_time == Some(0.0) && !flag("castTimeOverride") && !flag("triggered")
}

/// Whether the skill takes its speed from the normal attack or cast time. A fixed time override,
/// a fixed cast time, and a trigger time or rate replace it (`CalcOffence.lua:2850-2868`).
fn has_normal_speed(skill: &SkillDef, setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    !(has_no_use_time(skill, setup)
        || has_fixed_use_time(setup)
        || flag("triggered") && (flag("triggerTime") || flag("triggerRate")))
}

/// Whether a fixed time between hits replaces the time of the skill.
fn has_fixed_hit_time(setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    flag("hitTimeOverride") || flag("maxHitRatePerEnemy")
}

/// Returns `(combinesHitsWhenDualWielding, showAverage)` of the skill. A fixed hit time hides the
/// average in the normal speed branch only (`CalcOffence.lua:3011`).
fn average_flags(skill: &SkillDef, setup: &SkillSetup, first: &HandResult) -> (bool, bool) {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    let normal_speed = has_normal_speed(skill, setup);
    let fixed_hit_time = normal_speed && has_fixed_hit_time(setup);
    (
        flag("combinesHitsWhenDualWielding"),
        flag("showAverage")
            && first.reload.is_none()
            && (!normal_speed || first.cooldown.is_none() || !is_self_cast(setup))
            && !fixed_hit_time,
    )
}

/// Whether an attack hits with both hands.
fn is_dual_wield(env: &Env, setup: &SkillSetup, main_weapon: &Weapon, is_attack: bool) -> bool {
    is_attack
        && env.gear.weapon.is_some()
        && env.gear.offhand.is_some()
        && !setup.types.contains("MainHandOnly")
        && !setup.skill_flags.contains("forceMainHand")
        && !is_ranged_weapon(&main_weapon.kind)
}

/// Calculates main skill offence and `FullDPS` across included skill groups.
/// Returns the main skill, or the default attack of the equipped weapons.
fn resolve_main_skill<'a>(
    env: &Env,
    doc: &'a BuildDocument,
    data: &'a GameDataBundle,
) -> Option<MainSkill<'a>> {
    skill::find_main_skill(doc, data).or_else(|| {
        skill::default_attack(
            data,
            env.gear.weapon.as_ref().map(|w| w.kind.as_str()),
            env.gear.offhand.as_ref().map(|w| w.kind.as_str()),
            env.level,
        )
    })
}

/// Group slot of the group that holds the main skill gem.
fn main_group_slot<'a>(doc: &'a BuildDocument, main: &MainSkill<'_>) -> Option<&'a str> {
    skill::active_groups(doc)
        .into_iter()
        .find(|g| {
            main.gem
                .is_some_and(|mg| g.gems.iter().any(|cand| std::ptr::eq(cand, mg)))
        })
        .and_then(|g| g.slot.as_deref())
}

/// Modifiers of the main skill and its supports, and the skill configuration of the main hand, for
/// the ailment magnitude of the enemy (`CalcPerform.lua:3341`).
pub(super) fn main_skill_mods(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> (Vec<Mod>, EvalConfig) {
    main_skill_setup(env, doc, data, constants).map_or_else(
        || (Vec::new(), EvalConfig::default()),
        |(setup, cfg)| (setup.mods, cfg),
    )
}

/// Returns whether the main skill is a totem skill.
pub(super) fn main_skill_is_totem(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> bool {
    main_skill_setup(env, doc, data, constants)
        .is_some_and(|(setup, _)| setup.skill_flags.contains("totem"))
}

fn main_skill_setup(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Option<(SkillSetup, EvalConfig)> {
    let main = resolve_main_skill(env, doc, data)?;
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (_, setup, _) = prepare_skill_setup(
        env,
        &main,
        weapon,
        main_group_slot(doc, &main),
        data,
        constants,
    );
    let cfg = skill_cfg(
        env,
        main.skill,
        &setup,
        Some(weapon),
        Some("MainHandAttack"),
        main_group_slot(doc, &main).map(str::to_owned),
    );
    Some((setup, cfg))
}

/// Whether any enabled active skill of the build is a totem skill (`CalcPerform.lua:1281-1303`).
fn any_active_skill_is_totem(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> bool {
    skill::active_groups(doc).into_iter().any(|group| {
        skill::group_active_skills(group, data).any(|entry| {
            let setup = skill::build(&entry, data, constants, 0.0, env.gemling_quality());
            resolve_skill_flags(&setup, env.gear.weapon.as_ref()).contains("totem")
        })
    })
}

/// Applies the shapeshift form of the main skill, before rage and other buffs read its
/// `Shapeshifted` condition (`CalcPerform.lua:397-415`).
pub(super) fn apply_main_skill_form(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) {
    if let Some(main) = resolve_main_skill(env, doc, data) {
        let setup = skill::build(&main, data, constants, 0.0, env.gemling_quality());
        skill::apply_form(env, &setup.types);
    }
}

/// Sets the `HitRecently` and `HitSpellRecently` conditions when the main skill hits and is not a
/// trap, mine, or totem (`CalcPerform.lua:418`). Publishes the totem count when any active skill is
/// a totem skill.
pub(super) fn apply_main_skill_hit_conditions(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    out: &mut CalcOutput,
) {
    let Some(main) = resolve_main_skill(env, doc, data) else {
        return;
    };
    let setup = skill::build(&main, data, constants, 0.0, env.gemling_quality());
    let flags = resolve_skill_flags(&setup, env.gear.weapon.as_ref());
    let has = |flag: &str| flags.contains(flag);
    // Only `skillData.triggered` counts. The `Triggered` skill type, which meta supports add,
    // does not (`CalcPerform.lua:378`). Non-minion on-death skills get the value at `:1417`.
    let set = |key: &str| setup.data.get(key).is_some_and(|v| *v != 0.0);
    let triggered = set("triggered") || (set("triggeredOnDeath") && !has("minion"));
    if !triggered && !has("trap") && !has("mine") && !has("totem") {
        // `CalcPerform.lua:378-383`
        if has("attack") {
            env.db.state.set_condition("AttackedRecently", true);
        } else if has("spell") {
            env.db.state.set_condition("CastSpellRecently", true);
        }
        if setup.types.contains("Channel") {
            env.db.state.set_condition("Channelling", true);
        }
    }
    if has("hit") && !has("fakeHit") && !has("trap") && !has("mine") && !has("totem") {
        env.db.state.set_condition("HitRecently", true);
        if has("spell") {
            env.db.state.set_condition("HitSpellRecently", true);
        }
    }
    if any_active_skill_is_totem(env, doc, data, constants) {
        publish_totems_summoned(env, &main, data, constants, out);
    }
}

/// Publishes `TotemsSummoned` for the player and the enemy before defence
/// (`CalcPerform.lua:1298-1303`).
fn publish_totems_summoned(
    env: &mut Env,
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    out: &mut CalcOutput,
) {
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (db, setup, _) = prepare_skill_setup(env, main, weapon, None, data, constants);
    let cfg = skill_cfg(
        env,
        main.skill,
        &setup,
        Some(weapon),
        Some("MainHandAttack"),
        None,
    );
    let summoned = skill::totems::summoned(env, &db, &cfg);
    let limit = skill::totems::active_limit(&db, &cfg);
    drop(db);
    out.set("ActiveTotemLimit", limit);
    out.set("TotemsSummoned", summoned);
    env.db.state.set_stat("TotemsSummoned", summoned);
    let enemy = &mut env.enemy_db.state;
    let current = enemy
        .multipliers
        .get("TotemsSummoned")
        .copied()
        .unwrap_or(0.0);
    enemy.set_multiplier("TotemsSummoned", summoned.max(current));
}

/// Whether `skill` is triggered by Blasphemy, which upstream skips when checking
/// `EternalLifeWarning` (`Calcs.lua:543`).
fn is_blasphemy_triggered(skill: &MainSkill<'_>, data: &GameDataBundle) -> bool {
    let mut types = skill.skill.skill_types.iter().cloned().collect();
    skill::link_supports(skill.group_gems, data, &mut types)
        .iter()
        .any(|(support, _)| support.id == "SupportBlasphemyPlayer")
}

/// `LifeCost` of each active skill other than `main`, skipping Blasphemy-triggered curses and
/// skills that emit no cost output (`Calcs.lua:533-561`). Calculated lazily as iterated.
fn other_life_costs<'a>(
    env: &'a Env<'a>,
    doc: &'a BuildDocument,
    data: &'a GameDataBundle,
    constants: &'a Poe2Constants,
    action_speed: f64,
    main: &'a MainSkill<'a>,
) -> impl Iterator<Item = f64> + 'a {
    skill::groups_with_activity(doc)
        .filter(|(_, active)| *active)
        .flat_map(move |(group, _)| {
            skill::group_active_skills(group, data).map(|skill| (skill, group.slot.as_deref()))
        })
        .filter(move |(skill, _)| {
            let is_main = std::ptr::eq(skill.skill, main.skill)
                && matches!((skill.gem, main.gem), (Some(a), Some(b)) if std::ptr::eq(a, b));
            !is_main && !is_blasphemy_triggered(skill, data)
        })
        .filter_map(move |(skill, slot)| {
            let mut scratch = CalcOutput::default();
            let stats = SkillEvaluation {
                stats: Some(&mut scratch),
                ..SkillEvaluation::default()
            };
            evaluate_skill(env, &skill, slot, data, constants, action_speed, stats);
            scratch.number("LifeCost")
        })
}

pub(super) fn calculate(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    out: &mut CalcOutput,
    breakdown: Option<&mut StatBreakdown>,
) {
    let action_speed = out.number("ActionSpeedMod").unwrap_or(1.0);
    let full_dps_requested = breakdown.as_ref().is_none_or(|b| b.stat_key == "FullDPS");
    if let Some(main) = resolve_main_skill(env, doc, data) {
        let slot = main_group_slot(doc, &main);
        let trigger = TriggerContext {
            env,
            doc,
            data,
            constants,
            action_speed,
            defence: out,
        }
        .resolve(&main, slot);
        evaluate_skill(
            env,
            &main,
            slot,
            data,
            constants,
            action_speed,
            SkillEvaluation {
                stats: Some(out),
                breakdown: breakdown.map(|b| (doc, b)),
                trigger: trigger.as_ref(),
            },
        );
        if env.db.flag(&["EternalLife"], &EvalConfig::default()) {
            let main_cost = (!is_blasphemy_triggered(&main, data))
                .then(|| out.number("LifeCost"))
                .flatten();
            let others = other_life_costs(env, doc, data, constants, action_speed, &main);
            costs::record_eternal_life_warning(main_cost.into_iter().chain(others), out);
        }
    }

    if full_dps_requested {
        compute_full_dps(env, doc, data, constants, action_speed, out);
    }
}

#[cfg(test)]
mod tests {
    use pob_data_gen::game_data::SkillDef;

    use super::{SkillSetup, has_normal_speed};

    fn setup(data: &[(&str, f64)]) -> SkillSetup {
        SkillSetup {
            data: data.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
            ..SkillSetup::default()
        }
    }

    fn skill(cast_time: f64) -> Result<SkillDef, String> {
        serde_json::from_value(serde_json::json!({
            "id": "Test", "name": "Test", "is_support": false, "cast_time": cast_time,
            "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
            "add_skill_types": [], "exclude_skill_types": [], "levels": [],
            "quality_stats": [], "alt_quality_stats": [], "weapon_types": [], "hide_from_side_bar": false, "stat_sets": []
        }))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn only_skills_without_another_use_time_have_the_normal_speed() -> Result<(), String> {
        let normal = skill(1.0)?;
        assert!(has_normal_speed(&normal, &setup(&[])));
        assert!(has_normal_speed(&normal, &setup(&[("triggered", 1.0)])));
        for other_speed in [
            &[("timeOverride", 1.0)][..],
            &[("fixedCastTime", 1.0)],
            &[("triggered", 1.0), ("triggerRate", 2.0)],
            &[("triggered", 1.0), ("triggerTime", 2.0)],
        ] {
            assert!(!has_normal_speed(&normal, &setup(other_speed)));
        }
        let instant = skill(0.0)?;
        assert!(!has_normal_speed(&instant, &setup(&[])));
        assert!(has_normal_speed(
            &instant,
            &setup(&[("castTimeOverride", 1.0)])
        ));
        assert!(has_normal_speed(&instant, &setup(&[("triggered", 1.0)])));
        Ok(())
    }
}
