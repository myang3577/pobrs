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
mod hit_stats;
mod mechanics;
mod non_damaging;
mod outputs;
mod skill_cfg;
mod skill_stats;

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;

use crate::mod_parser::with_gem_types;

use self::dot::{DotPassInputs, SkillSummary, calculate_ailments_and_dots, cull_multiplier};
pub(super) use self::extra::{Warcries, warcries};
use self::extra::{
    apply_cast_speed_to_projectile_speed, apply_channel_hit_time, apply_corrupted_cry_mods,
    apply_projectile_speed_to_bow_damage,
};
use self::full_dps::compute_full_dps;
use self::hands::{CombinedHandStats, HandResult, PassContext, build_hand_passes};
use self::mechanics::{apply_crossbow_ammo_mods, build_enemy, unarmed_weapon};
use self::skill_cfg::{is_ranged_weapon, resolve_skill_flags, skill_cfg};
use super::items::Weapon;
use super::output::CalcOutput;
use super::setup::Env;
use super::skill::{self, MainSkill, SkillSetup};

/// Highest server tick rate in actions per second (`data.misc.ServerTickRate`).
const SERVER_TICK_RATE: f64 = 30.303_030_303_030_3;

fn prepare_skill_setup<'a>(
    env: &'a Env<'a>,
    main: &MainSkill<'_>,
    main_weapon: &Weapon,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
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
    let default_offset = if main.gem.is_none() {
        f64::from(main.default_level.saturating_sub(1))
    } else {
        0.0
    };
    let level_cfg = with_gem_types(
        base_cfg.clone(),
        main.gem.and_then(|gem| skill::gem_def(data, gem)),
    );
    let level_bonus = if main.gem.is_none() && base_setup.types.contains("SkillGrantedBySupport") {
        default_offset
    } else {
        base_db.sum(ModType::Base, &["GemLevel"], &level_cfg) + default_offset
    };
    let mut setup = skill::build(main, data, constants, level_bonus, env.gemling_quality());
    if setup.skill_flags.contains("totem") {
        let totem = skill::totems::totem_monster(main, data, constants, &base_db, level_bonus);
        setup.data.insert("totemLevel".to_owned(), totem.level);
        setup
            .data
            .insert("totemLifeMult".to_owned(), totem.life_mult);
    }
    setup.apply_scalars(&base_db);
    apply_channel_hit_time(&main.skill.id, &mut setup);
    let _ = setup.stat_set_index;
    base_db.add_list(&setup.mods);
    apply_corrupted_cry_mods(env, &mut base_db, &base_cfg);
    if setup.types.contains("Channel") {
        base_db.state.set_condition("Channelling", true);
    }
    let skill_tag = main.skill.name.replace(' ', "");
    let max_stages = base_db.sum(
        ModType::Base,
        &[&format!("Multiplier:{skill_tag}MaxStages")],
        &base_cfg,
    );
    if max_stages > 0.0 {
        let min_stage = base_db.sum(
            ModType::Base,
            &[&format!("Multiplier:{skill_tag}MinimumStage")],
            &base_cfg,
        );
        let stage = (1.0 + min_stage).max(1.0).min(max_stages);
        base_db
            .state
            .set_multiplier(&format!("{skill_tag}Stage"), stage);
        base_db.state.set_multiplier(
            &format!("{skill_tag}StageAfterFirst"),
            (stage - 1.0).clamp(0.0, (max_stages - 1.0).max(0.0)),
        );
        // The `preDamageFunc` of the skill (`act_dex.lua:1186`).
        if main.skill.id == "DetonatingArrowPlayer" {
            setup.data.insert("hitTimeMultiplier".to_owned(), stage);
            setup.data.insert("channelTimeMultiplier".to_owned(), stage);
        }
    }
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

/// Whether the skill takes its speed from the normal attack or cast time. A fixed time override,
/// a fixed cast time, and a trigger time or rate replace it (`CalcOffence.lua:2850-2868`).
fn has_normal_speed(setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    !(flag("timeOverride")
        || flag("fixedCastTime")
        || flag("triggered") && (flag("triggerTime") || flag("triggerRate")))
}

/// Whether a fixed time between hits hides the average. It applies in the normal speed branch only
/// (`CalcOffence.lua:3011`).
fn fixed_hit_time_hides_average(setup: &SkillSetup) -> bool {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    has_normal_speed(setup) && (flag("hitTimeOverride") || flag("maxHitRatePerEnemy"))
}

