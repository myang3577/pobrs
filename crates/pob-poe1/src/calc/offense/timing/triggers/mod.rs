//! Trigger rates of skills that other skills, items, or events trigger (`CalcTriggers.lua`).
//!
//! [`handlers`] has the rule of each trigger. [`engine`] calculates the trigger rate of a rule,
//! from the skill that triggers ([`sources`]) and the skills that share the trigger
//! ([`rotation`]).

mod channeling;
mod engine;
mod focus;
mod handlers;
pub(in super::super) mod rotation;
mod snipe;
mod source_rate;
pub(in super::super) mod sources;
mod text;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use self::handlers::Handler;
use self::sources::Candidate;
use super::super::skill::MainSkill;
use super::super::skill::player::Player;
use super::SERVER_TICK_RATE;
use crate::calc::modlib::{self, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Number of skills that can wait for the trigger rate of another one. Upstream has no limit,
/// because the skills that can trigger are not triggered themselves.
const MAX_WAITING: u32 = 2;

/// `skillData.triggerTime` of a skill that triggers on death.
const DEATH_TRIGGER_TIME: f64 = 60_000.0;

/// How a trigger changes the calculation of the triggered skill.
#[derive(Default)]
pub(in super::super) struct Trigger {
    /// Modifiers of the triggered skill, with the trigger rate as `SkillData`.
    pub(in super::super) mods: Vec<Mod>,
    /// Why the skill cannot be used (`disableReason`). `None` when it can.
    pub(in super::super) disable_reason: Option<&'static str>,
    /// Name of the trigger, which the Full DPS list shows (`infoTrigger`).
    pub(in super::super) name: Option<String>,
}

impl Trigger {
    /// A skill that triggers `rate` times per second. `triggering` is the query context of the
    /// skill that triggers it.
    fn at_rate(rate: f64, db: &ModDB<'_>, triggering: &EvalConfig) -> Self {
        let mut mods = triggered_damage(db, triggering);
        mods.push(modlib::skill_data("triggered", ModValue::Bool(true)));
        mods.push(modlib::skill_data("triggerRate", ModValue::Number(rate)));
        Self {
            mods,
            disable_reason: None,
            name: None,
        }
    }
}

/// `TriggeredDamage` modifiers as `Damage` modifiers (`addTriggerIncMoreMods`).
fn triggered_damage(db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
    let mut mods = Vec::new();
    for kind in [ModType::Inc, ModType::More] {
        for entry in db.tabulate(Some(kind), &["TriggeredDamage"], cfg) {
            let mut m = entry.source_mod;
            "Damage".clone_into(&mut m.name);
            mods.push(m);
        }
    }
    mods
}

/// What the trigger calculation of a skill reads.
#[derive(Clone, Copy)]
pub(in super::super) struct TriggerContext<'e, 'p> {
    pub(in super::super) env: &'e Env<'e>,
    pub(in super::super) player: &'e Player<'p>,
    /// The skill.
    pub(in super::super) skill: &'e MainSkill<'e>,
    /// Modifiers of the skill.
    pub(in super::super) db: &'e ModDB<'e>,
    pub(in super::super) cfg: &'e EvalConfig,
    /// Number of skills that wait for the trigger rate of this one.
    pub(in super::super) waiting: u32,
}

impl<'e, 'p> TriggerContext<'e, 'p> {
    /// Calculates the trigger of the skill, and sets its outputs. Returns `None` when the player
    /// uses the skill.
    pub(in super::super) fn resolve(&self, out: &mut Poe1CalcOutput) -> Option<Trigger> {
        if self.waiting > MAX_WAITING {
            return None;
        }
        if skill_data_flag(self.db, self.cfg, "triggeredOnDeath") {
            let mut mods = triggered_damage(self.db, self.cfg);
            let time = ModValue::Number(DEATH_TRIGGER_TIME);
            mods.push(modlib::skill_data("triggerTime", time));
            let name = &self.skill.skill.name;
            out.skill.info_message = Some(format!("{name} Triggered on Death"));
            return Some(Trigger {
                mods,
                ..Trigger::default()
            });
        }
        match handlers::find(self, out)? {
            Handler::Rule(rule) => {
                let name = rule.name.clone().unwrap_or_else(|| self.default_name());
                let trigger = engine::calculate(self, *rule, out)?;
                Some(Trigger {
                    name: Some(name),
                    ..trigger
                })
            }
            Handler::WhileChanneling => {
                let trigger = channeling::calculate(self, out);
                // Without a channeling skill or a skill that it triggers (`CalcTriggers.lua:256`).
                if trigger.is_none() {
                    let message = format!("No {} Triggering Skill Found", channeling::NAME);
                    out.skill.set_self_cast_info(message);
                }
                trigger
            }
            Handler::Focus => {
                let trigger = focus::calculate(self, out)?;
                out.skill.info_message = Some("Assuming perfect focus Re-Use".to_owned());
                Some(Trigger {
                    name: Some("Focus".to_owned()),
                    ..trigger
                })
            }
            Handler::Snipe => snipe::calculate(self, out),
            Handler::Untriggered(message) => {
                out.skill.info_message = Some(message.to_owned());
                None
            }
            Handler::Disabled(reason) => Some(Trigger {
                disable_reason: Some(reason),
                ..Trigger::default()
            }),
        }
    }

    /// Name of a trigger without its own: the support gem that triggers the skill, or the skill
    /// (`calcs.triggers`).
    fn default_name(&self) -> String {
        let support = self.skill.trigger_support().map(|s| &s.skill.name);
        support.unwrap_or(&self.skill.skill.name).clone()
    }

    /// The same for the skill of a minion, which the skills of the player can trigger.
    pub(in super::super) fn resolve_minion(&self, out: &mut Poe1CalcOutput) -> Option<Trigger> {
        engine::calculate(self, handlers::find_for_minion(self)?, out)
    }

    /// Value of `SkillData` of the skill.
    fn data(&self, key: &str) -> Option<f64> {
        skill_data_num(self.db, self.cfg, key)
    }

    fn data_flag(&self, key: &str) -> bool {
        skill_data_flag(self.db, self.cfg, key)
    }

    /// Cooldown recovery factor of the skill.
    fn cooldown_recovery(&self) -> f64 {
        modlib::modifier(self.db, self.cfg, &["CooldownRecovery"])
    }

    /// Cooldown that replaces the one of the skill.
    fn cooldown_override(&self) -> Option<f64> {
        cooldown_override(self.db, self.cfg)
    }

    /// Cooldown of the support gem that triggers the skill.
    fn support_cooldown(&self) -> Option<f64> {
        self.skill.trigger_support()?.level_def()?.cooldown
    }

    /// The skills of the player, with this skill.
    fn candidates(&self) -> &'e [Candidate<'p>] {
        self.player.candidates()
    }

    /// Whether the player has Triggerbots that trigger the skill a second time.
    fn doubles_triggers(&self) -> bool {
        let global = EvalConfig::default();
        self.db.flag(&["HaveTriggerBots"], &global) && self.skill.has_type("Spell")
    }
}

