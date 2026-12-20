//! Compares the gems and granted effects of the skill files that `pob-data-gen export-skills`
//! writes with upstream's, as the game data export encodes both (`export_upstream_skills.lua`).
//! A row is a gem, a skill, a level of a skill, a stat set, or a level of a stat set, so a
//! changed level changes one row.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::compare::{Rows, compare_json_rows};
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;

/// The `gems` and `skills` keys of a game data bundle, plus the `PoE` 2 skill icons that the
/// asset export reads from the same skill files.
#[derive(Deserialize)]
pub(in crate::extract) struct SkillsTable {
    gems: Vec<Map<String, Value>>,
    skills: Vec<Map<String, Value>>,
    skill_icons: BTreeMap<String, String>,
}

/// Reads the output of `export_upstream_skills.lua`.
pub(in crate::extract) fn read_skills_table(path: &str) -> Result<SkillsTable, String> {
    let bytes = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    serde_json::from_slice(&bytes).map_err(|err| format!("invalid skills table in {path}: {err}"))
}

impl SkillsTable {
    fn rows(mut self, game: Game) -> Result<Rows, String> {
        let mut rows = Rows::new();
        for gem in self.gems {
            let id = text_field(&gem, "id")?;
            rows.insert(format!("{game}/skills/gem/{id}"), Value::Object(gem));
        }
        for mut skill in self.skills {
            let raw_id = text_field(&skill, "id")?;
            let id = format!("{game}/skills/skill/{raw_id}");
            if let Some(icon) = self.skill_icons.remove(&raw_id) {
                skill.insert("icon".to_owned(), Value::String(icon));
            }
            add_levels(&mut rows, &id, skill.remove("levels"))?;
            let sets = skill.remove("stat_sets").unwrap_or(Value::Null);
            for (index, set) in sets.as_array().into_iter().flatten().enumerate() {
                let mut set = set
                    .as_object()
                    .cloned()
                    .ok_or_else(|| format!("{id} has a stat set that is not an object"))?;
                let set_id = format!("{id}/set/{}", index + 1);
                add_levels(&mut rows, &set_id, set.remove("levels"))?;
                rows.insert(set_id, Value::Object(set));
            }
            rows.insert(id, Value::Object(skill));
        }
        if let Some(id) = self.skill_icons.keys().next() {
            return Err(format!("skill icon for unknown skill {id}"));
        }
        Ok(rows)
    }
}

/// Adds a row for each level of `levels`, by its level number.
fn add_levels(rows: &mut Rows, owner: &str, levels: Option<Value>) -> Result<(), String> {
    let Some(Value::Array(levels)) = levels else {
        return Ok(());
    };
    for level in levels {
        let number = level
            .get("level")
            .ok_or_else(|| format!("{owner} has a level without a number"))?;
        let id = format!("{owner}/level/{number}");
        rows.insert(id, level);
    }
    Ok(())
}

fn text_field(row: &Map<String, Value>, key: &str) -> Result<String, String> {
    row.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("a row has no text {key}"))
}

/// Compares the extracted gems and skills with upstream's, against the ledger.
pub(in crate::extract) fn check_skills_parity(
    game: Game,
    extracted: SkillsTable,
    upstream: SkillsTable,
    ledger_root: &Path,
    repository: &Path,
) -> Result<DataParityReport, String> {
    let extracted = extracted.rows(game)?;
    let upstream = upstream.rows(game)?;
    check_table_parity(
        game,
        ExtractedTable::Skills,
        [extracted.len(), upstream.len()],
        compare_json_rows(&extracted, &upstream),
        ledger_root,
        Some(repository),
    )
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use serde_json::json;

    use super::SkillsTable;
    use crate::extract::data_parity::compare::compare_json_rows;

    fn table(value: &serde_json::Value) -> Result<SkillsTable, String> {
        serde_json::from_value(value.clone()).map_err(|err| err.to_string())
    }

    #[test]
    fn a_changed_level_of_a_stat_set_is_one_row() -> Result<(), String> {
        let skill = |damage: i32| {
            json!({
                "gems": [{ "id": "Metadata/Items/Gems/SkillGemFireball", "name": "Fireball" }],
                "skills": [{
                    "id": "FireballPlayer",
                    "name": "Fireball",
                    "levels": [{ "level": 1, "cost": {} }, { "level": 2, "cost": {} }],
                    "stat_sets": [{
                        "label": "Fireball",
                        "levels": [{ "level": 1, "values": [1] }, { "level": 2, "values": [damage] }],
                    }],
                }],
                "skill_icons": { "FireballPlayer": "Art/Fireball.dds" },
            })
        };
        let extracted = table(&skill(3))?.rows(Game::Poe2)?;
        let upstream = table(&skill(2))?.rows(Game::Poe2)?;
        assert_eq!(
            extracted.keys().collect::<Vec<_>>(),
            [
                "poe2/skills/gem/Metadata/Items/Gems/SkillGemFireball",
                "poe2/skills/skill/FireballPlayer",
                "poe2/skills/skill/FireballPlayer/level/1",
                "poe2/skills/skill/FireballPlayer/level/2",
                "poe2/skills/skill/FireballPlayer/set/1",
                "poe2/skills/skill/FireballPlayer/set/1/level/1",
                "poe2/skills/skill/FireballPlayer/set/1/level/2",
            ]
        );
        let diffs = compare_json_rows(&extracted, &upstream);
        assert_eq!(
            diffs.keys().collect::<Vec<_>>(),
            ["poe2/skills/skill/FireballPlayer/set/1/level/2"]
        );
        Ok(())
    }

    #[test]
    fn a_changed_or_missing_skill_icon_is_reported() -> Result<(), String> {
        let skill = |icon: Option<&str>| {
            let icons = icon.map_or_else(|| json!({}), |path| json!({ "FireballPlayer": path }));
            json!({
                "gems": [],
                "skills": [{ "id": "FireballPlayer", "name": "Fireball" }],
                "skill_icons": icons,
            })
        };
        let changed = compare_json_rows(
            &table(&skill(Some("Art/FireballNew.dds")))?.rows(Game::Poe2)?,
            &table(&skill(Some("Art/Fireball.dds")))?.rows(Game::Poe2)?,
        );
        assert_eq!(
            changed.keys().collect::<Vec<_>>(),
            ["poe2/skills/skill/FireballPlayer"]
        );
        assert_eq!(
            changed
                .get("poe2/skills/skill/FireballPlayer")
                .and_then(|diff| diff.fields.get("icon")),
            Some(&[json!("Art/FireballNew.dds"), json!("Art/Fireball.dds")])
        );

        let missing = compare_json_rows(
            &table(&skill(None))?.rows(Game::Poe2)?,
            &table(&skill(Some("Art/Fireball.dds")))?.rows(Game::Poe2)?,
        );
        assert_eq!(
            missing.keys().collect::<Vec<_>>(),
            ["poe2/skills/skill/FireballPlayer"]
        );
        assert_eq!(
            missing
                .get("poe2/skills/skill/FireballPlayer")
                .and_then(|diff| diff.fields.get("icon")),
            Some(&[json!(null), json!("Art/Fireball.dds")])
        );
        Ok(())
    }
}
