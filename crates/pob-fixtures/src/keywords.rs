//! A small keyword glossary in the format of `keywords-<game>.json`.

use pob_core::Game;
use pob_core::keywords::{KeywordGlossary, KeywordGlossaryError};
use serde_json::{Value, json};

/// The JSON of a glossary of `game` with a few keywords that link to each other.
pub(crate) fn keywords_json(game: Game) -> Result<Value, serde_json::Error> {
    let mut keywords: Value = serde_json::from_str(include_str!("keywords.json"))?;
    keywords["game"] = json!(game);
    Ok(keywords)
}

/// Returns a glossary of `game` with a few keywords that link to each other: `Ailments`, `Fire`,
/// `Hit`, and `Ignite`.
///
/// # Errors
///
/// Returns an error when the fixture is invalid.
pub fn keywords(game: Game) -> Result<KeywordGlossary, KeywordGlossaryError> {
    let json = keywords_json(game).map_err(KeywordGlossaryError::Json)?;
    KeywordGlossary::from_json(&json.to_string())
}
