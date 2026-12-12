//! Calculation output.

use std::collections::BTreeMap;

use pob_core::build_xml::PartyExports;
use pob_core::skills::choices::SkillChoices;
use pob_core::{CalcWarnings, FullDpsPart, FullDpsSkillRow, MINION_STAT_PREFIX, SkillState};

/// Output of one calculation, keyed like upstream `mainOutput`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Poe1CalcOutput {
    /// Numeric stats such as `Life` and `FireResist`.
    pub stats: BTreeMap<String, f64>,
    /// Boolean stats such as `ChaosInoculation`.
    pub flags: BTreeMap<String, bool>,
    /// Text stats.
    pub text: BTreeMap<String, String>,
    /// Contributions from skills included in Full DPS.
    pub full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the main skill, when a gem grants it.
    pub skill_choices: Option<SkillChoices>,
    /// Parts of Full DPS with a DPS above zero.
    pub full_dps_parts: Vec<FullDpsPart>,
    /// State of the main skill of the player.
    pub skill: SkillState,
    /// Name of the trigger of the main skill (`infoTrigger`).
    pub trigger_name: Option<String>,
    /// Whether the main skill has a trigger that nothing sets off, so its DPS is that of a
    /// self-cast skill ("DPS reported assuming Self-Cast", `infoMessage2`).
    pub assumes_self_cast: bool,
    /// State of the skill of the minion of the main skill.
    pub minion_skill: SkillState,
    /// The buffs that the build exports for party members, with "Export Support" on
    /// (`buffExports`).
    pub party_exports: Option<PartyExports>,
    /// Problems that the calculation finds.
    pub calc_warnings: CalcWarnings,
}

impl Poe1CalcOutput {
    /// Returns a numeric stat, or `0.0` when it is not set.
    #[must_use]
    pub fn stat(&self, name: &str) -> f64 {
        self.stats.get(name).copied().unwrap_or(0.0)
    }

    /// Sets a numeric stat. A non-finite value removes the stat, because `NaN` and infinity
    /// become JSON `null` at the IPC boundary.
    pub fn set(&mut self, name: &str, value: f64) {
        if value.is_finite() {
            self.stats.insert(name.to_owned(), value);
        } else {
            self.stats.remove(name);
        }
    }

    /// Sets a numeric stat that can be infinite, such as the chaos damage that an immune character
    /// can take.
    pub fn set_unbounded(&mut self, name: &str, value: f64) {
        pob_core::set_unbounded_stat(&mut self.stats, name, value);
    }

    /// Adds the stats of the minion of the main skill, with the prefix of minion stats.
    pub(super) fn add_minion(&mut self, minion: &Self) {
        let key = |name: &String| format!("{MINION_STAT_PREFIX}{name}");
        self.minion_skill.clone_from(&minion.skill);
        let stats = minion.stats.iter();
        self.stats
            .extend(stats.map(|(name, value)| (key(name), *value)));
        let flags = minion.flags.iter();
        self.flags
            .extend(flags.map(|(name, value)| (key(name), *value)));
        let text = minion.text.iter();
        self.text
            .extend(text.map(|(name, value)| (key(name), value.clone())));
    }

    /// Sets a boolean stat.
    pub fn set_flag(&mut self, name: &str, value: bool) {
        self.flags.insert(name.to_owned(), value);
    }
}
