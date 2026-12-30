//! Minions that active skills summon. A minion is an actor with its own modifiers and weapon,
//! which the calculations of the player also calculate.

mod ally_life;
mod base;
mod buffs;
mod casts;
mod items;
mod kind;
mod player_conversion;
pub(in crate::calc) mod stats;

use std::collections::BTreeMap;
use std::sync::Arc;

use pob_core::CalcWarnings;
use pob_core::breakdown::Breakdowns;
use pob_core::calc_mode::ActorEffects;
use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModFlags, ModQueries, ModStore, ModValue, StoreState,
};

use super::super::ailments::AilmentSummary;
use super::super::timing::triggers::TriggerContext;
use super::super::{SkillDetails, SkillUse, calculate_skill_with, skill_misc};
use super::MainSkill;
use super::player::Player;
use crate::calc::buffs::enemy::ailments::SkillAilments;
use crate::calc::buffs::flasks::PendingFlaskRecoveries;
use crate::calc::defense;
use crate::calc::gear::SlotItem;
use crate::calc::modlib;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::{Env, weapon_conditions};
use crate::calc::weapon::WeaponData;
pub(in crate::calc) use ally_life::add_ally_life;
pub(in crate::calc) use casts::{MinionCast, specter_mods, visit_skill_casts};
use items::MinionItems;
use kind::MinionKind;
pub(super) use player_conversion::player_mods;

/// Skills that hit at the rate that the player summons the minions.
const SKILLS_ON_SUMMON: [&str; 2] = ["GAZombieCorpseGroundImpact", "MinionInstability"];

/// A minion and the skill that it uses.
pub(in crate::calc) struct Minion<'a> {
    env: Env<'a>,
    kind: MinionKind<'a>,
    skill: MainSkill<'a>,
    /// The skills of the minion that can have buffs, auras, curses, and debuffs.
    casts: Vec<MainSkill<'a>>,
    /// The attributes of the minion.
    out: Poe1CalcOutput,
    /// Whether the flasks of the player apply to the minion.
    uses_flasks: bool,
    /// How many of the minions can be active. `None` for a minion without a limit.
    pub(in crate::calc) limit: Option<f64>,
}

impl<'a> Minion<'a> {
    /// The minion that the skill `summon` of the player `env` summons. `player_db` has the
    /// modifiers of the player. `None` when the skill summons no friendly minion.
    pub(in crate::calc) fn new(
        env: &'a Env<'a>,
        player_db: &dyn ModStore,
        summon: &MainSkill<'a>,
    ) -> Option<Self> {
        Self::with_choice(env, player_db, summon, summon.saved_minion_choice())
    }

    pub(in crate::calc::offense) fn with_choice(
        env: &'a Env<'a>,
        player_db: &dyn ModStore,
        summon: &MainSkill<'a>,
        chosen: Option<&str>,
    ) -> Option<Self> {
        let kind = summon.minion_kind_for(env, chosen)?;
        let hostile = kind.def.hostile;
        let summon_db = summon.mod_db_with_parent(env, player_db);
        let cfg = summon.config();
        let source: (&dyn ModStore, &EvalConfig) = (&summon_db, &cfg);
        let level = kind::minion_level(env, summon, &kind, &summon_db, &cfg);
        let items = MinionItems::new(env, summon, source, &kind, level);
        let mut db = ModDB::new();
        // A hostile minion, such as the phantasm of Penance Mark, is on the side of the enemy
        // (`CalcActiveSkill.lua:747-753`).
        let (parent, enemy) = if hostile {
            (&env.enemy_db, &env.db)
        } else {
            (&env.db, &env.enemy_db)
        };
        db.state.actors.insert("parent".to_owned(), parent);
        db.state.actors.insert("player".to_owned(), &env.db);
        db.state.actors.insert("enemy".to_owned(), enemy);
        env.mode.set_conditions(&mut db.state);
        // The repeat mode applies to the skills of every actor.
        for condition in ["averageRepeat", "alwaysFinalRepeat"] {
            if env.db.state.conditions.get(condition) == Some(&true) {
                db.state.set_condition(condition, true);
            }
        }
        base::add_base_mods(&mut db, env, &kind, level);
        db.add_list(&modlib::extra_skill_mods(&summon_db, &cfg));
        db.add_list(&items.mods);
        base::add_strength(&mut db, env);
        base::add_resistances(&mut db, env);
        // The player gives a hostile minion its enemy modifiers, and not its minion modifiers
        // (`CalcPerform.lua:2019-2030`).
        if hostile {
            db.add_list(&buffs::enemy_modifiers(env));
        } else {
            db.add_list(&buffs::minion_modifiers(env, &summon_db, &cfg, kind.id));
        }
        set_weapon_conditions(&mut db, &items);
        let mut weapon = items.weapon;
        inherit_crit_chance(env, &db, &mut weapon);
        let skills = MainSkill::minion_skills(env, &kind, source);
        let uses = |skill| summon.used_by_minion(env, skill, &kind, source, level, weapon.clone());
        let skill = uses(summon.chosen_minion_skill(&skills)?);
        let casts = skills
            .into_iter()
            .filter(|skill| casts::can_cast(summon, skill))
            .map(uses)
            .collect();
        if env.mode.combat() {
            for condition in skill_misc::recent_conditions(&skill) {
                db.state.set_condition(condition, true);
            }
            db.state.set_condition("UsedMinionSkillRecently", true);
        }
        let limit = kind.def.limit.as_deref();
        let mut minion = Self {
            env: actor_env(env, db, items.gear, hostile),
            kind,
            skill,
            casts,
            out: Poe1CalcOutput::default(),
            uses_flasks: summon_db.flag(&["FlasksApplyToMinion"], &cfg),
            limit: limit.map(|name| active_limit(env, &summon_db, &cfg, name)),
        };
        if minion.kind.id == buffs::GUARDIAN
            && let Some(guardian) = &env.guardian
        {
            let applied = guardian.enemy_modifiers.clone();
            minion.env.applied_enemy_modifiers = applied;
        }
        defense::minion_attributes(&mut minion.env, &mut minion.out);
        Some(minion)
    }

