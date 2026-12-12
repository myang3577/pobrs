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
mod hands;
mod hit;
pub(in crate::calc) mod mechanics;
mod outputs;
mod skill_cfg;
pub(in crate::calc) mod skill_stats;
mod triggers;

use std::collections::BTreeSet;

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModQueries, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use crate::mod_parser::with_gem_types;

pub(super) use self::ailments::DamagingAilmentOut;
use self::burst::{apply_repeats, apply_seals};
pub(in crate::calc) use self::costs::list_unpayable_skills;
pub(super) use self::extra::ancestral_boost::base_mods as ancestral_boost_mods;
use self::extra::calculate_minion;
pub(super) use self::extra::{Warcries, warcries};
use self::extra::{
    apply_cast_speed_to_projectile_speed, apply_corpse_explosion, apply_corrupted_cry_mods,
    apply_far_shot, apply_projectile_speed_to_damage, apply_skill_functions, has_fixed_hit_time,
    has_fixed_use_time, has_normal_speed, max_stages,
};
pub(super) use self::extra::{disable_setup, skill_disabled, weapon_disabled};
use self::full_dps::compute_full_dps;
use self::hands::{CombinedHandStats, HandResult, PassContext};
use self::hit::evaluate::{SkillEvaluation, evaluate_skill};
use self::mechanics::{apply_crossbow_ammo_mods, build_enemy, is_self_cast, unarmed_weapon};
use self::skill_cfg::{is_ranged_weapon, resolve_skill_flags, skill_cfg};
use self::triggers::TriggerContext;
use super::items::Weapon;
use super::output::CalcOutput;
use super::setup::Env;
use super::skill::extra_skill_mods;
use super::skill::minions::{Minion, list_entry_mod};
use super::skill::{self, MainSkill, SkillSetup};
use super::{OtherWeaponSet, Poe2GameData};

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
    let level = resolve_skill(env, &supported, group_slot, data, constants).level;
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
    setup.mods.extend(extra_skill_mods(&base_db, &base_cfg));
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
    base_db.add_list(&skill::support_color_mods(main, data, &base_db));
    apply_minion_damage(&mut base_db, &base_cfg);
    apply_cast_speed_to_projectile_speed(&mut base_db);
    apply_projectile_speed_to_damage(&mut base_db);
    apply_far_shot(&mut base_db, &setup);
    apply_barrage_repeats(&mut base_db, &setup, &base_cfg);
    apply_repeats(
        &mut base_db,
        &base_cfg,
        &setup.types,
        env.config.text("repeatMode"),
    );
    // Upstream gives the bonuses of seals to the main skill of the player (`CalcOffence.lua:1454`).
    if !env.is_minion {
        apply_seals(
            &mut base_db,
            &base_cfg,
            main.skill.cast_time,
            &mut setup.data,
        );
    }
    let level = skill::gem_level(
        main.skill,
        main.gem,
        level_bonus + setup.support_level_bonus,
    );
    (base_db, setup, level)
}

/// A skill of the player, without a trigger.
pub(super) struct ResolvedSkill {
    pub setup: SkillSetup,
    /// Effective level of the skill.
    pub level: u32,
    pub cfg: EvalConfig,
    /// Whether the player cannot use the skill with its weapon.
    pub disabled: bool,
    /// Whether the skill has stages.
    pub has_stages: bool,
}

/// Resolves the active skill `main` of the player.
pub(super) fn resolve_skill(
    env: &Env,
    main: &MainSkill<'_>,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> ResolvedSkill {
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (db, setup, level) = prepare_skill_setup(env, main, weapon, group_slot, data, constants);
    let cfg = skill_cfg(
        env,
        main.skill,
        &setup,
        Some(weapon),
        Some("MainHandAttack"),
        group_slot.map(str::to_owned),
    );
    let has_stages = max_stages(main, &db, &cfg).is_some();
    let disabled = skill_disabled(main.skill, &setup, env);
    ResolvedSkill {
        setup,
        level,
        cfg,
        disabled,
        has_stages,
    }
}

