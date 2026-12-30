//! Minions that active skills summon (`CalcActiveSkill.lua:928-1211` and
//! `CalcPerform.lua:1117-1251`). A minion is an actor with its own modifiers and weapon, which the
//! calculations of the player also calculate.

mod base;
mod buffs;
mod items;
mod kind;
mod party;
pub(in crate::calc) mod stats;
#[cfg(test)]
mod tests;
mod umbral_well;

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::{Poe2Constants, register_high_precision_mods};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::{MainSkill, MinionUse, enabled_groups, group_active_skills};
use crate::calc::breakdown::calcs::defense::hit_pool;
use crate::calc::config::equipment::weapon_conditions;
use crate::calc::offense::{ResolvedSkill, apply_minion_skill_conditions, resolve_skill};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::{defense, ehp};
pub(in crate::calc) use base::minion_level;
pub(in crate::calc) use buffs::{
    MinionBuff, MinionCastBuffs, inner_mods, list_entry_mod, listed_mods, minion_modifiers,
};
use kind::MinionSkill;
pub(in crate::calc) use kind::{
    MinionKind, Origin, RaisedMinions, minion_kind, minion_kinds, minion_skill, minion_skills,
    stat_set_index,
};
pub(in crate::calc) use party::{PartyMinionBuff, PartyMinionBuffs, PartyRule};
pub(in crate::calc) use umbral_well::apply_umbral_souls;

/// A minion and the skill that it uses.
pub(in crate::calc) struct Minion<'a> {
    pub env: Env<'a>,
    pub kind: MinionKind<'a>,
    /// How many of the minions can be active. `None` for a minion without a limit.
    pub limit: Option<f64>,
    /// Umbral Well replaces the minions with Umbral Souls, so they deal no damage.
    pub umbral_well: bool,
    /// Share of hits that Loyalty makes the minion take before the player
    /// (`skillData.loyaltyRedirect`).
    pub loyalty_redirect: Option<f64>,
    skill: MinionSkill<'a>,
    summon: &'a SkillDef,
    summon_types: BTreeSet<String>,
    group_gems: &'a [GemSpec],
}

impl<'a> Minion<'a> {
    /// The minion that the skill `summon` of the player `env` summons. `gem` selects the minion,
    /// its skill, and its items. `level_env` is the environment of the main skill. `None` when the
    /// skill summons no known minion.
    pub(in crate::calc) fn new(
        (env, level_env): (&'a Env<'a>, &Env),
        summon: &MainSkill<'a>,
        gem: Option<&GemSpec>,
        slot: Option<&str>,
        doc: &BuildDocument,
        data: &'a GameDataBundle,
        constants: &Poe2Constants,
    ) -> Option<Self> {
        let choice = gem.map(|gem| &gem.minion);
        let kind = minion_kind(env, summon.skill, choice, data)?;
        let resolved = resolve_skill(env, summon, slot, data, constants);
        if resolved.disabled {
            return None;
        }
        let skill = minion_skill(&kind, summon.skill, &resolved.setup, choice, data)?;
        let items = items::minion_items(
            summon.skill,
            gem,
            doc,
            env.weapon_set,
            (data, constants, &env.parser),
        );
        // A minion at the level of the skill that its support supports takes that level from the
        // calculation of the main skill, also in the other weapon set: upstream reads it from the
        // support effect that the `MAIN` environment keeps on the gem (`CalcActiveSkill.lua:975`).
        let triggered = resolved
            .setup
            .data
            .get("minionLevelIsTriggeredSkillLevel")
            .is_some_and(|value| *value != 0.0);
        let level = if triggered {
            resolve_skill(level_env, summon, slot, data, constants).level
        } else {
            resolved.level
        };
        let umbral_well = umbral_well::soul_effect(env, &kind, &resolved).is_some();
        let mut minion = Self {
            env: minion_env(
                env,
                &kind,
                summon.skill,
                (&resolved, level, umbral_well),
                items,
                constants,
            ),
            limit: active_limit(env, &kind, &resolved),
            umbral_well,
            loyalty_redirect: resolved.setup.data.get("loyaltyRedirect").copied(),
            kind,
            skill,
            summon: summon.skill,
            summon_types: resolved.setup.types,
            group_gems: summon.group_gems,
        };
        let setup = super::build(&minion.main_skill(), data, constants, 0.0, false, &env.db);
        apply_minion_skill_conditions(&mut minion.env, &setup);
        super::apply_form(&mut minion.env, &setup.types);
        ehp::apply_proximity_conditions(&mut minion.env);
        Some(minion)
    }