    /// Gives the minion the buffs and the auras of the player `env`.
    pub(in crate::calc) fn apply_buffs(&mut self, env: &Env<'_>) {
        if self.kind.def.hostile {
            return;
        }
        let own = casts::own_buffs(self);
        self.env.effects.buffs = buffs::apply_buffs(env, &own, &mut self.env.db);
        buffs::apply_extra_auras(env, self.kind.id, &mut self.env.db);
        if self.uses_flasks {
            let flasks = &env.flask_recoveries;
            self.env.db.add_list(&flasks.minion_mods);
            for condition in &flasks.minion_conditions {
                self.env.db.state.set_condition(condition, true);
            }
        }
    }

    /// Skills that a minion uses when it appears hit at the rate `summons_per_second`.
    pub(in crate::calc::offense) fn set_summon_rate(&mut self, summons_per_second: f64) {
        if SKILLS_ON_SUMMON.contains(&self.skill.skill.id.as_str()) && summons_per_second > 0.0 {
            let time = ModValue::Number(1.0 / summons_per_second);
            let time = modlib::skill_data("hitTimeOverride", time);
            self.skill.actor_mods.push(time);
        }
    }

    /// Makes the calculation of the minion record the breakdowns of the Calcs tab.
    pub(in crate::calc::offense) fn record_breakdowns(&mut self) {
        self.out.breakdowns = Some(Breakdowns::default());
    }

    /// Maximum life.
    pub(in crate::calc) fn life(&mut self) -> f64 {
        defense::minion_life(&mut self.env, &mut self.out)
    }

    /// Calculates all stats, the total DPS, and the ailments of the minion of `player`. The
    /// estimations of its effective hit pool are optional, because they have no effect on its
    /// damage.
    pub(in crate::calc::offense) fn calculate(
        mut self,
        player: &Player<'_>,
        with_hit_pool: bool,
        hand_tables: bool,
        mut queries: Option<&mut ModQueries<'_>>,
    ) -> (Poe1CalcOutput, f64, AilmentSummary) {
        defense::calculate_minion(&mut self.env, with_hit_pool, &mut self.out);
        let actor = Player::new(&self.env, &self.env.db, &self.out);
        let mut out = self.out.clone();
        let trigger_mods = self.trigger_mods(player, &mut out);
        let usage = SkillUse {
            extra_mods: &trigger_mods,
            hand_tables,
            ..SkillUse::default()
        };
        let details = SkillDetails {
            breakdown: None,
            queries: queries.as_deref_mut(),
        };
        let (total_dps, summary, _) =
            calculate_skill_with(&self.env, &actor, &self.skill, usage, &mut out, details);
        if let Some(queries) = queries {
            queries.run_without_skill(&self.env.db, &self.env.enemy_db);
        }
        crate::calc::buffs::effect_lists::add_minion_lists(&self.env, &mut out);
        (out, total_dps, summary)
    }

    /// Modifiers of a skill of the minion that a skill of `player` triggers.
    fn trigger_mods(&self, player: &Player<'_>, out: &mut Poe1CalcOutput) -> Vec<Mod> {
        let db = self.skill.mod_db_with_parent(&self.env, &self.env.db);
        let trigger = TriggerContext {
            env: player.env(),
            player,
            skill: &self.skill,
            db: &db,
            cfg: &self.skill.config(),
            waiting: 0,
        }
        .resolve_minion(out);
        trigger.map_or_default(|trigger| trigger.mods)
    }

    /// Display name of the minion and its skill.
    pub(in crate::calc) fn label(&self) -> String {
        format!("{}: {}", self.kind.def.name, self.skill_name())
    }

    /// Name of the main skill of the minion.
    pub(in crate::calc) fn skill_name(&self) -> &str {
        &self.skill.skill.name
    }
}

impl<'a> MainSkill<'a> {
    /// Whether the skill summons the minions of the player.
    pub(in crate::calc) fn summons_minions(&self, env: &Env<'a>) -> bool {
        self.minion_kind(env).is_some_and(|kind| !kind.def.hostile)
    }

