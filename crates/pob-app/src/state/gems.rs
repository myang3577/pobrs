//! Gem list for the skill gem browser.

use pob_data_gen::game_data::GemDef;
use serde::{Deserialize, Serialize};

use super::AppState;
use pob_core::Game;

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
}
