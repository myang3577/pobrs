//! Reader for `<Skills>` socket groups and gems.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::minion::MinionChoiceNames;
use super::reader::Reader;
use super::unmodelled::{Unmodelled, part_key};
use super::{BuildXmlError, CalcsChoices, GemSpec, SkillGroup, SkillSet};

/// The weapon sets that a skill group can use (`set1`, `set2`, `set3`). `PoE` 2 only.
///
/// At least one set is always enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillWeaponSets {
    /// Whether the group can use weapon set 1.
    pub set1: bool,
    /// Whether the group can use weapon set 2.
    pub set2: bool,
    /// Whether the group can use weapon set 3.
    pub set3: bool,
}

impl Default for SkillWeaponSets {
    fn default() -> Self {
        Self::ALL
    }
}

impl SkillWeaponSets {
    /// All three weapon sets enabled.
    pub const ALL: Self = Self {
        set1: true,
        set2: true,
        set3: true,
    };

    /// Returns the choice of `set1`, `set2`, and `set3`. A group always uses at least one set, so
    /// disabling all three enables all three.
    #[must_use]
    pub const fn from_flags(set1: bool, set2: bool, set3: bool) -> Self {
        if set1 || set2 || set3 {
            Self { set1, set2, set3 }
        } else {
            Self::ALL
        }
    }

    /// Reads optional XML attributes (`set1`, `set2`, `set3`), matching `SkillsTab:LoadSkill`.
    /// Groups saved before set 3 existed join set 3 only when both previous sets were enabled.
    #[must_use]
    pub const fn from_xml(set1: Option<bool>, set2: Option<bool>, set3: Option<bool>) -> Self {
        let s1 = match set1 {
            Some(value) => value,
            None => true,
        };
        let s2 = match set2 {
            Some(value) => value,
            None => true,
        };
        let s3 = match set3 {
            Some(value) => value,
            None => s1 && s2,
        };
        Self::from_flags(s1, s2, s3)
    }

    /// Returns a choice restricted to a single weapon set (`1`, `2`, or `3`).
    #[must_use]
    pub const fn only(set: u32) -> Self {
        match set {
            1 => Self {
                set1: true,
                set2: false,
                set3: false,
            },
            2 => Self {
                set1: false,
                set2: true,
                set3: false,
            },
            3 => Self {
                set1: false,
                set2: false,
                set3: true,
            },
            _ => Self::ALL,
        }
    }

    /// Returns whether the group can use weapon set `set` (`1`, `2`, or `3`).
    #[must_use]
    pub const fn contains(self, set: u32) -> bool {
        match set {
            1 => self.set1,
            2 => self.set2,
            3 => self.set3,
            _ => false,
        }
    }

    /// Returns `[set1, set2, set3]`.
    #[must_use]
    pub const fn as_array(self) -> [bool; 3] {
        [self.set1, self.set2, self.set3]
    }

    /// Returns whether every available weapon set in `1..=count` is enabled.
    #[must_use]
    pub const fn is_all_in(self, count: u32) -> bool {
        self.set1 && self.set2 && (count < 3 || self.set3)
    }

    /// Returns the weapon set that the group uses when `item_weapon_set` is active: the active set
    /// if enabled, otherwise the first enabled set (`SkillsTab:GetSocketGroupWeaponSet`).
    #[must_use]
    pub const fn active_set(self, item_weapon_set: u32) -> u32 {
        if self.contains(item_weapon_set) {
            return item_weapon_set;
        }
        if self.set1 {
            1
        } else if self.set2 {
            2
        } else if self.set3 {
            3
        } else {
            item_weapon_set
        }
    }
}

/// Skills section values: active skill set ID and skill sets.
pub(super) type SkillsSection = (u32, Vec<SkillSet>);

