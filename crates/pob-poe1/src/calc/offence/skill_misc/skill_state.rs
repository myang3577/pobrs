//! Skill flags of a calculated skill (upstream `skillFlags`). The display lists of the sidebar
//! and the Calcs tab read them.

use pob_core::SkillState;
use pob_core::mod_db::{EvalConfig, ModStore};

use super::super::dot::show_average_flag;
use super::super::skill::{MainSkill, SkillActor};
use crate::calc::modlib::skill_data_flag;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Outputs that set a skill flag when they are above zero.
const OUTPUT_FLAGS: &[(&str, &str)] = &[
    ("LifeLeechRate", "leechLife"),
    ("EnergyShieldLeechRate", "leechES"),
    ("ManaLeechRate", "leechMana"),
    ("BleedDPS", "bleed"),
    ("PoisonDPS", "poison"),
    ("IgniteDPS", "ignite"),
    ("ImpaleChance", "impale"),
    ("DecayDPS", "decay"),
    ("TotalDotInstance", "dot"),
    ("ChillEffectMod", "chill"),
    ("FreezeDurationMod", "freeze"),
    ("ShockEffectMod", "shock"),
    ("ScorchEffectMod", "scorch"),
    ("BrittleEffectMod", "brittle"),
    ("SapEffectMod", "sap"),
];

/// Flags that the calculation of the trigger of the skill sets before the hit.
const TRIGGER_FLAGS: [&str; 2] = ["globalTrigger", "skipEffectiveRate"];

/// A calculated skill.
pub(in crate::calc::offence) struct CalculatedSkill<'a> {
    pub env: &'a Env<'a>,
    pub skill: &'a MainSkill<'a>,
    pub db: &'a dyn ModStore,
    pub cfg: &'a EvalConfig,
    /// The attack uses both weapons.
    pub both_weapons: bool,
}

/// State of a skill that cannot be used. Upstream sets the average flags from the skill data
/// before it stops at a disabled skill (`CalcOffence.lua:362`).
pub(in crate::calc::offence) fn disabled(skill: &MainSkill<'_>, db: &dyn ModStore) -> SkillState {
    let mut state = SkillState::default();
    state.set_flag("disable", true);
    let show_average = skill_data_flag(db, &skill.config(), "showAverage");
    state.set_flag("showAverage", show_average);
    state.set_flag("notAverage", !show_average);
    state
}

impl CalculatedSkill<'_> {
    /// The state after the calculation of `out`.
    pub(in crate::calc::offence) fn state(&self, out: &Poe1CalcOutput) -> SkillState {
        let mut state = SkillState::default();
        self.set_skill_flags(&mut state);
        for flag in TRIGGER_FLAGS {
            if out.skill.has_flag(flag) {
                state.set_flag(flag, true);
            }
        }
        self.set_hand_flags(&mut state);
        let show_average = show_average_flag(self.skill, self.db, self.cfg, out);
        state.set_flag("showAverage", show_average);
        state.set_flag("notAverage", !show_average);
        self.set_data_flags(&mut state);
        for (name, flag) in OUTPUT_FLAGS {
            if out.stat(name) > 0.0 {
                state.set_flag(flag, true);
            }
        }
        if state.has_flag("bleed") || state.has_flag("poison") {
            state.set_flag("duration", true);
        }
        self.set_pvp_flags(&mut state);
        for (flag, set) in self.env.mode.skill_flags() {
            state.set_flag(flag, set);
        }
        state
    }

    /// Flags of the skill itself (`CalcActiveSkill.lua`).
    fn set_skill_flags(&self, state: &mut SkillState) {
        let skill = self.skill;
        state.flags.clone_from(skill.flags());
        state.set_flag("multiPart", skill.skill.parts.len() > 1);
        state.set_flag("selfCast", !skill.is_ground_skill());
        if skill.actor == SkillActor::Minion {
            for flag in ["minion", "minionSkill", "haveMinion"] {
                state.set_flag(flag, true);
            }
        }
        if self.cfg.conditions.get("SkillIsTriggered") == Some(&true) {
            state.set_flag("triggered", true);
        }
    }

    fn set_hand_flags(&self, state: &mut SkillState) {
        if !self.skill.is_attack() {
            return;
        }
        let shield = state.has_flag("shieldAttack");
        state.set_flag("weapon1Attack", !shield);
        state.set_flag("weapon2Attack", shield || self.both_weapons);
        state.set_flag("bothWeaponAttack", self.both_weapons);
    }

    /// Flags of the data and the modifiers of the skill (`CalcOffence.lua`).
    fn set_data_flags(&self, state: &mut SkillState) {
        for (data, flag) in [
            ("triggered", "triggered"),
            ("chanceToTriggerOnFocus", "focused"),
        ] {
            if skill_data_flag(self.db, self.cfg, data) {
                state.set_flag(flag, true);
            }
        }
        for (name, flag) in [
            ("TriggeredBySnipe", "channelRelease"),
            ("IgniteCanStack", "igniteCanStack"),
            ("IgniteToChaos", "igniteToChaos"),
        ] {
            if self.db.flag(&[name], self.cfg) {
                state.set_flag(flag, true);
            }
        }
    }

    fn set_pvp_flags(&self, state: &mut SkillState) {
        if !self.env.config.flag("PvpScaling") {
            return;
        }
        state.set_flag("isPvP", true);
        state.set_flag("notAttackPvP", !state.has_flag("attack"));
        for (flag, pvp) in [
            ("attack", "attackPvP"),
            ("weapon1Attack", "weapon1AttackPvP"),
            ("weapon2Attack", "weapon2AttackPvP"),
            ("notAverage", "notAveragePvP"),
        ] {
            let set = state.has_flag(flag);
            state.set_flag(pvp, set);
        }
    }
}