/// Returns `(combinesHitsWhenDualWielding, showAverage)` of the skill.
fn average_flags(setup: &SkillSetup, first: &HandResult) -> (bool, bool) {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    let fixed_hit_time = fixed_hit_time_hides_average(setup);
    (
        flag("combinesHitsWhenDualWielding"),
        flag("showAverage")
            && first.reload.is_none()
            && (!has_normal_speed(setup) || first.cooldown.is_none())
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

fn evaluate_skill(
    env: &Env,
    main: &MainSkill<'_>,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
    mut out: Option<&mut CalcOutput>,
) -> (SkillSummary, u32) {
    let unarmed = unarmed_weapon(env, constants);
    let main_weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (mut base_db, setup, level) =
        prepare_skill_setup(env, main, main_weapon, group_slot, data, constants);
    let level_def = skill::level_def(main.skill, level);
    let enemy = build_enemy(env, constants);

    let mh_cfg = skill_cfg(
        env,
        main.skill,
        &setup,
        Some(main_weapon),
        Some("MainHandAttack"),
        group_slot.map(str::to_owned),
    );
    let is_totem = skill::totems::publish_summoned(env, &setup, &mut base_db, &mh_cfg);
    costs::publish_life_cost(&mut base_db, &mh_cfg, level_def.map(|l| &l.cost));
    let is_attack = mh_cfg.flags.contains(ModFlags::ATTACK);
    let shield_attack = is_attack && setup.skill_flags.contains("shieldAttack");
    let requires_shield = setup.types.contains("RequiresShield") || shield_attack;
    // Only skills that a minion uses are exempt (`activeSkill.summonSkill`), and `pobrs` only
    // calculates player skills.
    if requires_shield && !env.gear.has_shield {
        if let Some(o) = out.as_deref_mut() {
            o.set("CombinedDPS", 0.0);
        }
        return (SkillSummary::default(), level);
    }
    let dual_wield = !shield_attack && is_dual_wield(env, &setup, main_weapon, is_attack);

    let pass_ctx = PassContext {
        env,
        db: &base_db,
        main,
        setup: &setup,
        level_def,
        group_slot,
        enemy: &enemy,
        action_speed,
        tick_rate: env.misc("ServerTickRate", SERVER_TICK_RATE),
        is_trap_or_mine: is_trap_or_mine(&setup),
    };
    let passes = build_hand_passes(&pass_ctx, main_weapon, is_attack, dual_wield, shield_attack);
    let (combines_hits, show_average) = average_flags(&setup, &passes[0]);
    let comb = hands::combine_hand_passes(&passes, combines_hits, &setup);
    let hit_rate =
        comb.hit_chance / 100.0 * comb.hit_speed.unwrap_or(comb.speed) * comb.dps_multiplier;
    let (cull_percent, cull_mult) = cull_multiplier(
        env,
        &base_db,
        &passes[0].cfg,
        comb.crit_chance,
        hit_rate,
        constants,
    );

    // The totem placement speed sets the cost per second of totem skills.
    if let Some(o) = out.as_deref_mut().filter(|_| is_totem) {
        skill::totems::record(o, env, &base_db, &passes[0].cfg, &setup, constants);
    }

    if let Some(o) = out.as_deref_mut() {
        outputs::record(
            &outputs::SkillOutputs {
                env,
                db: &base_db,
                main,
                setup: &setup,
                enemy: &enemy,
                constants,
                level_def,
                level,
                passes: &passes,
                comb: &comb,
                is_attack,
                combines_hits,
                show_average,
            },
            o,
        );
    }

    let dot_inputs = DotPassInputs {
        env,
        db: &base_db,
        cfg: &passes[0].cfg,
        setup: &setup,
        enemy: &enemy,
        constants,
        passes: &passes,
        combines_hits,
        show_average,
        average_damage: comb.average_damage,
        total_dps: comb.total_dps,
        cull_mult,
        cull_percent,
    };
    (calculate_ailments_and_dots(&dot_inputs, out), level)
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
    constants: Option<&GameConstantsBundle>,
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
    constants: Option<&GameConstantsBundle>,
) -> bool {
    main_skill_setup(env, doc, data, constants)
        .is_some_and(|(setup, _)| setup.skill_flags.contains("totem"))
}

fn main_skill_setup(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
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
    constants: Option<&GameConstantsBundle>,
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
    constants: Option<&GameConstantsBundle>,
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
    constants: Option<&GameConstantsBundle>,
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
    if has("hit") && !has("trap") && !has("mine") && !has("totem") {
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
    constants: Option<&GameConstantsBundle>,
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

pub(super) fn calculate(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    out: &mut CalcOutput,
) {
    let action_speed = out.number("ActionSpeedMod").unwrap_or(1.0);
    if let Some(main) = resolve_main_skill(env, doc, data) {
        let slot = main_group_slot(doc, &main);
        evaluate_skill(env, &main, slot, data, constants, action_speed, Some(out));
    }

    let (full_dps, full_dot_dps) = compute_full_dps(env, doc, data, constants, action_speed);
    out.set("FullDPS", full_dps);
    out.set("FullDotDPS", full_dot_dps);
}

#[cfg(test)]
mod tests {
    use super::{SkillSetup, fixed_hit_time_hides_average};

    fn setup(data: &[(&str, f64)]) -> SkillSetup {
        SkillSetup {
            data: data.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
            ..SkillSetup::default()
        }
    }

    #[test]
    fn hit_time_hides_average_only_in_normal_speed_branch() {
        assert!(fixed_hit_time_hides_average(&setup(&[(
            "hitTimeOverride",
            0.5
        )])));
        assert!(fixed_hit_time_hides_average(&setup(&[(
            "maxHitRatePerEnemy",
            0.5
        )])));
        assert!(!fixed_hit_time_hides_average(&setup(&[])));
        for speed_override in [
            &[("hitTimeOverride", 0.5), ("timeOverride", 1.0)][..],
            &[("hitTimeOverride", 0.5), ("fixedCastTime", 1.0)],
            &[
                ("hitTimeOverride", 0.5),
                ("triggered", 1.0),
                ("triggerRate", 2.0),
            ],
            &[
                ("maxHitRatePerEnemy", 0.5),
                ("triggered", 1.0),
                ("triggerTime", 2.0),
            ],
        ] {
            assert!(!fixed_hit_time_hides_average(&setup(speed_override)));
        }
    }
}
