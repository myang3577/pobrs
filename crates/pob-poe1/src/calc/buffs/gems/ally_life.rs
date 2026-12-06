//! Summoned minion counting (`Condition:OnlyMinion`) and defensive ally minion life pools
//! (`CalcPerform.lua:1278-1295, 1476-1546, 3779-3870`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::MinionDef;

use super::buff_effect::{SkillBuffSetup, build_skill_buff_setup, skill_cfg};
use super::{GemEffect, GemGroup, guardian, link_supports};
use crate::calc::buffs::stat_map::convert_static_mods;
use crate::calc::modlib::{self, round, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Defensive ally life pool backed by a summoned minion (`CalcPerform.lua:1279-1285`).
#[derive(Clone, Copy)]
struct AllyPoolDef {
    life: &'static str,
    redirect: &'static str,
    source: &'static str,
    limit: Option<&'static str>,
}

const COMPANIONSHIP_POOL: AllyPoolDef = AllyPoolDef {
    life: "TotalMinionLife",
    redirect: "takenFromMinionBeforeYou",
    source: "Minion",
    limit: None,
};

const ALLY_REDIRECTS: [&str; 7] = [
    "takenFromMinionBeforeYou",
    "takenFromRadianceSentinelBeforeYou",
    "takenFromSpectresBeforeYou",
    "takenFromTotemsBeforeYou",
    "takenFromVaalRejuvenationTotemsBeforeYou",
    "takenFromVoidSpawnBeforeYou",
    "takenFromStoneGolemBeforeYou",
];

fn skill_life_pool(skill_name: &str) -> Option<AllyPoolDef> {
    match skill_name {
        "Summon Sentinel of Radiance" => Some(AllyPoolDef {
            life: "TotalRadianceSentinelLife",
            redirect: "takenFromRadianceSentinelBeforeYou",
            source: "Sentinel of Radiance",
            limit: None,
        }),
        "Summon Void Spawn" => Some(AllyPoolDef {
            life: "TotalVoidSpawnLife",
            redirect: "takenFromVoidSpawnBeforeYou",
            source: "Void Spawns",
            limit: Some("ActiveVoidSpawnLimit"),
        }),
        "Summon Stone Golem of Safeguarding" => Some(AllyPoolDef {
            life: "TotalStoneGolemLife",
            redirect: "takenFromStoneGolemBeforeYou",
            source: "Stone Golem",
            limit: None,
        }),
        _ => None,
    }
}

/// Active-limit stat name of a minion type (`Data/Minions.lua` `limit` field).
fn minion_limit_stat(minion_id: &str) -> Option<&'static str> {
    match minion_id {
        "RaisedZombie" => Some("ActiveZombieLimit"),
        "SummonedChaosGolem"
        | "SummonedFlameGolem"
        | "SummonedIceGolem"
        | "SummonedLightningGolem"
        | "SummonedStoneGolem"
        | "SummonedCarrionGolem" => Some("ActiveGolemLimit"),
        "SummonedRagingSpirit" => Some("ActiveRagingSpiritLimit"),
        "SummonedSpectralWolf" => Some("ActiveWolfLimit"),
        "SummonedSpectralTiger" => Some("ActiveTigerLimit"),
        "RaisedSkeleton"
        | "RaisedSkeletonCaster"
        | "RaisedSkeletonMeleeVaal"
        | "RaisedSkeletonArcherVaal"
        | "RaisedSkeletonArcher" => Some("ActiveSkeletonLimit"),
        "SpiderMinion" => Some("ActiveSpiderLimit"),
        "AnimatedWeapon" | "UniqueAnimatedWeapon" => Some("ActiveAnimatedWeaponLimit"),
        "SummonedPhantasm" => Some("ActivePhantasmLimit"),
        "AxisEliteSoldierHeraldOfLight" => Some("ActiveSentinelOfPurityLimit"),
        "HolyLivingRelic" => Some("ActiveHolyRelicLimit"),
        "AxisEliteSoldierDominatingBlow" | "AxisEliteSoldierDominatingBlowVaal" => {
            Some("ActiveSentinelOfDominanceLimit")
        }
        "AbsolutionTemplarJudge" | "AbsolutionTemplarJudgeVaal" => {
            Some("ActiveSentinelOfAbsolutionLimit")
        }
        "RhoaUniqueSummoned" | "SnakeSpitUniqueSummoned" | "DropBearUniqueSummoned" => {
            Some("ActiveBeastMinionLimit")
        }
        "SummonedReaper" => Some("ActiveReaperLimit"),
        "SummonedArbalists" => Some("ActiveArbalistLimit"),
        "VoidSpawn" => Some("ActiveVoidSpawnLimit"),
        "LivingLightningMinion" => Some("ActiveLivingLightningLimit"),
        "HolyStrikeMinion" => Some("ActiveHolyStrikeMinionLimit"),
        "Hiveborn" => Some("ActiveHivebornLimit"),
        "ShamblingUndead" => Some("ShamblingUndeadLimit"),
        _ => None,
    }
}