/// Adds the increases of minion damage that also affect the player (`CalcOffence.lua:1017-1027`).
fn apply_minion_damage(db: &mut ModDB<'_>, cfg: &EvalConfig) {
    if !db.flag(&["MinionDamageAppliesToPlayer"], cfg) {
        return;
    }
    let share = db.max_val(&["ImprovedMinionDamageAppliesToPlayer"], cfg);
    let share = share.unwrap_or(100.0) / 100.0;
    let increases: Vec<Mod> = db
        .tabulate(Some(ModType::List), &["MinionModifier"], cfg)
        .into_iter()
        .filter_map(|entry| list_entry_mod(&*db, entry.source_mod, cfg, ""))
        .filter(|modifier| modifier.name == "Damage" && modifier.mod_type == ModType::Inc)
        .filter_map(|mut modifier| {
            let value = modifier.value.as_number()?;
            modifier.value = ModValue::Number(value * share);
            Some(modifier)
        })
        .collect();
    db.add_list(&increases);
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

/// Returns `(combinesHitsWhenDualWielding, showAverage)` of the skill. A fixed hit time hides the
/// average in the normal speed branch only (`CalcOffence.lua:3011`).
fn average_flags(main: &MainSkill<'_>, setup: &SkillSetup, first: &HandResult) -> (bool, bool) {
    let flag = |name: &str| setup.data.get(name).is_some_and(|v| *v != 0.0);
    let normal_speed = has_normal_speed(main.skill, setup);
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
pub(super) fn resolve_main_skill<'a>(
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
    main.gem?;
    let group = skill::active_skill_set(doc)?
        .groups
        .get(skill::main_group_index(doc)?)?;
    group.slot.as_deref()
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

pub(super) fn main_skill_setup(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Option<(SkillSetup, EvalConfig)> {
    let main = resolve_main_skill(env, doc, data)?;
    let slot = main_group_slot(doc, &main);
    let mut resolved = resolve_skill(env, &main, slot, data, constants);
    if resolved.disabled {
        disable_setup(&mut resolved.setup);
    }
    Some((resolved.setup, resolved.cfg))
}

/// Whether any enabled active skill of the build is a totem skill (`CalcPerform.lua:1281-1303`).
fn any_active_skill_is_totem(doc: &BuildDocument, data: &GameDataBundle) -> bool {
    skill::enabled_groups(doc).any(|group| {
        skill::group_active_skills(group, data).any(|main| skill::totems::is_totem(&main, data))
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
    if !env.mode.combat() {
        return;
    }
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
    let disabled = skill_disabled(main.skill, &setup, env);
    apply_use_conditions(env, &setup, disabled);
    if any_active_skill_is_totem(doc, data) {
        publish_totems_summoned(env, &main, data, constants, out);
    }
}

/// Whether the user of a skill with `flags` uses it in person: it is not triggered, and not a
/// trap, a mine, or a totem. Only `skillData.triggered` counts. The `Triggered` skill type, which
/// meta supports add, does not (`CalcPerform.lua:378`). Non-minion on-death skills get the value
/// at `:1417`.
fn used_in_person(setup: &SkillSetup, flags: &BTreeSet<String>) -> bool {
    let has = |flag: &str| flags.contains(flag);
    let set = |key: &str| setup.data.get(key).is_some_and(|v| *v != 0.0);
    let triggered = set("triggered") || (set("triggeredOnDeath") && !has("minion"));
    !triggered && !has("trap") && !has("mine") && !has("totem")
}

/// Sets the conditions that the use of a skill with `setup` gives its user
/// (`CalcPerform.lua:378-383`, `418`, and `445-462`).
fn apply_use_conditions(env: &mut Env, setup: &SkillSetup, disabled: bool) {
    if !env.mode.combat() {
        return;
    }
    // A disabled skill has no flags and no skill data upstream, but it keeps its skill types
    // (`CalcActiveSkill.lua:731`).
    let flags = if disabled {
        BTreeSet::new()
    } else {
        resolve_skill_flags(setup, env.gear.weapon.as_ref())
    };
    let has = |flag: &str| flags.contains(flag);
    let uses = disabled || used_in_person(setup, &flags);
    let in_person = !has("trap") && !has("mine") && !has("totem");
    let hits = has("hit") && !has("fakeHit") && in_person;
    let totem_hits = has("totem") && has("hit");
    let used_type = |skill_type: &str| uses && setup.types.contains(skill_type);
    for (condition, met) in [
        ("AttackedRecently", uses && has("attack")),
        ("CastSpellRecently", uses && !has("attack") && has("spell")),
        ("Channelling", used_type("Channel")),
        ("UsedMovementSkillRecently", used_type("Movement")),
        ("UsedVaalSkillRecently", used_type("Vaal")),
        ("HitRecently", hits),
        ("HitSpellRecently", hits && has("spell")),
        ("HaveTotem", has("totem")),
        ("SummonedTotemRecently", has("totem")),
        ("TotemsHitRecently", totem_hits),
        ("TotemsSpellHitRecently", totem_hits && has("spell")),
    ] {
        if met {
            env.db.state.set_condition(condition, true);
        }
    }
}

/// Sets the conditions that its skill gives a minion.
pub(super) fn apply_minion_skill_conditions(env: &mut Env, setup: &SkillSetup) {
    apply_use_conditions(env, setup, false);
    if !env.mode.combat() {
        return;
    }
    let state = &mut env.db.state;
    // Every skill of a minion is a minion skill (`CalcActiveSkill.lua:1194`).
    if !setup.skill_flags.contains("duration") {
        state.set_condition("UsedMinionSkillRecently", true);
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

pub(super) fn calculate(
    env: &Env,
    doc: &BuildDocument,
    other_set: OtherWeaponSet<'_>,
    out: &mut CalcOutput,
    breakdown: Option<&mut StatBreakdown>,
    queries: &mut ModQueries<'_>,
) {
    let Poe2GameData {
        data, constants, ..
    } = other_set.game;
    let action_speed = out.number("ActionSpeedMod").unwrap_or(1.0);
    let full_dps_requested = breakdown.as_ref().is_none_or(|b| b.stat_key == "FullDPS");
    if let Some(main) = resolve_main_skill(env, doc, data) {
        let slot = main_group_slot(doc, &main);
        if breakdown.is_none() && main.gem.is_some() {
            out.skill_choices = Some(skill::skill_choices(env, &main, slot, doc, data, constants));
        }
        let minion = breakdown
            .is_none()
            .then(|| Minion::new(env, &main, main.gem, slot, doc, data, constants))
            .flatten();
        let trigger = TriggerContext {
            env,
            doc,
            data,
            constants,
            action_speed,
            defence: out,
        }
        .resolve(&main, slot);
        let (player_queries, minion_queries) = queries.split(minion.is_some());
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
                queries: player_queries,
            },
        );
        if let Some(mut minion) = minion {
            let mut minion_out = CalcOutput::default();
            minion.apply_buffs(env);
            calculate_minion(
                &mut minion,
                doc,
                data,
                constants,
                true,
                &mut minion_out,
                minion_queries,
            );
            crate::calc::buffs::effect_lists::add_minion_lists(&minion.env, &mut minion_out);
            out.add_minion(&minion_out);
            if let Some(limit) = minion.limit {
                out.set("ActiveMinionLimit", limit);
            }
        }
        if env.db.flag(&["EternalLife"], &EvalConfig::default()) {
            costs::record_eternal_life_warning((env, doc, other_set), &main, action_speed, out);
        }
    }

    queries.run_without_skill(&env.db, &env.enemy_db);

    if full_dps_requested {
        compute_full_dps(env, doc, other_set, action_speed, out);
    }
}