/// Reads the skill sets of a `<Skills>` element.
///
/// Legacy files put `<Skill>` elements directly under `<Skills>`. They become skill set 1.
pub(super) fn read_skills(skills: &mut Reader<'_, '_>) -> Result<SkillsSection, BuildXmlError> {
    let active = skills.parse_or("activeSkillSet", 1)?;
    let mut sets = skills
        .children("SkillSet")
        .into_iter()
        .map(|mut set| {
            Ok(SkillSet {
                id: set.parse_or("id", 1)?,
                title: set.text("title"),
                groups: read_groups(&mut set)?,
                unmodelled: set.unmodelled()?,
            })
        })
        .collect::<Result<Vec<_>, BuildXmlError>>()?;
    if sets.is_empty() {
        let groups = read_groups(skills)?;
        if !groups.is_empty() {
            sets.push(SkillSet {
                id: 1,
                title: None,
                groups,
                unmodelled: Unmodelled::default(),
            });
        }
    }
    Ok((active, sets))
}

/// Reads the skill groups. `PoB` 2 also saves the settings of groups that the build no longer
/// has, with `removed="true"`. They are not groups of the build.
fn read_groups(parent: &mut Reader<'_, '_>) -> Result<Vec<SkillGroup>, BuildXmlError> {
    parent
        .children_where(|node| {
            node.has_tag_name("Skill") && node.attribute("removed") != Some("true")
        })
        .into_iter()
        .map(read_group)
        .collect()
}

fn read_group(mut node: Reader<'_, '_>) -> Result<SkillGroup, BuildXmlError> {
    let legacy_enabled = node.flag("active", false);
    let legacy_skill_part = node.parse("skillPart")?;
    let mut gems = node
        .children("Gem")
        .into_iter()
        .map(read_gem)
        .collect::<Result<Vec<_>, _>>()?;
    if let (Some(part), Some(gem)) = (legacy_skill_part, gems.first_mut()) {
        gem.skill_part = Some(part);
    }
    let set1 = node.attribute("set1").map(|value| value == "true");
    let set2 = node.attribute("set2").map(|value| value == "true");
    let set3 = node.attribute("set3").map(|value| value == "true");
    Ok(SkillGroup {
        slot: node.text("slot"),
        enabled: node.flag("enabled", false) || legacy_enabled,
        label: node.text("label"),
        source: node.text("source"),
        imbued_support: node.text("imbuedSupport").filter(|s| !s.is_empty()),
        main_active_skill: node.parse_or("mainActiveSkill", 1)?,
        main_active_skill_calcs: node.parse_or("mainActiveSkillCalcs", 1)?,
        include_in_full_dps: node.flag("includeInFullDPS", false),
        group_count: node.parse("groupCount")?,
        weapon_sets: SkillWeaponSets::from_xml(set1, set2, set3),
        gems,
        unmodelled: node.unmodelled()?,
    })
}

/// Parses a number like Lua `tonumber` and keeps it only when it is a whole number that fits.
fn integral_i32(value: &str) -> Option<i32> {
    let number: f64 = value.parse().ok()?;
    let in_range = number >= f64::from(i32::MIN) && number <= f64::from(i32::MAX);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is integral and in range"
    )]
    (number.is_finite() && number.fract() == 0.0 && in_range).then_some(number as i32)
}

fn read_gem(mut node: Reader<'_, '_>) -> Result<GemSpec, BuildXmlError> {
    let mut parts = Unmodelled::default();
    let stat_set_indexes = read_stat_set_indexes(&mut node, "StatSetIndex", &mut parts)?;
    let minion = MinionChoiceNames::MAIN.read(&mut node, &mut parts)?;
    let calcs = read_calcs_choices(&mut node, &mut parts)?;
    Ok(GemSpec {
        name_spec: node.text("nameSpec").unwrap_or_default(),
        skill_id: node.text("skillId"),
        gem_id: node.text("gemId"),
        variant_id: node.text("variantId"),
        level: node.parse("level")?,
        // Upstream reads `tonumber(corruptLevel) or 0`, so a malformed value is not an error.
        corrupt_level: node
            .text("corruptLevel")
            .and_then(|value| integral_i32(value.trim()))
            .unwrap_or(0),
        corrupted: node.flag("corrupted", false),
        quality: node.parse("quality")?,
        quality_id: node.text("qualityId"),
        enabled: node.flag("enabled", true),
        count: node.parse_or("count", 1)?,
        enable_global1: node.flag("enableGlobal1", true),
        enable_global2: node.flag("enableGlobal2", false),
        skill_part: node.parse("skillPart")?,
        minion,
        calcs,
        skill_minion_item_set: node.parse("skillMinionItemSet")?,
        skill_mine_count: node.parse("skillMineCount")?,
        skill_stage_count: node.parse("skillStageCount")?,
        stat_set_indexes,
        unmodelled: Unmodelled {
            parts: parts.parts,
            ..node.unmodelled()?
        },
    })
}