#[derive(Default)]
struct MinionCounts {
    total: f64,
    non_vaal: f64,
    permanent: f64,
}

fn eval_minion_limit(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    limit_stat: &str,
) -> f64 {
    let global = EvalConfig::default();
    if let Some(over) = env
        .db
        .override_val(&[limit_stat], &global)
        .and_then(|v| v.as_number())
    {
        return over.floor();
    }
    let (linked, types) = link_supports(&group.supports, active.skill);
    let cfg = skill_cfg(active, &types, group.slot.as_deref());
    let setup = build_skill_buff_setup(env, active, &linked, &types, &cfg, env.constants);
    (modlib::value(&setup.skill_db, &cfg, limit_stat)
        * setup.skill_db.more(&["ActiveMinionLimit"], &cfg))
    .floor()
}

fn count_active_minions(
    env: &mut Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    counts: &mut BTreeMap<String, MinionCounts>,
    out: &mut Poe1CalcOutput,
) -> bool {
    let (_, types) = link_supports(&group.supports, active.skill);
    let damageable = types.contains("CreatesMinion") && !types.contains("MinionsAreUndamagable");
    let is_vaal = types.contains("Vaal");
    let is_perm = active
        .skill
        .stat_sets
        .first()
        .is_some_and(|s| s.base_flags.iter().any(|f| f == "permanentMinion"));
    for minion_id in &active.skill.minion_list {
        let Some(minion) = env.data.minions.get(minion_id) else {
            continue;
        };
        if minion.hostile {
            continue;
        }
        let limit_stat = minion_limit_stat(minion_id);
        let count = limit_stat.map_or(1.0, |stat| {
            let c = eval_minion_limit(env, active, group, stat);
            let max_c = c.max(out.stat(stat));
            out.set(stat, max_c);
            env.db.state.set_stat(stat, max_c);
            c
        });
        let key =
            limit_stat.map_or_else(|| format!("{}:{minion_id}", active.skill.id), str::to_owned);
        let entry = counts.entry(key).or_default();
        entry.total = entry.total.max(count);
        if !is_vaal {
            entry.non_vaal = entry.non_vaal.max(count);
        }
        if is_perm {
            entry.permanent = entry.permanent.max(count);
        }
    }
    damageable
}

