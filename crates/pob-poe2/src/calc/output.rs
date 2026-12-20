//! Result types of the calculation.

use std::collections::BTreeMap;

use pob_core::breakdown::Breakdowns;
use pob_core::build_xml::PartyExports;
use pob_core::mod_db::ModQueryResult;
use pob_core::skills::choices::SkillChoices;
use pob_core::{CalcWarnings, FullDpsPart, FullDpsSkillRow, MINION_STAT_PREFIX, SkillState};
use pob_data_gen::game_data::ConfigUsage;

use super::ItemCardContext;

/// Spirit reserved by one skill group in the active skill set.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GroupSpiritReservation {
    /// Zero-based index in the input active skill set.
    pub group_index: usize,
    /// Flat Spirit reserved, before the total is capped at maximum Spirit.
    pub flat: f64,
    /// Percentage of maximum Spirit reserved, before aggregate rounding and capping.
    pub percent: f64,
    /// Whether this group reserves Spirit in this calculation. This is not the group `enabled`
    /// attribute: an enabled group is inactive when its weapon-swap slot is not in use, and a
    /// granted group is inactive when an adopted legacy group took its place. Inactive rows have
    /// zero `flat` and `percent`.
    pub active: bool,
}

/// Calculated stats, keyed by the upstream `mainOutput` stat name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CalcOutput {
    /// Numeric stats, for example `Life`.
    pub numbers: BTreeMap<String, f64>,
    /// Boolean stats, for example `ChaosInoculation`.
    pub flags: BTreeMap<String, bool>,
    /// Text stats.
    pub strings: BTreeMap<String, String>,
    /// The breakdowns of the Calcs tab, when the calculation makes them.
    pub breakdowns: Option<Breakdowns>,
    /// The buffs that the build exports for party members, with "Export Support" on
    /// (`buffExports`).
    pub party_exports: Option<PartyExports>,
    /// Spirit reservation by active-set skill group, in group order.
    pub group_spirit_reservations: Vec<GroupSpiritReservation>,
    /// Contributions from skills included in Full DPS.
    pub full_dps_skills: Vec<FullDpsSkillRow>,
    /// Choices of the main skill, when a gem grants it.
    pub skill_choices: Option<SkillChoices>,
    /// Parts of Full DPS with a DPS above zero.
    pub full_dps_parts: Vec<FullDpsPart>,
    /// State of the main skill of the player.
    pub skill: SkillState,
    /// State of the skill of the minion of the main skill.
    pub minion_skill: SkillState,
    /// Problems of the build that the sidebar shows.
    pub calc_warnings: CalcWarnings,
}

impl CalcOutput {
    /// An empty output that makes breakdowns when `self` makes them, for a part of the
    /// calculation such as the pass of one weapon.
    #[must_use]
    pub fn child(&self) -> Self {
        Self {
            breakdowns: self.breakdowns.as_ref().map(|_| Breakdowns::default()),
            ..Self::default()
        }
    }

    /// The breakdowns, when the calculation makes them.
    pub fn breakdown(&mut self) -> Option<&mut Breakdowns> {
        self.breakdowns.as_mut()
    }

    /// Returns a numeric stat.
    #[must_use]
    pub fn number(&self, name: &str) -> Option<f64> {
        self.numbers.get(name).copied()
    }

    /// Returns a boolean stat.
    #[must_use]
    pub fn flag(&self, name: &str) -> Option<bool> {
        self.flags.get(name).copied()
    }

    /// Returns a text stat.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        self.strings.get(name).map(String::as_str)
    }

    /// Sets a numeric stat, removing any previous entry if `value` is not finite.
    pub fn set(&mut self, name: &str, value: f64) {
        if value.is_finite() {
            self.numbers.insert(name.to_owned(), value);
        } else {
            self.numbers.remove(name);
        }
    }

    /// Sets a numeric stat that can be infinite, such as the chaos damage that an immune character
    /// can take.
    pub fn set_unbounded(&mut self, name: &str, value: f64) {
        pob_core::set_unbounded_stat(&mut self.numbers, name, value);
    }

    /// Adds the stats and the breakdowns of the minion of the main skill, with the prefix of minion
    /// stats.
    pub fn add_minion(&mut self, minion: &Self) {
        let key = |name: &String| format!("{MINION_STAT_PREFIX}{name}");
        self.minion_skill.clone_from(&minion.skill);
        self.numbers.extend(
            minion
                .numbers
                .iter()
                .map(|(name, value)| (key(name), *value)),
        );
        self.flags
            .extend(minion.flags.iter().map(|(name, value)| (key(name), *value)));
        self.strings.extend(
            minion
                .strings
                .iter()
                .map(|(name, value)| (key(name), value.clone())),
        );
        Breakdowns::add_minion(self.breakdowns.as_mut(), minion.breakdowns.as_ref());
    }

    /// Sets a boolean stat.
    pub fn set_flag(&mut self, name: &str, value: bool) {
        self.flags.insert(name.to_owned(), value);
    }

    /// Sets a text stat.
    pub fn set_text(&mut self, name: &str, value: &str) {
        self.strings.insert(name.to_owned(), value.to_owned());
    }

    /// Returns the number of stats of every type.
    #[must_use]
    pub fn len(&self) -> usize {
        self.numbers.len() + self.flags.len() + self.strings.len()
    }

    /// Returns `true` when no stat is set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Output of [`calculate_build`](super::calculate_build).
#[derive(Debug, Clone, PartialEq)]
pub struct CalcResult {
    /// Weapon set selected for the main skill (`1`, `2`, or `3`).
    pub weapon_set: u32,
    /// Calculated stats.
    pub output: CalcOutput,
    /// Messages about input that the calculation could not use.
    pub warnings: Vec<String>,
    /// Modifiers of the queries, in the order of the queries.
    pub mods: Vec<ModQueryResult>,
    /// How the build uses the config options, if the request asks for it.
    pub config_usage: Option<ConfigUsage>,
    /// What the build gives the cards of items, if the request asks for it.
    pub item_card: Option<ItemCardContext>,
}

impl Default for CalcResult {
    fn default() -> Self {
        Self {
            weapon_set: 1,
            output: CalcOutput::default(),
            warnings: Vec::new(),
            mods: Vec::new(),
            config_usage: None,
            item_card: None,
        }
    }
}
