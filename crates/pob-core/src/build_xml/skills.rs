//! Reader for `<Skills>` socket groups and gems.

use std::collections::BTreeMap;

use roxmltree::Node;

use super::BuildXmlError;
use super::attrs::{elements, flag, parse, parse_or, text};
use super::{GemSpec, SkillGroup, SkillSet};

/// Reads the skill sets of a `<Skills>` element.
///
/// Legacy files put `<Skill>` elements directly under `<Skills>`. They become skill set 1.
pub(super) fn read_skills(skills: Node<'_, '_>) -> Result<(u32, Vec<SkillSet>), BuildXmlError> {
    let active = parse_or(skills, "activeSkillSet", 1)?;
    let mut sets = elements(skills)
        .filter(|n| n.has_tag_name("SkillSet"))
        .map(|set| {
            Ok(SkillSet {
                id: parse_or(set, "id", 1)?,
                title: text(set, "title"),
                groups: read_groups(set)?,
            })
        })
        .collect::<Result<Vec<_>, BuildXmlError>>()?;
    let legacy = read_groups(skills)?;
    if sets.is_empty() && !legacy.is_empty() {
        sets.push(SkillSet {
            id: 1,
            title: None,
            groups: legacy,
        });
    }
    Ok((active, sets))
}

fn read_groups(parent: Node<'_, '_>) -> Result<Vec<SkillGroup>, BuildXmlError> {
    elements(parent)
        .filter(|n| n.has_tag_name("Skill"))
        .map(read_group)
        .collect()
}

fn read_group(node: Node<'_, '_>) -> Result<SkillGroup, BuildXmlError> {
    Ok(SkillGroup {
        slot: text(node, "slot"),
        enabled: flag(node, "enabled", false) || flag(node, "active", false),
        label: text(node, "label"),
        source: text(node, "source"),
        imbued_support: text(node, "imbuedSupport").filter(|s| !s.is_empty()),
        main_active_skill: parse_or(node, "mainActiveSkill", 1)?,
        include_in_full_dps: flag(node, "includeInFullDPS", false),
        group_count: parse(node, "groupCount")?,
        gems: elements(node)
            .filter(|n| n.has_tag_name("Gem"))
            .map(read_gem)
            .collect::<Result<_, _>>()?,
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

fn read_gem(node: Node<'_, '_>) -> Result<GemSpec, BuildXmlError> {
    Ok(GemSpec {
        name_spec: text(node, "nameSpec").unwrap_or_default(),
        skill_id: text(node, "skillId"),
        gem_id: text(node, "gemId"),
        variant_id: text(node, "variantId"),
        level: parse(node, "level")?,
        // Upstream reads `tonumber(corruptLevel) or 0`, so a malformed value is not an error.
        corrupt_level: text(node, "corruptLevel")
            .and_then(|value| integral_i32(value.trim()))
            .unwrap_or(0),
        corrupted: flag(node, "corrupted", false),
        quality: parse(node, "quality")?,
        quality_id: text(node, "qualityId"),
        enabled: flag(node, "enabled", true),
        count: parse_or(node, "count", 1)?,
        enable_global1: flag(node, "enableGlobal1", true),
        enable_global2: flag(node, "enableGlobal2", false),
        skill_part: parse(node, "skillPart")?,
        skill_minion_item_set: parse(node, "skillMinionItemSet")?,
        skill_mine_count: parse(node, "skillMineCount")?,
        skill_stage_count: parse(node, "skillStageCount")?,
        stat_set_indexes: read_stat_set_indexes(node)?,
    })
}

fn read_stat_set_indexes(node: Node<'_, '_>) -> Result<BTreeMap<String, u32>, BuildXmlError> {
    let mut indexes = BTreeMap::new();
    for child in elements(node).filter(|n| n.has_tag_name("StatSetIndex")) {
        let Some(granted_effect) = text(child, "grantedEffect").filter(|s| !s.is_empty()) else {
            continue;
        };
        if let Some(index) = parse::<u32>(child, "index")? {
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