/// Counts enabled summoned minions and sets `Condition:OnlyMinion`,
/// `Condition:HaveDamageableMinion`, and summoned minion multipliers (`CalcPerform.lua:1476-1546`).
pub(in crate::calc) fn count_summoned_minions(
    env: &mut Env<'_>,
    groups: &[GemGroup<'_>],
    out: &mut Poe1CalcOutput,
) {
    let mut counts: BTreeMap<String, MinionCounts> = BTreeMap::new();
    let mut have_damageable = false;
    for group in groups {
        for active in &group.actives {
            have_damageable |= count_active_minions(env, active, group, &mut counts, out);
        }
    }
    if have_damageable {
        env.db.state.set_condition("HaveDamageableMinion", true);
    }
    let mut summoned = 0.0;
    for entry in counts.values() {
        summoned += entry.total;
        add_combat_mult(env, "Multiplier:SummonedMinion", entry.total);
        if entry.non_vaal > 0.0 {
            add_combat_mult(env, "Multiplier:NonVaalSummonedMinion", entry.non_vaal);
        }
        if entry.permanent > 0.0 {
            add_combat_mult(env, "Multiplier:PermanentMinion", entry.permanent);
        }
    }
    let override_count = env
        .config
        .input_number("multiplierSummonedMinion")
        .filter(|&v| v != 0.0);
    let effective = override_count.unwrap_or(summoned);
    env.db
        .state
        .set_condition("OnlyMinion", (effective - 1.0).abs() < f64::EPSILON);
}

fn add_combat_mult(env: &mut Env<'_>, name: &str, value: f64) {
    env.db.add_mod(
        Mod::number(name, ModType::Base, value)
            .with_source("Config")
            .with_tag(ModTag::condition("Combat")),
    );
}

fn resolve_minion_level(env: &Env<'_>, setup: &SkillBuffSetup<'_>, cfg: &EvalConfig) -> u32 {
    let level_req = setup.active.level_def().map_or(1, |l| l.level_requirement);
    minion_level(env, &setup.skill_db, cfg, level_req, &setup.stats)
}

/// Level of the minion of a summoning skill with `skill_db` (`CalcActiveSkill.lua:754-758`).
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "minion level is clamped to 1..=100"
)]
pub(in crate::calc) fn minion_level(
    env: &Env<'_>,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    level_req: u32,
    stats: &BTreeMap<String, f64>,
) -> u32 {
    if skill_data_flag(skill_db, cfg, "minionLevelIsEnemyLevel") {
        return env.enemy_level.clamp(1, 100);
    }
    let fallback = skill_data_num(skill_db, cfg, "minionLevel")
        .map_or(level_req, |v| v.clamp(1.0, 100.0) as u32);
    if let Some(&cap) = stats.get("minion_actor_level_is_user_level_up_to_maximum") {
        let char_lvl = f64::from(env.doc.meta.level);
        return char_lvl.min(cap).clamp(1.0, 100.0) as u32;
    }
    if let Some(cap) = skill_data_num(skill_db, cfg, "minionLevelIsPlayerLevel") {
        let char_lvl = f64::from(env.doc.meta.level);
        return char_lvl.min(cap).clamp(1.0, 100.0) as u32;
    }
    if skill_data_flag(skill_db, cfg, "minionLevelIsPlayerLevel") {
        return env.doc.meta.level.clamp(1, 100);
    }
    fallback.clamp(1, 100)
}

fn unpack_minion_modifier(
    db: &dyn ModStore,
    mut source_mod: Mod,
    cfg: &EvalConfig,
    minion_id: &str,
) -> Option<Mod> {
    let ModValue::ListEntry(fields) = &source_mod.value else {
        return None;
    };
    if let Some(ModValue::Text(only_type)) = fields.get("type")
        && only_type != minion_id
    {
        return None;
    }
    let ModValue::Text(payload) = fields.get("mod")? else {
        return None;
    };
    let mut inner: Mod = serde_json::from_str(payload).ok()?;
    if !source_mod.tags.is_empty() {
        source_mod.value = inner.value;
        inner.value = db.eval_mod(&source_mod, cfg)?;
    }
    Some(inner)
}