    /// Gives the minion the buffs and the auras of the player `env`.
    pub(in crate::calc) fn apply_buffs(&mut self, env: &Env) {
        self.env.effects.buffs = buffs::apply_buffs(env, &mut self.env.db);
        buffs::apply_extra_auras(env, self.kind.id, &mut self.env.db);
        env.party_minion_buffs.add_extra_auras(&mut self.env.db);
        buffs::apply_main_hand_damage(env, &mut self.env.db);
    }

    /// The skill that the minion uses.
    pub(in crate::calc) fn main_skill(&self) -> MainSkill<'_> {
        MainSkill {
            skill: self.skill.skill,
            gem: None,
            default_level: self.skill.skill.level_for_minion(self.env.level),
            group_gems: self.group_gems,
            minion: Some(MinionUse {
                summon: self.summon,
                summon_types: &self.summon_types,
                level: self.env.level,
                stat_set_index: self.skill.stat_set_index,
            }),
            granted_by_support: false,
            from_item: false,
            use_default_curse_stats: false,
        }
    }

    /// Name of the main skill of the minion.
    pub(in crate::calc) fn skill_name(&self) -> &str {
        &self.skill.skill.name
    }

    /// Display name of the minion and its skill.
    pub(in crate::calc) fn label(&self) -> String {
        format!("{}: {}", self.kind.def.name, self.skill_name())
    }
}

/// The skill that the main minion of `summon` uses and its level (the active effect of
/// `activeSkill.minion.mainSkill`). `resolved` belongs to `summon`. `None` when the skill summons
/// no known minion.
pub(in crate::calc) fn main_minion_skill<'a>(
    env: &Env,
    summon: &MainSkill<'_>,
    resolved: &ResolvedSkill,
    data: &'a GameDataBundle,
    constants: &Poe2Constants,
) -> Option<(&'a SkillDef, u32)> {
    let choice = summon.gem.map(|gem| &gem.minion);
    let kind = minion_kind(env, summon.skill, choice, data)?;
    let skill = minion_skill(&kind, summon.skill, &resolved.setup, choice, data)?.skill;
    let level = minion_level(env, &resolved.setup, resolved.level, constants);
    Some((skill, skill.level_for_minion(level)))
}

/// How many minions of `kind` can be active (`CalcOffence.lua:1565-1567`).
fn active_limit(env: &Env, kind: &MinionKind<'_>, resolved: &ResolvedSkill) -> Option<f64> {
    let name = kind.def.limit.as_deref()?;
    let mut db = env.with_enemy();
    db.add_list(&resolved.setup.mods);
    let limit = env
        .db
        .override_val(&[name], &EvalConfig::default())
        .and_then(|value| value.as_number())
        .unwrap_or_else(|| {
            db.combine(&[name], &resolved.cfg) + db.combine(&["ActiveMinionLimit"], &resolved.cfg)
        });
    Some(limit.floor())
}

/// Actor of a minion of `kind` that the skill `summon` of the player `env` summons.
fn minion_env<'a>(
    env: &'a Env<'a>,
    kind: &MinionKind<'_>,
    summon: &SkillDef,
    (resolved, skill_level, umbral_well): (&ResolvedSkill, u32, bool),
    items: Option<Env<'static>>,
    constants: &Poe2Constants,
) -> Env<'a> {
    let level = minion_level(env, &resolved.setup, skill_level, constants);
    let mut db = ModDB::new();
    register_high_precision_mods(&constants.high_precision_mods, &mut db.state);
    db.state.actors.insert("parent".to_owned(), &env.db);
    db.state.actors.insert("player".to_owned(), &env.db);
    db.state.set_multiplier("Level", f64::from(level));
    env.mode.set_conditions(&mut db.state);
    db.add_list(&base::base_mods(env, kind, summon, level, constants));
    let mut gear = items.map_or_default(|worn| {
        db.add_db(&worn.db);
        worn.gear
    });
    if gear.weapon.is_some() {
        db.state.set_condition("UsingMartialWeapon", true);
    }
    // The minion reads the flasks of the player's items (`env.itemModDB`, `CalcOffence.lua:911`).
    gear.life_flask_recovery = env.gear.life_flask_recovery;
    gear.flask_max_charges
        .clone_from(&env.gear.flask_max_charges);
    let weapon = gear
        .weapon
        .get_or_insert_with(|| base::minion_weapon(kind, level, constants));
    let mut conditions = weapon_conditions(Some(weapon));
    conditions.push("OffHandIsEmpty".to_owned());
    if weapon.kind == "None" {
        conditions.push("Unencumbered".to_owned());
    }
    for condition in conditions {
        db.state.set_condition(&condition, true);
    }
    db.add_list(&minion_modifiers(
        env,
        kind.id,
        &resolved.setup,
        &resolved.cfg,
    ));
    db.add_list(&env.talisman_mods);
    if umbral_well {
        db.add_mod(Mod::flag("DealNoDamage").with_source("Umbral Well"));
    }
    // `doActorMisc` applies it in the combat modes only (`CalcPerform.lua:534-537`).
    if env.mode.combat() && db.flag(&["Gigantic"], &EvalConfig::default()) {
        let magnitude = env.game_constants.gigantic_magnitude;
        db.add_list(
            &["Life", "Damage"]
                .map(|name| Mod::number(name, ModType::More, magnitude).with_source("Gigantic")),
        );
    }
    Env {
        db,
        enemy_db: enemy_copy(env),
        party_member: env.party_member.clone(),
        is_minion: true,
        mode: env.mode,
        level,
        enemy_level: env.enemy_level,
        config: env.config.clone(),
        gear,
        ..Env::new(constants, &env.parser)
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

/// Name and life of a damageable ally minion (an entry of `companionLifeList`).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct AllyLife {
    pub name: String,
    pub life: f64,
    /// Share of hits that Loyalty makes the ally take (`loyaltyRedirect`).
    pub loyalty_redirect: Option<f64>,
}