fn read_calcs_choices(
    node: &mut Reader<'_, '_>,
    parts: &mut Unmodelled,
) -> Result<CalcsChoices, BuildXmlError> {
    Ok(CalcsChoices {
        skill_part: node.parse("skillPartCalcs")?,
        minion: MinionChoiceNames::CALCS.read(node, parts)?,
        skill_minion_item_set: node.parse("skillMinionItemSetCalcs")?,
        skill_mine_count: node.parse("skillMineCountCalcs")?,
        skill_stage_count: node.parse("skillStageCountCalcs")?,
        stat_set_indexes: read_stat_set_indexes(node, "StatSetCalcsIndex", parts)?,
    })
}

/// Reads the child elements `name`. It adds the data that the model does not read to `parts`.
fn read_stat_set_indexes(
    node: &mut Reader<'_, '_>,
    name: &str,
    parts: &mut Unmodelled,
) -> Result<BTreeMap<String, u32>, BuildXmlError> {
    let mut indexes = BTreeMap::new();
    for mut child in node.children(name) {
        let granted_effect = child.text("grantedEffect").filter(|s| !s.is_empty());
        let index = child.parse("index")?;
        if let (Some(granted_effect), Some(index)) = (granted_effect, index) {
            parts.add_part(part_key(name, &granted_effect), child.unmodelled()?);
            indexes.insert(granted_effect, index);
        }
    }
    Ok(indexes)
}

#[cfg(test)]
mod tests {
    use crate::build_xml::BuildDocument;

