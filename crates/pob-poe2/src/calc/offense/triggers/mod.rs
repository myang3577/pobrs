//! Trigger rates of triggered skills (`CalcTriggers.lua`).
//!
//! A skill in a meta gem triggers when the meta gem has enough Energy ([`energy`]). Other
//! triggered skills trigger when another skill of the player is used or hits ([`on_hit`]).

mod curses;
mod energy;
mod freeze;
mod living_lightning;
mod on_hit;
mod plague_bearer;
mod sources;

pub(in crate::calc::offense) use self::living_lightning::is_living_lightning_skill;

use pob_core::SkillState;
use pob_core::breakdown::CalcBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

pub(in crate::calc) use self::curses::DOOM_CONFIG_FLAGS;
use self::sources::SkillKey;
pub(super) use self::sources::SourceHits;
use super::hands::unarmed_weapon;
use super::prepare_skill_setup;
use super::skill_cfg::skill_cfg;
use crate::calc::breakdown::calcs::offense::triggers as calcs;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill, SkillSetup};

/// Trigger name (`infoTrigger`) of a skill that The Saviour triggers.
pub(super) const SAVIOR: &str = "Saviour";

/// Whether The Saviour triggers the skill: a skill named Reflection, or one with the skill data of
/// `display_mirage_warriors_no_spirit_strikes` (`CalcPerform.lua:1493-1497`).
pub(super) fn triggered_by_savior(skill: &SkillDef, setup: &SkillSetup) -> bool {
    skill.name == "Reflection"
        || setup
            .data
            .get("triggeredBySaviour")
            .is_some_and(|value| *value != 0.0)
}

/// The trigger of a skill that has one.
#[derive(Debug)]
pub(super) enum Trigger {
    /// The skill is triggered.
    Effect(TriggerEffect),
    /// Nothing triggers the skill, so the calculation assumes that the player uses it
    /// (`assumeSelfCast`). The text tells why (`infoMessage`).
    SelfCast(String),
}

impl Trigger {
    /// A skill that the player uses for the reason `message`.
    fn self_cast(message: String) -> Self {
        Self::SelfCast(message)
    }

    /// How the trigger changes the calculation. `None` when the player uses the skill.
    pub(super) const fn effect(&self) -> Option<&TriggerEffect> {
        match self {
            Self::Effect(effect) => Some(effect),
            Self::SelfCast(_) => None,
        }
    }

    /// Sets the messages of the trigger on the state of the skill (`infoMessage` and
    /// `infoMessage2`).
    fn set_messages(&self, state: &mut SkillState) {
        match self {
            Self::Effect(effect) => state.info_message = Some(effect.info.clone()),
            Self::SelfCast(message) => state.set_self_cast_info(message.clone()),
        }
    }
}

/// What makes the main skill of the player special, before the messages of its trigger.
pub(super) struct SkillInfo {
    /// Umbral Well replaces the minions of the skill (`CalcPerform.lua:1578`).
    pub umbral_well: bool,
    /// The Saviour triggers the skill (`CalcPerform.lua:1647`).
    pub savior: bool,
}

impl SkillInfo {
    /// Sets the messages of the main skill (`infoMessage` and `infoMessage2`). Its trigger
    /// replaces the other messages. A disabled skill has no trigger (`calcs.triggers`).
    pub(super) fn set_messages(&self, trigger: Option<&Trigger>, state: &mut SkillState) {
        if self.umbral_well {
            state.info_message = Some("Disabled by Umbral Well".to_owned());
        }
        if self.savior {
            state.info_message = Some("Triggered by a Crit from The Saviour".to_owned());
        }
        if let Some(trigger) = trigger.filter(|_| !state.has_flag("disable")) {
            trigger.set_messages(state);
        }
    }
}

