//! Minion actors of support-granted skills (`CalcActiveSkill.lua:955-1030`, `CalcPerform.lua`
//! `initMinionModDB`, and `Calcs.lua:362-373`). The minion uses the player offence calculation
//! with its own modifiers and weapon.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, MinionDef, SkillDef};

use crate::calc::items::{Gear, WEAPON_DAMAGE, Weapon};
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use crate::calc::skill::minions::{minion_level, minion_modifiers};

/// Critical damage bonus that player minions have besides the monster constant
/// (`data.playerMinionIntrinsicStats`, `Misc.lua:283-288`).
const MINION_INTRINSIC_CRIT_BONUS: f64 = 70.0;

/// A minion and the first skill that it uses.
pub(in crate::calc::offence) struct MinionActor<'a> {
    pub env: Env,
    pub skill: &'a SkillDef,
}

/// True for tags that read a stat or condition of the player that owns the minion.
fn reads_parent(tag: &ModTag) -> bool {
    match tag {
        ModTag::PerStat(t) => t.actor.as_deref() == Some("parent"),
        ModTag::ActorCondition { actor, .. } => actor.as_deref() == Some("parent"),
        _ => false,
    }
}

/// Replaces a modifier that reads the player with its value for the current player.
fn resolve_parent(env: &Env, m: Mod) -> Mod {
    if !m.tags.iter().any(reads_parent) {
        return m;
    }
    let mut plain = m.clone();
    plain.tags.retain(|tag| !reads_parent(tag));
    let cfg = EvalConfig {
        flags: m.flags,
        keyword_flags: m.keyword_flags,
        ..EvalConfig::default()
    };
    let (name, kind) = (m.name.clone(), m.mod_type);
    let mut probe = ModDB::new();
    probe.state.actors.insert("parent".to_owned(), &env.db);
    probe.add_mod(m);
    let value = if kind == ModType::More {
        (probe.more(&[&name], &cfg) - 1.0) * 100.0
    } else {
        probe.sum(kind, &[&name], &cfg)
    };
    plain.value = ModValue::Number(value);
    plain
}

/// `Allies in your Presence` modifiers of the player, which apply to the minions
/// (`CalcPerform.lua:3195-3210`).
fn ally_auras(env: &Env) -> Vec<Mod> {
    let entries = env
        .db
        .tabulate(Some(ModType::List), &["ExtraAura"], &EvalConfig::default());
    entries
        .iter()
        .filter_map(|entry| match &entry.value {
            ModValue::ListEntry(outer) => match outer.get("mod") {
                Some(ModValue::Text(json)) => serde_json::from_str(json).ok(),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Base modifiers of a minion (`initMinionModDB`).
fn base_mods(minion: &MinionDef, constants: &GameConstantsBundle) -> Vec<Mod> {
    let base = |name: &str, value: f64| Mod::number(name, ModType::Base, value).with_source("Base");
    let crit_bonus = constants
        .monster_constants
        .get("base_critical_hit_damage_bonus")
        .copied()
        .unwrap_or_default()
        + MINION_INTRINSIC_CRIT_BONUS;
    vec![
        base("CritMultiplier", crit_bonus),
        base("CritChanceCap", 100.0),
        base("FireResist", minion.fire_resist),
        base("ColdResist", minion.cold_resist),
        base("LightningResist", minion.lightning_resist),
        base("ChaosResist", minion.chaos_resist),
        base("ProjectileCount", 1.0),
        Mod::flag("CannotBeEvaded").with_source("Base"),
    ]
}

/// Weapon of a minion: its base damage at `level`, spread around the average
/// (`CalcActiveSkill.lua:984-1030`).
fn minion_weapon(minion: &MinionDef, level: u32, constants: &GameConstantsBundle) -> Weapon {
    let table = constants
        .monster_stat_at_level("monsterAllyDamageTable", level)
        .unwrap_or_default()
        .floor();
    let mut damage = table * minion.damage;
    if !minion.base_damage_ignores_attack_speed {
        damage *= minion.attack_time;
    }
    let physical = (
        (damage * (1.0 - minion.damage_spread)).round(),
        (damage * (1.0 + minion.damage_spread)).round(),
    );
    let mut damages = vec![(0.0, 0.0); WEAPON_DAMAGE.len()];
    damages[0] = physical;
    Weapon {
        kind: "None".to_owned(),
        damage: damages,
        crit_chance: minion.crit_chance.unwrap_or_default(),
        attack_rate: 1.0 / minion.attack_time,
        range: 0.0,
        reload_time: None,
        accuracy: 0.0,
    }
}

/// Copies the enemy modifiers and state, which the minion fights as well.
fn enemy_copy(env: &Env) -> ModDB<'static> {
    let mut db = ModDB::new();
    db.add_db(&env.enemy_db);
    db.state
        .conditions
        .clone_from(&env.enemy_db.state.conditions);
    db.state
        .multipliers
        .clone_from(&env.enemy_db.state.multipliers);
    db.state.stats.clone_from(&env.enemy_db.state.stats);
    db
}

/// Builds the minion that a skill with `setup` at `skill_level` summons. `None` when the skill
/// summons no known minion or the minion has no skill.
pub(in crate::calc::offence) fn minion_actor<'a>(
    env: &Env,
    summon: &SkillDef,
    setup: &SkillSetup,
    skill_level: u32,
    data: &'a GameDataBundle,
    constants: &GameConstantsBundle,
) -> Option<MinionActor<'a>> {
    let minion = data.minions.get(summon.minion_list.first()?)?;
    let skill = data.skill_by_id(minion.skill_list.first()?)?;
    let level = minion_level(setup, skill_level, constants);
    let mut db = ModDB::new();
    db.state.set_multiplier("Level", f64::from(level));
    db.add_list(&base_mods(minion, constants));
    let mods = minion_modifiers(env, setup)
        .into_iter()
        .chain(ally_auras(env));
    for m in mods {
        db.add_mod(resolve_parent(env, m));
    }
    let gear = Gear {
        weapon: Some(minion_weapon(minion, level, constants)),
        ..Gear::default()
    };
    let actor = Env {
        db,
        enemy_db: enemy_copy(env),
        level,
        enemy_level: env.enemy_level,
        config: env.config.clone(),
        gear,
        warcries: env.warcries,
        misc: env.misc.clone(),
        game_constants: env.game_constants.clone(),
        ..Env::default()
    };
    Some(MinionActor { env: actor, skill })
}
