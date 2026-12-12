//! The results of a calculation that a save writes in `<Build>` for other tools
//! (`Build.lua` `buildMode:Save`). Upstream does not read them when it loads a build.

use serde::{Deserialize, Serialize};

use super::reader::Reader;

/// A `<PlayerStat>` or a `<MinionStat>`: an output and its value as Lua `tostring` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedStat {
    /// Output name (`stat`), with the child name of a child stat, such as `MainHandAccuracy`.
    pub stat: String,
    /// Value (`value`).
    pub value: String,
}

/// A `<FullDPSSkill>`: a part of Full DPS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedFullDpsSkill {
    /// The count of two or more and the name, such as `2x Arc` (`stat`).
    pub stat: String,
    /// DPS of all copies (`value`).
    pub value: String,
    /// The part of the skill, or the minion and its skill (`skillPart`). Empty when none.
    pub skill_part: String,
    /// The skill of the best effect, or the trigger (`source`). Empty when none.
    pub source: String,
}

/// The `<Buffs>` lists of the Calcs tab. `PoE` 2 only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBuffs {
    /// Buffs (`buffList`).
    pub buff_list: Option<String>,
    /// Combat effects (`combatList`).
    pub combat_list: Option<String>,
    /// Curses (`curseList`).
    pub curse_list: Option<String>,
}

/// The calculated results in `<Build>`. A save writes them from the calculation of the build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalculatedResults {
    /// `<PlayerStat>` elements in file order.
    pub player_stats: Vec<SavedStat>,
    /// `<FullDPSSkill>` elements in file order.
    pub full_dps_skills: Vec<SavedFullDpsSkill>,
    /// `<MinionStat>` elements in file order.
    pub minion_stats: Vec<SavedStat>,
    /// `<Buffs>`.
    pub buffs: Option<SavedBuffs>,
}

impl CalculatedResults {
    /// The value of the first `<PlayerStat>` of `stat`.
    #[must_use]
    pub fn player_stat(&self, stat: &str) -> Option<&str> {
        self.player_stats
            .iter()
            .find(|saved| saved.stat == stat)
            .map(|saved| saved.value.as_str())
    }

    /// Reads the results of `<Build>`. An element without a stat or a value is left out, because
    /// upstream does not read them.
    pub(super) fn read(build: &mut Reader<'_, '_>) -> Self {
        let stats = |build: &mut Reader<'_, '_>, name: &str| -> Vec<SavedStat> {
            build
                .children(name)
                .into_iter()
                .filter_map(|mut stat| {
                    Some(SavedStat {
                        stat: stat.text("stat")?,
                        value: stat.text("value")?,
                    })
                })
                .collect()
        };
        let player_stats = stats(build, "PlayerStat");
        let minion_stats = stats(build, "MinionStat");
        let full_dps_skills = build
            .children("FullDPSSkill")
            .into_iter()
            .filter_map(|mut skill| {
                Some(SavedFullDpsSkill {
                    stat: skill.text("stat")?,
                    value: skill.text("value")?,
                    skill_part: skill.text("skillPart").unwrap_or_default(),
                    source: skill.text("source").unwrap_or_default(),
                })
            })
            .collect();
        let buffs = build.child("Buffs").map(|mut buffs| SavedBuffs {
            buff_list: buffs.text("buffList"),
            combat_list: buffs.text("combatList"),
            curse_list: buffs.text("curseList"),
        });
        Self {
            player_stats,
            full_dps_skills,
            minion_stats,
            buffs,
        }
    }
}
