//! The keyword glossary of a game, `keywords-<game>.json`.

use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_core::keywords::KeywordGlossary;

use crate::BuildError;

/// Loads `keywords-<game>.json` from `dir`.
pub(super) fn load_keywords(game: Game, dir: &Path) -> Result<KeywordGlossary, BuildError> {
    let path = dir.join(format!("keywords-{game}.json"));
    let json = fs::read_to_string(&path)
        .map_err(|err| BuildError::GameData(format!("failed to read {}: {err}", path.display())))?;
    KeywordGlossary::from_json(&json)
        .map_err(|err| BuildError::GameData(format!("{}: {err}", path.display())))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pob_core::Game;

    use crate::{BuildError, GameData};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn game_data_loads_the_keyword_glossary_of_its_game() -> TestResult {
        let fixture = pob_fixtures::DesktopFixture::new("game_data_keywords")?;
        let dir = fixture.write_game_data(Game::Poe2, "data")?;
        let loaded = GameData::load_from_dir(Game::Poe2, &dir)?;
        assert_eq!(loaded.keywords.game(), Game::Poe2);
        let ignite = loaded.keywords.get("Ignite").map(|k| k.name.as_str());
        assert_eq!(ignite, Some("Ignite"));
        let ids: Vec<_> = loaded
            .keywords
            .spans("Ignited by a Hit")
            .into_iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, ["Ignite", "Hit"]);
        Ok(())
    }

    #[test]
    fn a_missing_keyword_glossary_is_an_error() -> TestResult {
        let fixture = pob_fixtures::DesktopFixture::new("game_data_no_keywords")?;
        let dir = fixture.write_game_data(Game::Poe2, "data")?;
        fs::remove_file(dir.join("keywords-poe2.json"))?;
        let result = GameData::load_from_dir(Game::Poe2, &dir);
        assert!(
            matches!(&result, Err(BuildError::GameData(message)) if message.contains("keywords-poe2.json")),
            "{result:?}"
        );
        Ok(())
    }

    #[test]
    fn a_keyword_glossary_of_the_other_game_is_an_error() -> TestResult {
        let fixture = pob_fixtures::DesktopFixture::new("game_data_other_keywords")?;
        let dir = fixture.write_game_data(Game::Poe2, "data")?;
        let path = dir.join("keywords-poe2.json");
        let json = fs::read_to_string(&path)?.replace("\"poe2\"", "\"poe1\"");
        fs::write(&path, json)?;
        let result = GameData::load_from_dir(Game::Poe2, &dir);
        assert!(
            matches!(&result, Err(BuildError::GameData(message)) if message.contains("contains poe1 data")),
            "{result:?}"
        );
        Ok(())
    }
}
