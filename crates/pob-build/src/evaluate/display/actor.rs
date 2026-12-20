//! The part of a calculation that belongs to one actor.

use pob_core::SkillState;
use pob_core::breakdown::CalcBreakdown;
use pob_data_gen::display::{LuaOutput, LuaValue};

use crate::evaluate::UnifiedCalcOutput;

/// Prefix of the output names of the minion of the main skill.
pub(super) const MINION_PREFIX: &str = "Minion.";

/// The output and the skill of the player or of the minion of the main skill.
#[derive(Debug, Clone, Copy)]
pub(super) struct Actor<'a> {
    output: &'a UnifiedCalcOutput,
    prefix: &'static str,
    /// State of the skill that the actor uses.
    pub(super) skill: &'a SkillState,
}

impl<'a> Actor<'a> {
    /// The player.
    pub(super) const fn player(output: &'a UnifiedCalcOutput) -> Self {
        Self {
            output,
            prefix: "",
            skill: &output.skill,
        }
    }

    /// The minion of the main skill, if it has one.
    pub(super) fn minion(output: &'a UnifiedCalcOutput) -> Option<Self> {
        let first = output.stats.range(MINION_PREFIX.to_owned()..).next();
        first
            .is_some_and(|(name, _)| name.starts_with(MINION_PREFIX))
            .then_some(Self {
                output,
                prefix: MINION_PREFIX,
                skill: &output.minion_skill,
            })
    }

    /// The name of an output of the actor in the whole calculation.
    pub(super) fn key(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }

    /// A numeric output.
    pub(super) fn number(&self, name: &str) -> Option<f64> {
        self.output.stats.get(&self.key(name)).copied()
    }

    /// Whether an output is true.
    pub(super) fn flag(&self, name: &str) -> bool {
        self.output.flags.get(&self.key(name)) == Some(&true)
    }

    /// Whether the calculation made a breakdown of `name`, even one that shows nothing.
    pub(super) fn has_breakdown(&self, name: &str) -> bool {
        self.output.breakdowns.get(&self.key(name)).is_some()
    }

    /// The breakdown of `name` that has something to show.
    pub(super) fn breakdown(&self, name: &str) -> Option<&'a CalcBreakdown> {
        let breakdown = self.output.breakdowns.get(&self.key(name))?;
        (!breakdown.is_empty()).then_some(breakdown)
    }

    /// A text output.
    pub(super) fn text(&self, name: &str) -> Option<&'a str> {
        self.output.strings.get(&self.key(name)).map(String::as_str)
    }

    /// The calculation of all actors.
    pub(super) const fn calculation(&self) -> &'a UnifiedCalcOutput {
        self.output
    }
}

impl LuaOutput for Actor<'_> {
    fn get(&self, name: &str) -> LuaValue {
        if let Some(number) = self.number(name) {
            return LuaValue::Number(number);
        }
        if let Some(text) = self.text(name) {
            return LuaValue::Text(text.to_owned());
        }
        match self.output.flags.get(&self.key(name)) {
            Some(&flag) => LuaValue::Bool(flag),
            None => LuaValue::Nil,
        }
    }
}
