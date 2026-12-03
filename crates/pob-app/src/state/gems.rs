//! Gem list for the skill gem browser.

use pob_core::Game;
use pob_core::build_xml::GemSpec;
use pob_data_gen::game_data::{GameDataBundle, GemDef};
use serde::{Deserialize, Serialize};

use super::AppState;
use super::edit::{active_skill_set_ref, not_found, skill_group_mut};
use crate::AppError;

/// Highest gem level that the gem forms accept.
const MAX_FORM_LEVEL: u32 = 40;

/// A gem that a user can pick to add to a skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemOption {
    /// Display name, for example `Fireball`. It is the name that the add gem command takes.
    pub name: String,
    /// Upstream gem id. Gems can share a name, so the add gem command resolves the gem by id.
    pub gem_id: String,
    /// Id of the skill that the gem grants.
    pub skill_id: String,
    /// True for support gems.
    pub is_support: bool,
    /// Gem color from the highest attribute requirement: `str`, `dex`, `int`, or `none` when
    /// there is no highest requirement.
    pub color: String,
    /// Level that a new gem starts with: the natural maximum level, within the form limits.
    pub default_level: u32,
    /// Sorted gem tags.
    pub tags: Vec<String>,
}

/// The gem that the user picked, by name and optional ids.
#[derive(Debug, Clone, Copy)]
pub struct GemPick<'a> {
    /// Display name of the gem.
    pub name: &'a str,
    /// Upstream gem id from the gem browser.
    pub gem_id: Option<&'a str>,
    /// Id of the granted skill from the gem browser.
    pub skill_id: Option<&'a str>,
}

impl<'a> GemPick<'a> {
    /// A pick by name only.
    #[must_use]
    pub const fn named(name: &'a str) -> Self {
        Self {
            name,
            gem_id: None,
            skill_id: None,
        }
    }
}

/// Returns the gem color of the attribute requirement weights.
fn gem_color(def: &GemDef) -> &'static str {
    let (str, dex, int) = (def.req_str, def.req_dex, def.req_int);
    if str > dex && str > int {
        "str"
    } else if dex > str && dex > int {
        "dex"
    } else if int > str && int > dex {
        "int"
    } else {
        "none"
    }
}

impl GemOption {
    fn from_def(def: &GemDef) -> Self {
        Self {
            name: def.name.clone(),
            gem_id: def.id.clone(),
            skill_id: def.granted_effect_id.clone(),
            is_support: def.is_support,
            color: gem_color(def).to_owned(),
            default_level: def.natural_max_level.clamp(1, MAX_FORM_LEVEL),
            tags: def.tags.clone(),
        }
    }
}

/// The number of parts of the skill that a gem grants. Zero when the skill has no parts or the
/// skill is not in the game data.
#[must_use]
pub fn gem_part_count(data: &GameDataBundle, gem: &GemSpec) -> u32 {
    gem.skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| {
            let gem_def = gem
                .gem_id
                .as_deref()
                .and_then(|id| data.gem_by_id(id))
                .or_else(|| data.gem_by_name(&gem.name_spec))?;
            data.skill_for_gem(gem_def)
        })
        .map_or(0, |skill| skill.part_count)
}

impl AppState {
    /// Lists the gems of a game, sorted by name, then active before support, then skill id.
    /// Gems with the same name and kind appear once. The list is empty when no data of the game
    /// is loaded.
    #[must_use]
    pub fn list_gems(&self, game: Game) -> Vec<GemOption> {
        let Some(bundle) = self.bundle(game) else {
            return Vec::new();
        };
        let mut options: Vec<GemOption> =
            bundle.data.gems.iter().map(GemOption::from_def).collect();
        options.sort_by(|a, b| {
            (&a.name, a.is_support, &a.skill_id).cmp(&(&b.name, b.is_support, &b.skill_id))
        });
        options.dedup_by(|b, a| a.name == b.name && a.is_support == b.is_support);
        options
    }

