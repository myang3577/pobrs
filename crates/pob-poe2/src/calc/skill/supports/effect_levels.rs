//! Skill level matching for gems and gemless item-granted skills (`CalcSetup.lua:555-589`).

use std::collections::BTreeSet;

use pob_core::mod_db::EvalConfig;
use pob_data_gen::game_data::{GemDef, SkillDef};

use crate::calc::skill::{RENAMED_SKILL_TYPES, keyword_flags_for_types, skill_type_id};
use crate::mod_parser::with_gem_types;

/// Builds the `EvalConfig` for `GemLevel` queries on `skill` (`effectIsType`,
/// `CalcSetup.lua:555-569, 2506-2509`).
///
/// Skills with gem data match through their gem tags. Item-granted skills without a gem match
/// through their own skill types when they have more than one level. Single-level or non-item
/// gemless skills receive no `GemLevel` modifiers (`None`).
pub(in crate::calc) fn effect_level_cfg(
    skill: &SkillDef,
    gem: Option<&GemDef>,
    mut cfg: EvalConfig,
    from_item: bool,
) -> Option<EvalConfig> {
    if let Some(gem) = gem {
        return Some(with_gem_types(cfg, Some(gem)));
    }
    if !from_item || skill.levels.len() <= 1 {
        return None;
    }
    let own_types: BTreeSet<String> = skill.skill_types.iter().cloned().collect();
    cfg.keyword_flags = keyword_flags_for_types(&own_types);
    cfg.skill_types.clear();
    for st in &skill.skill_types {
        cfg.skill_types.insert(skill_type_id(st));
        cfg.skill_types.insert(skill_type_id(&format!(
            "GemTag:{}",
            st.to_ascii_lowercase()
        )));
        if matches!(st.as_str(), "Fire" | "Cold" | "Lightning") {
            cfg.skill_types.insert(skill_type_id("GemTag:elemental"));
        }
        for &(renamed, older) in &RENAMED_SKILL_TYPES {
            if older == st {
                cfg.skill_types.insert(skill_type_id(&format!(
                    "GemTag:{}",
                    renamed.to_ascii_lowercase()
                )));
            }
        }
    }
    Some(cfg)
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
    use serde_json::{Value, json};

    use super::effect_level_cfg;
    use crate::calc::skill::with_global_quality;
    use crate::calc::tests::{constants, game_data, ranger_tree};

    fn item_skill(id: &str, levels: u32, types: &[&str]) -> Value {
        let level_defs: Vec<_> = (1..=levels)
            .map(|level| {
                json!({
                    "level": level, "level_requirement": level,
                    "stat_interpolation": [], "cost": {}, "reservation": {}
                })
            })
            .collect();
        json!({
            "id": id,
            "name": id,
            "is_support": false,
            "skill_types": types,
            "require_skill_types": [],
            "add_skill_types": [],
            "exclude_skill_types": [],
            "quality_stats": [],
            "alt_quality_stats": [],
            "levels": level_defs,
            "stat_sets": [{
                "base_flags": [], "stat_keys": [], "constant_stats": [],
                "stat_map": {}, "levels": []
            }]
        })
    }

    #[test]
    fn gemless_item_skill_matches_spell_elemental_and_all_but_not_cold_or_single_level()
    -> Result<(), String> {
        let data = game_data(
            &json!({
                "game": "poe2",
                "upstream_commit": "t",
                "gems": [],
                "skills": [
                    item_skill("TriggeredElementalDischargeOnConsumeIgnitePlayer", 20, &["Spell", "Fire", "Area"]),
                    item_skill("SingleLevelItemSkill", 1, &["Spell", "Fire"]),
                ]
            })
            .to_string(),
        )?;
        let skill = &data.skills[0];
        let one_level = &data.skills[1];
        let tree = ranger_tree(&[])?;
        let constants = constants()?;
        let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
        let mut db = ModDB::new();
        for line in [
            "+3 to Level of all Spell Skills",
            "+1 to Level of all Cold Skills",
            "+2 to Level of all Elemental Skills",
            "+4 to Level of all Skills with an Intelligence requirement",
        ] {
            let parsed = parser.parse_mod(line);
            assert!(parsed.is_complete(), "{line}");
            db.add_list(&parsed.mods);
        }

        // Fire Spell item skill gets +3 Spell and +2 Elemental, not +1 Cold or Int-req.
        let cfg = effect_level_cfg(skill, None, EvalConfig::default(), true)
            .ok_or("expected cfg for multi-level item skill")?;
        assert_eq!(db.sum(ModType::Base, &["GemLevel"], &cfg), 5.0);

        // Non-item gemless skill and single-level item skill get no GemLevel modifiers.
        assert!(effect_level_cfg(skill, None, EvalConfig::default(), false).is_none());
        assert!(effect_level_cfg(one_level, None, EvalConfig::default(), true).is_none());
        Ok(())
    }

    #[test]
    fn global_quality_applies_to_multi_level_gemless_item_skills() -> Result<(), String> {
        let data = game_data(
            &json!({
                "game": "poe2",
                "upstream_commit": "t",
                "gems": [],
                "skills": [
                    item_skill("TriggeredElementalDischargeOnConsumeIgnitePlayer", 20, &["Spell", "Fire"]),
                    item_skill("SingleLevelItemSkill", 1, &["Spell", "Fire"]),
                ]
            })
            .to_string(),
        )?;
        let xml = r#"<PathOfBuilding2><Build level="1" className="Ranger" mainSocketGroup="1"/>
            <Skills>
                <Skill enabled="true" source="Item:1:Staff">
                    <Gem nameSpec="Elemental Discharge" skillId="TriggeredElementalDischargeOnConsumeIgnitePlayer" quality="0" enabled="true"/>
                </Skill>
                <Skill enabled="true" source="Item:2:Staff">
                    <Gem nameSpec="Single" skillId="SingleLevelItemSkill" quality="0" enabled="true"/>
                </Skill>
            </Skills></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let boosted = with_global_quality(&doc, &data, 5.0).ok_or("expected boosted doc")?;
        assert_eq!(boosted.skill_sets[0].groups[0].gems[0].quality, Some(5));
        assert_eq!(boosted.skill_sets[0].groups[1].gems[0].quality, Some(0));
        Ok(())
    }
}