/// Modifiers of `MinionModifier` lists in `skill_db` for the minion `minion_id`
/// (`addMinionModifiers`, `CalcPerform.lua:1270-1276`).
pub(in crate::calc) fn collect_minion_modifiers(
    env: &Env<'_>,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    minion_id: &str,
) -> Vec<Mod> {
    let mut view = ModDB::with_parent(skill_db);
    view.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    view.tabulate(Some(ModType::List), &["MinionModifier"], cfg)
        .into_iter()
        .filter_map(|entry| unpack_minion_modifier(&view, entry.source_mod, cfg, minion_id))
        .collect()
}

/// Computes one minion's maximum life (`initMinionModDB`, `doActorAttribsConditions`,
/// `doActorLifeMana` in `CalcPerform.lua`).
fn compute_minion_life(
    env: &Env<'_>,
    setup: &SkillBuffSetup<'_>,
    cfg: &EvalConfig,
    minion_id: &str,
    minion: &MinionDef,
    constants: &GameConstantsBundle,
) -> f64 {
    let level = resolve_minion_level(env, setup, cfg);
    let table = constants
        .monster_stat_at_level("monsterAllyLifeTable", level)
        .unwrap_or(0.0);
    let mut minion_db = ModDB::new();
    minion_db.state.set_multiplier("Level", f64::from(level));
    minion_db.add_mod(
        Mod::number("Life", ModType::Base, (table * minion.life).floor()).with_source("Base"),
    );
    minion_db.add_list(&convert_static_mods(&minion.mod_list, "Minion"));
    if minion_id == "AnimatedArmour" {
        minion_db.add_list(&guardian::item_set_mods(
            env,
            setup.active.skill_minion_item_set,
        ));
    }
    let str_pct = env.db.sum(
        ModType::Base,
        &["StrengthAddedToMinions"],
        &EvalConfig::default(),
    );
    if str_pct > 0.0 {
        let player_str = env.db.state.stats.get("Str").copied().unwrap_or(0.0);
        minion_db.add_mod(
            Mod::number("Str", ModType::Base, round(player_str * str_pct / 100.0))
                .with_source("Player"),
        );
    }
    for m in collect_minion_modifiers(env, &setup.skill_db, cfg, minion_id) {
        minion_db.add_mod(m);
    }
    finalize_minion_life(&mut minion_db)
}

fn finalize_minion_life(minion_db: &mut ModDB<'_>) -> f64 {
    let cfg = EvalConfig::default();
    for attr in ["Str", "Dex", "Int"] {
        let val = round(modlib::value(minion_db, &cfg, attr)).max(0.0);
        minion_db.state.set_stat(attr, val);
    }
    let no_str = minion_db.flag(
        &[
            "NoAttributeBonuses",
            "NoStrengthAttributeBonuses",
            "NoStrBonusToLife",
        ],
        &cfg,
    );
    if !no_str {
        let str_val = minion_db.state.stats.get("Str").copied().unwrap_or(0.0);
        if str_val > 0.0 {
            minion_db.add_mod(
                Mod::number("Life", ModType::Base, (str_val / 2.0).floor()).with_source("Strength"),
            );
        }
    }
    if minion_db.flag(&["ChaosInoculation"], &cfg) {
        return 1.0;
    }
    if let Some(over) = minion_db
        .override_val(&["Life"], &cfg)
        .and_then(|v| v.as_number())
    {
        return over;
    }
    let base = minion_db.sum(ModType::Base, &["Life"], &cfg);
    let inc = minion_db.sum(ModType::Inc, &["Life"], &cfg);
    let more = minion_db.more(&["Life"], &cfg);
    let conv = minion_db.sum(ModType::Base, &["LifeConvertToEnergyShield"], &cfg);
    round(base * (1.0 + inc / 100.0) * more * (1.0 - conv / 100.0)).max(1.0)
}

fn selected_minion_id<'a>(active: &'a GemEffect<'a>) -> Option<&'a str> {
    active.skill.minion_list.first().map(String::as_str)
}