    /// Whether the skill has a minion, also a hostile one such as the phantasms of Penance Mark
    /// (`activeSkill.minion`, `CalcActiveSkill.lua:742`).
    pub(in crate::calc) fn has_minion_kind(&self, env: &Env<'a>) -> bool {
        self.minion_kind(env).is_some()
    }
}

/// How many minions with the limit `name` can be active.
fn active_limit(env: &Env<'_>, summon_db: &dyn ModStore, cfg: &EvalConfig, name: &str) -> f64 {
    let fixed = env
        .db
        .override_val(&[name], &EvalConfig::default())
        .and_then(|value| value.as_number());
    fixed
        .unwrap_or_else(|| {
            modlib::value(summon_db, cfg, name) * summon_db.more(&["ActiveMinionLimit"], cfg)
        })
        .floor()
}

/// Sets the conditions of the weapons of a minion (`CalcPerform.lua:262-357`).
fn set_weapon_conditions(db: &mut ModDB<'_>, items: &MinionItems) {
    let mut worn = items.gear.clone();
    worn.retain(|item| item.slot != "Weapon 1");
    if items.weapon.item_type != "None" {
        worn.push(SlotItem {
            slot: "Weapon 1".to_owned(),
            name: String::new(),
            item_type: items.weapon.item_type.clone(),
            defenses: None,
            weapon: Some(items.weapon.clone()),
            off_weapon: None,
            abyssal_sockets: 0,
            sockets: Vec::new(),
            req: [0.0; 3],
        });
    }
    weapon_conditions::apply(db, &worn);
    let wears = |slot: &str| worn.iter().any(|item| item.slot == slot);
    let unencumbered = !["Weapon 1", "Weapon 2", "Gloves"].into_iter().any(wears);
    db.state.set_condition("Unencumbered", unencumbered);
    for slot in ["Helmet", "Body Armour", "Gloves", "Boots"] {
        if wears(slot) {
            db.state.set_condition(&format!("Using{slot}"), true);
        }
    }
}

/// Minions can have the critical strike chance of the main hand of the player
/// (`CalcOffence.lua:3119-3124`).
fn inherit_crit_chance(env: &Env<'_>, db: &ModDB<'_>, weapon: &mut WeaponData) {
    let attack = EvalConfig {
        flags: ModFlags::ATTACK,
        ..EvalConfig::default()
    };
    if db.flag(&["AttackCritIsEqualToParentMainHand"], &attack)
        && let Some(parent) = super::weapons::main_hand(env)
    {
        weapon.crit_chance = parent.crit_chance;
    }
}

/// An environment where the minion is the actor: its store replaces the player store, and the
/// enemy and configuration stay the same.
/// The environment of a minion. The enemy of a hostile minion is the player.
fn actor_env<'e>(env: &'e Env<'_>, db: ModDB<'e>, gear: Vec<SlotItem>, hostile: bool) -> Env<'e> {
    let mut enemy_db = ModDB::new();
    if hostile {
        enemy_db.add_db(&env.db);
        let state = &env.db.state;
        enemy_db.state = StoreState {
            conditions: state.conditions.clone(),
            multipliers: state.multipliers.clone(),
            stats: state.stats.clone(),
            items: state.items.clone(),
            gem_game_ids: Arc::clone(&state.gem_game_ids),
            high_precision: state.high_precision.clone(),
            ..StoreState::default()
        };
    } else {
        enemy_db.add_db(&env.enemy_db);
        let state = &env.enemy_db.state;
        enemy_db.state = StoreState {
            parent: state.parent,
            conditions: state.conditions.clone(),
            multipliers: state.multipliers.clone(),
            stats: state.stats.clone(),
            actors: state.actors.clone(),
            items: state.items.clone(),
            gem_game_ids: Arc::clone(&state.gem_game_ids),
            high_precision: state.high_precision.clone(),
        };
    }
    Env {
        db,
        cached_db: ModDB::new(),
        enemy_db,
        config: env.config.clone(),
        enemy_level: env.enemy_level,
        enemy: env.enemy.clone(),
        class_id: env.class_id,
        class_attributes: env.class_attributes,
        gear,
        mode: env.mode,
        doc: env.doc,
        party_member: env.party_member.clone(),
        data: env.data,
        parse_options: Arc::clone(&env.parse_options),
        constants: env.constants,
        parser: env.parser,
        skill_ailments: SkillAilments::default(),
        applied_enemy_modifiers: Vec::new(),
        flask_recoveries: PendingFlaskRecoveries::default(),
        minion_buffs: Vec::new(),
        party_exports: None,
        tree_sources: BTreeMap::new(),
        party_extra_auras: Vec::new(),
        specter_mods: Vec::new(),
        guardian: None,
        skill_reservations: BTreeMap::new(),
        granted_skills: Vec::new(),
        explode_sources: Vec::new(),
        // Upstream has one `env.keystonesAdded` for every actor.
        keystones: env.keystones.clone(),
        is_minion: true,
        calc_warnings: CalcWarnings::default(),
        effects: ActorEffects::default(),
        player_item_multipliers: env.db.state.multipliers.clone(),
    }
}
