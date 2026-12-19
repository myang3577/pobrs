//! The error text of a gem that the game data cannot use (`SkillsTab.lua` `errMsg`).

use pob_core::Game;
use pob_core::build_xml::GemSpec;
use pob_data_gen::game_data::{GameDataBundle, SideBar};

use super::super::{GemPick, gem_skill, picked_gem};

/// Why the game data cannot use `gem`, as upstream writes it. `None` for a gem without an error
/// and for a blank gem.
#[must_use]
pub fn gem_error(data: &GameDataBundle, gem: &GemSpec) -> Option<String> {
    let name = gem.name_spec.trim();
    if name.is_empty() {
        return None;
    }
    if gem_skill(data, gem).is_none() {
        return Some(format!("Unrecognized gem name '{name}'"));
    }
    let pick = GemPick {
        name,
        gem_id: gem.gem_id.as_deref(),
        skill_id: gem.skill_id.as_deref(),
    };
    let hidden = picked_gem(data, &pick)
        .and_then(|def| data.skill_by_id(&def.granted_effect_id))
        .is_some_and(|skill| skill.side_bar == SideBar::Hide);
    (data.game == Game::Poe2 && hidden).then(|| format!("{name} cannot be used as an active skill"))
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_core::build_xml::GemSpec;
    use pob_data_gen::game_data::GameDataBundle;
    use serde_json::json;

    use super::gem_error;
    use crate::build_state::gems::edits_tests::{active_gem, spell_skill};

    type Failure = Box<dyn std::error::Error>;

    fn data(game: Game) -> Result<GameDataBundle, Failure> {
        let mut hidden = spell_skill("Hidden", 1.0, &[], &json!([]));
        hidden["side_bar"] = json!("hide");
        Ok(serde_json::from_value(pob_fixtures::complete_game_data(
            json!({
                "game": game, "upstream_commit": "test", "bases": [],
                "gems": [active_gem("Spark", "Spark"), active_gem("Hidden", "Hidden")],
                "skills": [spell_skill("Spark", 1.0, &[], &json!([])), hidden],
            }),
        ))?)
    }

    fn gem(name: &str) -> GemSpec {
        GemSpec {
            name_spec: name.to_owned(),
            ..GemSpec::default()
        }
    }

    #[test]
    fn names_an_unknown_gem_and_a_poe2_gem_that_is_no_active_skill() -> Result<(), Failure> {
        let poe1 = data(Game::Poe1)?;
        assert_eq!(gem_error(&poe1, &gem("Spark")), None);
        assert_eq!(gem_error(&poe1, &gem(" ")), None);
        assert_eq!(
            gem_error(&poe1, &gem("Sprak")).as_deref(),
            Some("Unrecognized gem name 'Sprak'")
        );
        assert_eq!(gem_error(&poe1, &gem("Hidden")), None);
        let poe2 = data(Game::Poe2)?;
        assert_eq!(
            gem_error(&poe2, &gem("Hidden")).as_deref(),
            Some("Hidden cannot be used as an active skill")
        );
        Ok(())
    }
}
