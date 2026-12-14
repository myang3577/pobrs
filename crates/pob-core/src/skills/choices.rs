//! What the user can choose about the main skill of a build (`Build.lua`,
//! `RefreshSkillSelectControls`).

use serde::{Deserialize, Serialize};

/// The choices of a skill and their current values. The 1-based indexes are inside their lists.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillChoices {
    /// Names of the parts. Empty for a skill without a choice of parts.
    pub parts: Vec<String>,
    /// Selected 1-based part.
    pub part: u32,
    /// Number of stages. `None` for a skill without stages.
    pub stages: Option<u32>,
    /// Number of active mines, where 0 is not set. `None` for a skill without mines.
    pub mines: Option<u32>,
    /// Labels of the stat sets (`PoE` 2), also of one set. Empty for `PoE` 1.
    pub stat_sets: Vec<String>,
    /// Selected 1-based stat set.
    pub stat_set: u32,
    /// Choices of the minion of the skill. `None` for a skill without minions.
    pub minion: Option<MinionChoices>,
}

/// Where the minions come from that a skill can summon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MinionSource {
    /// The skill names them.
    Skill,
    /// They are the spectres of the build.
    Spectres,
    /// They are the tamed beasts of the build (`PoE` 2).
    Beasts,
    /// The skill has one minion, which wears an item set of the build.
    ItemSets,
}

/// The choices of the minion of a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinionChoices {
    /// Where the options come from.
    pub source: MinionSource,
    /// The minions or the item sets.
    pub options: Vec<MinionOption>,
    /// ID of the selected option. `None` when there are no options.
    pub selected: Option<String>,
    /// Names of the skills of the minion.
    pub skills: Vec<String>,
    /// Selected 1-based skill of the minion.
    pub skill: u32,
    /// Labels of the stat sets of the minion skill (`PoE` 2), also of one set. Empty for `PoE` 1
    /// and without a minion skill.
    pub stat_sets: Vec<String>,
    /// Selected 1-based stat set of the minion skill.
    pub stat_set: u32,
}

/// A minion or an item set that the user can select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinionOption {
    /// Minion type ID, or the number of the item set.
    pub id: String,
    /// Display name.
    pub name: String,
}

impl MinionOption {
    /// The item sets of a build, which a minion can wear.
    #[must_use]
    pub fn item_sets(doc: &crate::build_xml::BuildDocument) -> Vec<Self> {
        doc.item_sets
            .iter()
            .map(|set| Self {
                id: set.id.to_string(),
                name: set
                    .title
                    .clone()
                    .unwrap_or_else(|| "Default Item Set".to_owned()),
            })
            .collect()
    }
}

/// `names`, or no names when they give no choice.
#[must_use]
pub fn choice_names(names: Vec<String>) -> Vec<String> {
    if names.len() > 1 { names } else { Vec::new() }
}