/// Adds the life of the damageable specters and companions, which take a part of the hits before
/// the player, and the share of hits that Loyalty gives to its companions
/// (`CalcPerform.lua:3683-3705`).
pub(in crate::calc) fn add_ally_life(
    env: &mut Env,
    doc: &BuildDocument,
    (data, constants): (&GameDataBundle, &Poe2Constants),
    out: &mut CalcOutput,
) {
    let cfg = EvalConfig::default();
    if env
        .db
        .has_mod(ModType::Base, &["TakenFromSpectresBeforeYou"], &cfg)
        && env.db.override_val(&["TotalSpectreLife"], &cfg).is_none()
    {
        let is_specter = |minion: &Minion<'_>| minion.kind.origin == Origin::Specter;
        let lives = ally_lives(env, doc, data, constants, &is_specter);
        let life = lives.iter().map(|ally| ally.life).sum();
        env.db
            .add_mod(Mod::number("TotalSpectreLife", ModType::Base, life));
        if let Some(b) = out.breakdown() {
            hit_pool::ally_life(b, "TotalSpectreLife", &lives, 1.0);
        }
    }
    let global = env.db.has_mod(
        ModType::Base,
        &[
            "TakenFromCompanionBeforeYou",
            "TakenFromCompanionBeforeYouFromDeflected",
        ],
        &cfg,
    );
    let loyalty = env.loyalty_redirect;
    if (global || loyalty.is_some()) && env.db.override_val(&["TotalCompanionLife"], &cfg).is_none()
    {
        // Without a global share, only the companions with Loyalty take hits.
        let is_companion = |minion: &Minion<'_>| {
            minion.summon_types.contains("Companion")
                && (global || minion.loyalty_redirect.is_some())
        };
        let lives = ally_lives(env, doc, data, constants, &is_companion);
        let life = lives.iter().map(|ally| ally.life).sum();
        env.db
            .add_mod(Mod::number("TotalCompanionLife", ModType::Base, life));
        env.companion_lives = lives;
    }
    // All the companions with Loyalty share one redirect.
    if let Some(loyalty) = loyalty {
        env.db.add_mod(
            Mod::number("TakenFromCompanionBeforeYou", ModType::Base, loyalty)
                .with_source("Supported Companions"),
        );
    }
}

/// The damageable minions that `is_ally` accepts.
fn ally_lives(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    is_ally: &dyn Fn(&Minion<'_>) -> bool,
) -> Vec<AllyLife> {
    let mut lives = Vec::new();
    for group in enabled_groups(doc) {
        let group_env = env.of_group(doc, group);
        for entry in group_active_skills(group, data) {
            let slot = group.slot.as_deref();
            let envs = (group_env, env);
            let minion = Minion::new(envs, &entry, entry.gem, slot, doc, data, constants);
            let Some(mut minion) = minion else {
                continue;
            };
            if is_ally(&minion) && !minion.summon_types.contains("MinionsAreUndamagable") {
                lives.push(AllyLife {
                    name: minion.kind.def.name.clone(),
                    life: defense::life(&mut minion.env),
                    loyalty_redirect: minion.loyalty_redirect,
                });
            }
        }
    }
    lives
}