    /// Sets the skill part of a gem of a skill group of the active skill set. Parts are 1-based.
    /// The part is limited to `1..=max(part count, 1)` of the skill when the game data is loaded.
    /// A skill without parts accepts part 1 only.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the part is zero or more than the part count of
    /// the skill, or the group or gem does not exist.
    pub fn set_gem_skill_part(
        &mut self,
        group_index: usize,
        gem_index: usize,
        skill_part: u32,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let gem = active_skill_set_ref(doc)
                .and_then(|set| set.groups.get(group_index))
                .and_then(|group| group.gems.get(gem_index))
                .ok_or_else(|| {
                    not_found(format_args!("gem {gem_index} of skill group {group_index}"))
                })?;
            let max_part = state
                .bundle(doc.game)
                .map(|bundle| gem_part_count(&bundle.data, gem).max(1));
            if skill_part == 0 || max_part.is_some_and(|max| skill_part > max) {
                return Err(AppError::InvalidInput(format!(
                    "skill part {skill_part} is not in 1..={}",
                    max_part.unwrap_or(skill_part)
                )));
            }
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.gems[gem_index].skill_part = Some(skill_part);
            Ok(())
        })
    }

    /// The `(gem id, skill id)` of a gem. The gem id wins, then the skill id, then the name,
    /// because two gems can share one name, such as an active and a support gem.
    pub(super) fn resolve_gem(&self, game: Game, pick: &GemPick<'_>) -> Option<(String, String)> {
        let data = &self.bundle(game)?.data;
        let def = pick
            .gem_id
            .and_then(|id| data.gem_by_id(id))
            .or_else(|| {
                let id = pick.skill_id?;
                data.gems.iter().find(|gem| gem.granted_effect_id == id)
            })
            .or_else(|| data.gem_by_name(pick.name))?;
        Some((def.id.clone(), def.granted_effect_id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::edit_tests::{doc, state_with};
    use crate::tests::bundle;

    type Failure = Box<dyn std::error::Error>;

    fn gem(name: &str, support: bool, req: [u32; 3], max_level: u32) -> serde_json::Value {
        json!({
            "id": format!("Gems/{name}{support}"), "name": name,
            "granted_effect_id": format!("{name}Id"), "tags": ["fire", "spell"],
            "req_str": req[0], "req_dex": req[1], "req_int": req[2],
            "natural_max_level": max_level, "is_support": support,
        })
    }

    fn loaded_state() -> Result<AppState, Failure> {
        let mut game_bundle = bundle(Game::Poe1)?;
        game_bundle.data.gems = serde_json::from_value(json!([
            gem("Fireball", false, [0, 0, 100], 20),
            gem("Added Fire Damage", true, [0, 0, 100], 5),
            gem("Cleave", false, [60, 40, 0], 0),
            gem("Spectral Throw", false, [0, 100, 0], 99),
            gem("Hybrid", false, [50, 50, 0], 20),
            gem("Detonate Dead", false, [0, 0, 0], 20),
            gem("Fireball", false, [0, 0, 100], 20),
            gem("Fireball", true, [0, 0, 100], 1)
        ]))?;
        let mut state = AppState::default();
        state.load_bundle(game_bundle);
        Ok(state)
    }

    #[test]
    fn lists_sorted_and_deduplicated_gems() -> Result<(), Failure> {
        let state = loaded_state()?;
        let summary: Vec<_> = state
            .list_gems(Game::Poe1)
            .iter()
            .map(|g| (g.name.clone(), g.is_support))
            .collect();
        let expected = [
            ("Added Fire Damage", true),
            ("Cleave", false),
            ("Detonate Dead", false),
            ("Fireball", false),
            ("Fireball", true),
            ("Hybrid", false),
            ("Spectral Throw", false),
        ];
        assert_eq!(
            summary,
            expected.map(|(name, support)| (name.to_owned(), support))
        );
        Ok(())
    }

    #[test]
    fn classifies_color_default_level_and_tags() -> Result<(), Failure> {
        let state = loaded_state()?;
        let options = state.list_gems(Game::Poe1);
        let find = |name: &str| options.iter().find(|g| g.name == name);
        let color = |name: &str| find(name).map(|g| g.color.as_str());
        assert_eq!(color("Fireball"), Some("int"));
        assert_eq!(color("Cleave"), Some("str"));
        assert_eq!(color("Spectral Throw"), Some("dex"));
        assert_eq!(color("Hybrid"), Some("none"));
        assert_eq!(color("Detonate Dead"), Some("none"));
        assert_eq!(find("Cleave").map(|g| g.default_level), Some(1));
        assert_eq!(find("Spectral Throw").map(|g| g.default_level), Some(40));
        assert_eq!(find("Added Fire Damage").map(|g| g.default_level), Some(5));
        assert_eq!(
            find("Fireball").map(|g| g.tags.clone()),
            Some(vec!["fire".to_owned(), "spell".to_owned()])
        );
        Ok(())
    }

    #[test]
    fn is_empty_when_the_game_is_not_loaded() -> Result<(), Failure> {
        let state = loaded_state()?;
        assert_eq!(state.list_gems(Game::Poe2), []);
        assert_eq!(AppState::default().list_gems(Game::Poe1), []);
        Ok(())
    }

    const TORNADO_BUILD: &str = r#"<PathOfBuilding><Build level="30" className="Marauder"/>
    <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
    <Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
    <Gem nameSpec="Tornado Shot" skillId="TornadoShot" level="20"/>
    <Gem nameSpec="Spark" level="20"/>
    </Skill></SkillSet></Skills></PathOfBuilding>"#;

    fn skill(id: &str, part_count: u32) -> serde_json::Value {
        json!({
            "id": id, "name": id, "is_support": false, "cast_time": 1.0,
            "skill_types": [], "require_skill_types": [], "add_skill_types": [],
            "exclude_skill_types": [], "levels": [],
            "stat_sets": [{
                "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                "stat_keys": [], "constant_stats": [], "levels": [],
            }],
            "part_count": part_count,
        })
    }

    fn part_gem(name: &str, skill_id: &str) -> serde_json::Value {
        json!({
            "id": format!("Gems/{name}"), "name": name, "granted_effect_id": skill_id,
            "tags": [], "req_str": 0, "req_dex": 0, "req_int": 0,
            "natural_max_level": 20, "is_support": false,
        })
    }

    fn state_with_parts() -> Result<AppState, Failure> {
        let mut game_bundle = bundle(Game::Poe1)?;
        game_bundle.data = serde_json::from_value(json!({
            "game": "poe1", "upstream_commit": "test", "bases": [],
            "gems": [part_gem("Tornado Shot", "TornadoShot"), part_gem("Spark", "Spark")],
            "skills": [skill("TornadoShot", 3), skill("Spark", 0)],
        }))?;
        let mut state = state_with(TORNADO_BUILD)?;
        state.load_bundle(game_bundle);
        Ok(state)
    }

    fn skill_parts(state: &AppState) -> Result<Vec<Option<u32>>, AppError> {
        Ok(doc(state)?.skill_sets[0].groups[0]
            .gems
            .iter()
            .map(|gem| gem.skill_part)
            .collect())
    }

    #[test]
    fn part_count_comes_from_the_skill_of_the_gem() -> Result<(), Failure> {
        let state = state_with_parts()?;
        let data = &state.bundle(Game::Poe1).ok_or("no bundle")?.data;
        let counts: Vec<u32> = doc(&state)?.skill_sets[0].groups[0]
            .gems
            .iter()
            .map(|gem| gem_part_count(data, gem))
            .collect();
        // Tornado Shot resolves by skill id, Spark by gem name.
        assert_eq!(counts, [3, 0]);
        Ok(())
    }

    #[test]
    fn set_gem_skill_part_validates_and_undoes() -> Result<(), Failure> {
        let mut state = state_with_parts()?;
        state.set_gem_skill_part(0, 0, 2)?;
        assert_eq!(skill_parts(&state)?, [Some(2), None]);

        for part in [0, 4] {
            assert!(matches!(
                state.set_gem_skill_part(0, 0, part),
                Err(AppError::InvalidInput(_))
            ));
        }
        assert!(matches!(
            state.set_gem_skill_part(0, 5, 1),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            state.set_gem_skill_part(9, 0, 1),
            Err(AppError::NotFound(_))
        ));
        assert_eq!(skill_parts(&state)?, [Some(2), None]);

        state.set_gem_skill_part(0, 0, 3)?;
        state.undo()?;
        assert_eq!(skill_parts(&state)?, [Some(2), None]);
        state.undo()?;
        assert_eq!(skill_parts(&state)?, [None, None]);
        state.redo()?;
        assert_eq!(skill_parts(&state)?, [Some(2), None]);
        Ok(())
    }

    #[test]
    fn set_gem_skill_part_rejects_parts_of_a_skill_with_at_most_one_part() -> Result<(), Failure> {
        // Spark has part count 0. A single-part skill behaves the same way.
        let mut state = state_with_parts()?;
        assert!(matches!(
            state.set_gem_skill_part(0, 1, 7),
            Err(AppError::InvalidInput(_))
        ));
        state.set_gem_skill_part(0, 1, 1)?;
        assert_eq!(skill_parts(&state)?, [None, Some(1)]);

        let mut game_bundle = bundle(Game::Poe1)?;
        game_bundle.data = serde_json::from_value(json!({
            "game": "poe1", "upstream_commit": "test", "bases": [],
            "gems": [part_gem("Tornado Shot", "TornadoShot"), part_gem("Spark", "Spark")],
            "skills": [skill("TornadoShot", 1), skill("Spark", 1)],
        }))?;
        state.load_bundle(game_bundle);
        assert!(matches!(
            state.set_gem_skill_part(0, 0, 2),
            Err(AppError::InvalidInput(_))
        ));
        state.set_gem_skill_part(0, 0, 1)?;
        assert_eq!(skill_parts(&state)?, [Some(1), Some(1)]);
        Ok(())
    }

    #[test]
    fn set_gem_skill_part_without_game_data_accepts_any_positive_part() -> Result<(), Failure> {
        let mut state = state_with(TORNADO_BUILD)?;
        state.set_gem_skill_part(0, 0, 7)?;
        assert_eq!(skill_parts(&state)?, [Some(7), None]);
        assert!(matches!(
            state.set_gem_skill_part(0, 0, 0),
            Err(AppError::InvalidInput(_))
        ));
        Ok(())
    }

    #[test]
    fn exported_xml_keeps_the_edited_skill_part() -> Result<(), Failure> {
        let mut state = state_with_parts()?;
        state.set_gem_skill_part(0, 0, 2)?;
        let exported = state.export_build_xml()?;
        assert!(exported.contains("skillPart=\"2\""), "{exported}");
        Ok(())
    }
}
