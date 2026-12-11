//! Reader for the minion and the minion skill that a gem selects.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::reader::Reader;
use super::unmodelled::{Unmodelled, part_key};
use super::{BuildXmlError, GemSpec};

/// The minion of a skill, and the skill of the minion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinionChoice {
    /// Minion type ID (`skillMinion`). Absent for the first minion of the skill.
    pub minion: Option<String>,
    /// 1-based index of the minion skill (`skillMinionSkill`). Absent for the first skill.
    pub skill: Option<u32>,
    /// Selected 1-based stat set index by minion skill index, by the granted effect ID of the
    /// skill that summons the minion (`<MinionSkillIndexLookup>`). `PoE` 2 only.
    pub stat_sets: BTreeMap<String, BTreeMap<u32, u32>>,
}

impl MinionChoice {
    /// Returns whether nothing is selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Selected 1-based stat set of the minion skill `skill`, where `summon` is the granted effect
    /// ID of the skill that summons the minion.
    #[must_use]
    pub fn stat_set(&self, summon: &str, skill: u32) -> Option<u32> {
        self.stat_sets.get(summon)?.get(&skill).copied()
    }
}

/// XML names of a [`MinionChoice`].
#[derive(Debug, Clone, Copy)]
pub struct MinionChoiceNames {
    /// Attribute of [`MinionChoice::minion`].
    pub minion: &'static str,
    /// Attribute of [`MinionChoice::skill`].
    pub skill: &'static str,
    /// Element of [`MinionChoice::stat_sets`]. It has one `<MinionSkillIndexMap>` for each skill.
    pub stat_sets: &'static str,
}

impl MinionChoiceNames {
    /// Names of [`GemSpec::minion`].
    pub const MAIN: Self = Self {
        minion: "skillMinion",
        skill: "skillMinionSkill",
        stat_sets: "MinionSkillIndexLookup",
    };
    /// Names of [`GemSpec::minion_calcs`].
    pub const CALCS: Self = Self {
        minion: "skillMinionCalcs",
        skill: "skillMinionSkillCalcs",
        stat_sets: "MinionSkillIndexLookupCalcs",
    };

    /// Reads the choice of a `<Gem>`. It adds the data that the model does not read to `parts`.
    pub(super) fn read(
        self,
        gem: &mut Reader<'_, '_>,
        parts: &mut Unmodelled,
    ) -> Result<MinionChoice, BuildXmlError> {
        let mut stat_sets = BTreeMap::new();
        let lookups =
            gem.children_where(|node| node.has_tag_name(self.stat_sets) && has_effect(node));
        for mut lookup in lookups {
            let effect = lookup.text("grantedEffect").unwrap_or_default();
            let mut indexes = BTreeMap::new();
            for mut map in lookup.children("MinionSkillIndexMap") {
                if let (Some(skill), Some(set)) =
                    (map.parse("skillIndex")?, map.parse("statSetIndex")?)
                {
                    indexes.insert(skill, set);
                }
            }
            parts.add_part(part_key(self.stat_sets, &effect), lookup.unmodelled()?);
            stat_sets.insert(effect, indexes);
        }
        Ok(MinionChoice {
            minion: gem.text(self.minion).filter(|id| !id.is_empty()),
            skill: gem.parse(self.skill)?,
            stat_sets,
        })
    }
}

fn has_effect(node: roxmltree::Node<'_, '_>) -> bool {
    node.attribute("grantedEffect")
        .is_some_and(|effect| !effect.is_empty())
}

/// Reads the minion types of the `<Build>` child elements named `name`.
pub(super) fn read_minion_types(build: &mut Reader<'_, '_>, name: &str) -> Vec<String> {
    build
        .children_where(|node| node.has_tag_name(name) && node.attribute("id").is_some())
        .into_iter()
        .filter_map(|mut node| node.text("id"))
        .collect()
}

impl GemSpec {
    /// The minion choices of the gem, with their XML names.
    #[must_use]
    pub fn minion_choices(&self) -> [(MinionChoiceNames, &MinionChoice); 2] {
        [
            (MinionChoiceNames::MAIN, &self.minion),
            (MinionChoiceNames::CALCS, &self.minion_calcs),
        ]
    }
}

#[cfg(test)]
mod tests {
    use crate::build_xml::BuildDocument;

    #[test]
    fn reads_the_minion_and_the_minion_skill_of_a_gem() -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding2><Build level="1">
                <Spectre id="Metadata/Monsters/A"/><Spectre/><Spectre id="Metadata/Monsters/B"/>
                <BeastCompanion id="Metadata/Monsters/C"/></Build>
                <Skills><SkillSet id="1"><Skill enabled="true">
                  <Gem nameSpec="Spectre" skillMinion="Metadata/Monsters/B" skillMinionSkill="2"
                    skillMinionCalcs="Metadata/Monsters/A" skillMinionSkillCalcs="3">
                    <MinionSkillIndexLookup grantedEffect="SummonSpectrePlayer">
                      <MinionSkillIndexMap skillIndex="2" statSetIndex="4"/>
                    </MinionSkillIndexLookup>
                  </Gem>
                  <Gem nameSpec="Spark" skillMinion=""/>
                </Skill></SkillSet></Skills></PathOfBuilding2>"#,
        )?;
        assert_eq!(
            doc.meta.spectres,
            ["Metadata/Monsters/A", "Metadata/Monsters/B"]
        );
        assert_eq!(doc.meta.beast_companions, ["Metadata/Monsters/C"]);
        let gems = &doc.skill_sets[0].groups[0].gems;
        assert_eq!(
            gems[0].minion.minion.as_deref(),
            Some("Metadata/Monsters/B")
        );
        assert_eq!(gems[0].minion.skill, Some(2));
        assert_eq!(gems[0].minion.stat_set("SummonSpectrePlayer", 2), Some(4));
        assert_eq!(gems[0].minion.stat_set("SummonSpectrePlayer", 1), None);
        assert_eq!(
            gems[0].minion_calcs.minion.as_deref(),
            Some("Metadata/Monsters/A")
        );
        assert_eq!(gems[0].minion_calcs.skill, Some(3));
        assert!(gems[1].minion.is_empty() && gems[1].minion_calcs.is_empty());
        Ok(())
    }
}