    #[test]
    fn parses_gem_skill_part() -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build level="1"/><Skills activeSkillSet="1"><SkillSet id="1">
                <Skill enabled="true">
                  <Gem nameSpec="Tornado" skillId="TornadoAlt" level="20" skillPart="3"/>
                  <Gem nameSpec="Frost" level="17"/>
                </Skill></SkillSet></Skills></PathOfBuilding>"#,
        )?;
        let gems = &doc.skill_sets[0].groups[0].gems;
        assert_eq!(gems[0].skill_part, Some(3));
        assert_eq!(gems[1].skill_part, None);
        Ok(())
    }

    #[test]
    fn parses_and_serializes_gem_minion_item_set() -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build level="1"/><Skills activeSkillSet="1"><SkillSet id="1">
                <Skill enabled="true">
                  <Gem nameSpec="Animate Guardian" skillMinionItemSet="3"/>
                  <Gem nameSpec="Frost"/>
                </Skill></SkillSet></Skills></PathOfBuilding>"#,
        )?;
        let gems = &doc.skill_sets[0].groups[0].gems;
        assert_eq!(gems[0].skill_minion_item_set, Some(3));
        assert_eq!(gems[1].skill_minion_item_set, None);
        let json = serde_json::to_string(&gems[0])?;
        assert_eq!(
            serde_json::from_str::<crate::build_xml::GemSpec>(&json)?,
            gems[0]
        );
        assert!(!serde_json::to_string(&gems[1])?.contains("skill_minion_item_set"));
        Ok(())
    }

    #[test]
    fn parses_gem_corrupt_level_attribute() -> Result<(), Box<dyn std::error::Error>> {
        let xml = r#"<PathOfBuilding2><Build level="1" className="Witch"/>
            <Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
                <Gem nameSpec="Spark" level="20" corruptLevel="1" quality="20" enabled="true"/>
                <Gem nameSpec="Arc" level="19" corruptLevel="-1" quality="0" enabled="true"/>
                <Gem nameSpec="Comet" level="18" quality="0" enabled="true"/>
            </Skill></SkillSet></Skills></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(xml)?;
        let gems = &doc.skill_sets[0].groups[0].gems;
        assert_eq!(gems[0].corrupt_level, 1);
        assert_eq!(gems[1].corrupt_level, -1);
        assert_eq!(gems[2].corrupt_level, 0);
        Ok(())
    }

    #[test]
    fn parses_gem_corrupt_level_leniently() -> Result<(), Box<dyn std::error::Error>> {
        let xml = r#"<PathOfBuilding2><Build level="1" className="Witch"/>
            <Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
                <Gem nameSpec="Spark" level="20" corruptLevel="1.0" corrupted="true"/>
                <Gem nameSpec="Arc" level="19" corruptLevel="abc" corrupted="false"/>
                <Gem nameSpec="Comet" level="18" corruptLevel=""/>
            </Skill></SkillSet></Skills></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(xml)?;
        let gems = &doc.skill_sets[0].groups[0].gems;
        assert_eq!(
            gems.iter().map(|g| g.corrupt_level).collect::<Vec<_>>(),
            [1, 0, 0]
        );
        assert_eq!(
            gems.iter().map(|g| g.corrupted).collect::<Vec<_>>(),
            [true, false, false]
        );
        Ok(())
    }

    #[test]
    fn parses_skill_imbued_support_attribute() -> Result<(), Box<dyn std::error::Error>> {
        let xml = r#"<PathOfBuilding><Build level="1" className="Witch"/>
            <Skills activeSkillSet="1"><SkillSet id="1">
                <Skill enabled="true" imbuedSupport="Arrogance"/>
                <Skill enabled="true" imbuedSupport=""/>
                <Skill enabled="true"/>
            </SkillSet></Skills></PathOfBuilding>"#;
        let doc = BuildDocument::parse(xml)?;
        let groups = &doc.skill_sets[0].groups;
        assert_eq!(groups[0].imbued_support.as_deref(), Some("Arrogance"));
        assert_eq!(groups[1].imbued_support, None);
        assert_eq!(groups[2].imbued_support, None);
        Ok(())
    }

    #[test]
    fn parses_and_serializes_mine_stage_and_group_counts() -> Result<(), Box<dyn std::error::Error>>
    {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build level="1"/><Skills activeSkillSet="1"><SkillSet id="1">
                <Skill enabled="true" groupCount="3" includeInFullDPS="true">
                  <Gem nameSpec="Exsanguinate" skillMineCount="5" skillStageCount="4"/>
                  <Gem nameSpec="Frost"/>
                </Skill>
                <Skill enabled="true"/>
            </SkillSet></Skills></PathOfBuilding>"#,
        )?;
        let groups = &doc.skill_sets[0].groups;
        assert_eq!(groups[0].group_count, Some(3));
        assert_eq!(groups[1].group_count, None);
        assert_eq!(groups[0].gems[0].skill_mine_count, Some(5));
        assert_eq!(groups[0].gems[0].skill_stage_count, Some(4));
        assert_eq!(groups[0].gems[1].skill_mine_count, None);
        assert_eq!(groups[0].gems[1].skill_stage_count, None);

        let group_json = serde_json::to_string(&groups[0])?;
        assert_eq!(
            serde_json::from_str::<crate::build_xml::SkillGroup>(&group_json)?,
            groups[0]
        );
        let empty_group_json = serde_json::to_string(&groups[1])?;
        assert!(!empty_group_json.contains("group_count"));
        let empty_gem_json = serde_json::to_string(&groups[0].gems[1])?;
        assert!(!empty_gem_json.contains("skill_mine_count"));
        assert!(!empty_gem_json.contains("skill_stage_count"));
        Ok(())
    }
}