/// How a trigger changes the calculation of the triggered skill.
#[derive(Debug, Default)]
pub(super) struct TriggerEffect {
    /// Name of the trigger (`infoTrigger`): the meta gem, or the triggered skill itself.
    name: String,
    /// What triggers the skill (`infoMessage`), such as "Cast on Critical's Trigger: Ice
    /// Strike".
    info: String,
    /// Triggers per second (`skillData.triggerRate`).
    rate: f64,
    /// Average number of earlier triggers that still hit, for a skill whose triggers overlap.
    overlaps: Option<f64>,
    plague_charge: Option<plague_bearer::PlagueCharge>,
    /// Modifiers that the triggering skill grants to the skills it triggers.
    mods: Vec<Mod>,
    /// Outputs of the trigger calculation.
    outputs: Vec<(&'static str, f64)>,
    /// Breakdowns of the outputs, when the calculation makes breakdowns.
    breakdowns: Vec<(&'static str, CalcBreakdown)>,
}

impl TriggerEffect {
    /// Name of the trigger (`infoTrigger`).
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Applies the trigger to the modifiers and data of the triggered skill.
    pub(super) fn apply(&self, db: &mut ModDB<'_>, setup: &mut SkillSetup) {
        db.add_list(&self.mods);
        if let Some(plague) = self.plague_charge {
            plague.apply(setup);
            return;
        }
        let mut set = |key: &str, value: f64| setup.data.insert(key.to_owned(), value);
        set("triggered", 1.0);
        set("triggerRate", self.rate);
        if let Some(overlaps) = self.overlaps {
            set("triggerOverlaps", overlaps);
        }
    }

    /// Writes the outputs of the trigger calculation.
    pub(super) fn record(&self, out: &mut CalcOutput) {
        for (name, value) in &self.outputs {
            out.set(name, *value);
        }
        if self.plague_charge.is_none() {
            out.set("TriggerTime", 1.0 / self.rate);
        }
        if let Some(overlaps) = self.overlaps {
            out.set("TriggerOverlaps", overlaps);
        }
        let duration = out.number("Duration");
        let Some(b) = out.breakdown() else {
            return;
        };
        for (name, breakdown) in &self.breakdowns {
            b.set_breakdown(*name, breakdown.clone());
        }
        if let (Some(overlaps), Some(duration)) = (self.overlaps, duration) {
            b.set(
                "TriggerOverlaps",
                calcs::overlaps(self.rate, duration, overlaps),
            );
        }
    }
}

/// Triggers per second of a triggered skill.
pub(super) fn trigger_rate(setup: &SkillSetup) -> Option<f64> {
    let data = |key: &str| setup.data.get(key).copied();
    data("triggerRate").filter(|_| data("triggered").is_some_and(|value| value != 0.0))
}

/// What the trigger calculations read.
#[derive(Clone, Copy)]
pub(super) struct TriggerContext<'a> {
    pub env: &'a Env<'a>,
    pub doc: &'a BuildDocument,
    pub data: &'a GameDataBundle,
    pub constants: &'a Poe2Constants,
    pub action_speed: f64,
    /// Outputs of the attribute and defense calculations.
    pub defense: &'a CalcOutput,
}

/// A skill with the socket group that holds it.
struct SkillInstance<'a, 's> {
    main: &'s MainSkill<'a>,
    slot: Option<&'s str>,
}

impl SkillInstance<'_, '_> {
    fn key(&self) -> SkillKey {
        SkillKey::new(self.main.skill, self.main.gem)
    }
}

/// Modifiers and data of a skill.
struct PreparedSkill<'a> {
    db: ModDB<'a>,
    setup: SkillSetup,
    cfg: EvalConfig,
    level: u32,
}

impl PreparedSkill<'_> {
    /// Data value of the skill, or 0.
    fn data(&self, key: &str) -> f64 {
        self.setup.data.get(key).copied().unwrap_or(0.0)
    }

    fn has_flag(&self, name: &str) -> bool {
        self.setup.skill_flags.contains(name)
    }

    fn has_type(&self, name: &str) -> bool {
        self.setup.types.contains(name)
    }

    fn level_def<'s>(&self, skill: &'s SkillDef) -> Option<&'s SkillLevelDef> {
        skill::level_def(skill, self.level)
    }

    /// Increased and more modifiers of a stat as one factor (`calcLib.mod`).
    fn factor(&self, stat: &str) -> f64 {
        super::ailments::mod_mult(&self.db, &self.cfg, &[stat])
    }

    /// Modifiers that this skill grants to the skills it triggers.
    fn triggered_skill_mods(&self) -> Vec<Mod> {
        self.db
            .list(&["TriggeredSkillMod"], &self.cfg)
            .into_iter()
            .filter_map(|value| match value {
                ModValue::ListEntry(entry) => match entry.get("mod") {
                    Some(ModValue::Text(json)) => serde_json::from_str(json).ok(),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }
}

impl<'a> TriggerContext<'a> {
    /// Returns the trigger of a skill, or `None` for a skill without one.
    pub(super) fn resolve(&self, main: &MainSkill<'_>, slot: Option<&str>) -> Option<Trigger> {
        self.resolve_limited(&SkillInstance { main, slot }, &[])
    }

    /// Like [`Self::resolve`]. The skills in `waiting` wait for the result, so they cannot be the
    /// source of a trigger.
    fn resolve_limited(
        &self,
        triggered: &SkillInstance<'_, '_>,
        waiting: &[SkillKey],
    ) -> Option<Trigger> {
        let mut waiting = waiting.to_vec();
        waiting.push(triggered.key());
        if triggered.main.skill.id == plague_bearer::NOVA {
            return Some(self.plague_bearer(triggered, &waiting));
        }
        if let Some(config) = on_hit::config(&triggered.main.skill.id) {
            return Some(self.skill_trigger(triggered, config, &waiting));
        }
        self.meta_gem_trigger(triggered, &waiting)
    }

    fn prepare(&self, main: &MainSkill<'_>, slot: Option<&str>) -> PreparedSkill<'a> {
        let unarmed = unarmed_weapon(self.env, self.constants);
        let weapon = self.env.gear.weapon.as_ref().unwrap_or(&unarmed);
        let (db, setup, level) =
            prepare_skill_setup(self.env, main, weapon, slot, self.data, self.constants);
        let cfg = skill_cfg(
            self.env,
            main.skill,
            &setup,
            Some(weapon),
            Some("MainHandAttack"),
            slot.map(str::to_owned),
        );
        PreparedSkill {
            db,
            setup,
            cfg,
            level,
        }
    }
}