fn cooldown_override(db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    db.override_val(&["CooldownRecovery"], cfg)?.as_number()
}

/// Cooldown of a skill, without modifiers (`skillData.cooldown`).
pub(in super::super) fn own_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    skill_data_num(db, cfg, "cooldown").or_else(|| skill.level.and_then(|l| l.cooldown))
}

/// Cast time that a skill adds to the cooldown of its trigger (`processAddedCastTime`).
fn added_cast_time(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    if !db.flag(&["SpellCastTimeAddedToCooldownIfTriggered"], cfg) {
        return None;
    }
    let base = skill_data_num(db, cfg, "castTimeOverride")
        .or(skill.skill.cast_time)
        .unwrap_or(1.0);
    let speed = modlib::round(modlib::modifier(db, cfg, &["Speed"]) * 100.0) / 100.0;
    Some(base / speed)
}

/// Uses per second and the time of one use of a skill that something triggers
/// (`CalcOffence.lua:2313-2327`).
pub(in super::super) fn triggered_speed(db: &dyn ModStore, cfg: &EvalConfig) -> Option<(f64, f64)> {
    if !skill_data_flag(db, cfg, "triggered") || skill_data_flag(db, cfg, "fixedCastTime") {
        return None;
    }
    if let Some(time) = skill_data_num(db, cfg, "triggerTime") {
        let linked = db.sum(ModType::Base, &["ActiveSkillsLinkedToTrigger"], cfg);
        let recovery = 1.0 + db.sum(ModType::Inc, &["CooldownRecovery"], cfg) / 100.0;
        let time = time / recovery * if linked > 0.0 { linked } else { 1.0 };
        return Some((1.0 / time, time));
    }
    let rate = trigger_rate(db, cfg)?;
    Some((rate, 1.0 / rate))
}

/// Triggers per second of a skill with a trigger rate.
pub(in super::super) fn trigger_rate(db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    if skill_data_num(db, cfg, "triggerTime").is_some() {
        return None;
    }
    skill_data_num(db, cfg, "triggerRate").filter(|_| skill_data_flag(db, cfg, "triggered"))
}