fn pools_for_skill(
    env: &Env<'_>,
    skill_name: &str,
    has_companionship: bool,
) -> (Vec<AllyPoolDef>, Option<String>) {
    let cfg = EvalConfig::default();
    let skill_pool = skill_life_pool(skill_name);
    let mut pools: Vec<AllyPoolDef> = skill_pool.into_iter().collect();
    let mut share_flag = None;
    if has_companionship {
        let comp_active = env
            .db
            .sum(ModType::Base, &[COMPANIONSHIP_POOL.redirect], &cfg)
            != 0.0;
        if let Some(sp) = skill_pool
            && comp_active
            && env.db.sum(ModType::Base, &[sp.redirect], &cfg) != 0.0
        {
            pools = vec![COMPANIONSHIP_POOL];
            share_flag = Some(format!("MinionLifeShares{}", sp.life));
        } else {
            pools.push(COMPANIONSHIP_POOL);
        }
    }
    (pools, share_flag)
}

fn collect_skill_ally_pools(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    constants: &GameConstantsBundle,
    out: &Poe1CalcOutput,
    calculated: &mut BTreeSet<&'static str>,
    additions: &mut Vec<Mod>,
) {
    let (linked, types) = link_supports(&group.supports, active.skill);
    if types.contains("MinionsAreUndamagable") {
        return;
    }
    let Some(minion_id) = selected_minion_id(active) else {
        return;
    };
    let Some(minion) = env.data.minions.get(minion_id) else {
        return;
    };
    let cfg = skill_cfg(active, &types, group.slot.as_deref());
    let setup = build_skill_buff_setup(env, active, &linked, &types, &cfg, Some(constants));
    let has_companionship = setup
        .support_globals
        .iter()
        .any(|(m, _)| m.name == COMPANIONSHIP_POOL.redirect);
    let (pools, share_flag) = pools_for_skill(env, &active.skill.name, has_companionship);
    if let Some(flag_name) = share_flag {
        additions.push(Mod::flag(&flag_name).with_source("Companionship"));
    }
    let global = EvalConfig::default();
    let mut cached_life = None;
    for pool in pools {
        if calculated.contains(pool.life)
            || env.db.sum(ModType::Base, &[pool.redirect], &global) == 0.0
            || env.db.override_val(&[pool.life], &global).is_some()
        {
            continue;
        }
        let life = *cached_life.get_or_insert_with(|| {
            compute_minion_life(env, &setup, &cfg, minion_id, minion, constants)
        });
        let count = pool.limit.map_or(1.0, |lim| {
            let from_out = out.stat(lim);
            if from_out > 0.0 {
                from_out
            } else {
                modlib::value(&setup.skill_db, &cfg, lim)
            }
        });
        additions
            .push(Mod::number(pool.life, ModType::Base, life * count).with_source(pool.source));
        calculated.insert(pool.life);
    }
}

/// Computes defensive ally minion life pools (`TotalMinionLife`, `TotalRadianceSentinelLife`,
/// etc.) and adds them as `BASE` modifiers on `env.db` (`CalcPerform.lua:3779-3870`).
pub(in crate::calc) fn apply_ally_life_pools(
    env: &mut Env<'_>,
    groups: &[GemGroup<'_>],
    out: &Poe1CalcOutput,
) {
    let global = EvalConfig::default();
    if env.db.sum(ModType::Base, &ALLY_REDIRECTS, &global) == 0.0 {
        return;
    }
    let Some(constants) = env.constants else {
        return;
    };
    let mut calculated: BTreeSet<&'static str> = BTreeSet::new();
    let mut additions: Vec<Mod> = Vec::new();
    for group in groups {
        for active in &group.actives {
            collect_skill_ally_pools(
                env,
                active,
                group,
                constants,
                out,
                &mut calculated,
                &mut additions,
            );
        }
    }
    for m in additions {
        env.db.add_mod(m);
    }
}
