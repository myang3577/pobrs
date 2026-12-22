use std::error::Error;

use serde_json::json;

use super::{KeywordGlossary, KeywordGlossaryError, KeywordSpan, Segment};
use crate::Game;

type TestResult = Result<(), Box<dyn Error>>;

/// A glossary in the format of `keywords-<game>.json`.
fn glossary_json() -> serde_json::Value {
    json!({
        "game": "poe2",
        "client_build": 1,
        "keywords": {
            "Ailments": { "name": "Ailment", "description": "A harmful effect." },
            "Fire": { "name": "Fire", "description": "An element." },
            "Ignite": {
                "name": "Ignite",
                "description": "Ignite is an [Ailments|Ailment] that deals [Fire] damage."
            }
        },
        "aliases": { "ailment": "Ailments", "fire": "Fire", "ignite": "Ignite", "ignited": "Ignite" }
    })
}

#[test]
fn loads_keywords_with_their_description_segments() -> TestResult {
    let glossary = KeywordGlossary::from_json(&glossary_json().to_string())?;
    assert_eq!(glossary.game(), Game::Poe2);
    let ignite = glossary.get("Ignite").ok_or("no Ignite")?;
    assert_eq!(ignite.id, "Ignite");
    assert_eq!(ignite.name, "Ignite");
    assert_eq!(
        ignite.segments,
        [
            Segment::Text("Ignite is an ".to_owned()),
            Segment::Link {
                id: "Ailments".to_owned(),
                label: "Ailment".to_owned()
            },
            Segment::Text(" that deals ".to_owned()),
            Segment::Link {
                id: "Fire".to_owned(),
                label: "Fire".to_owned()
            },
            Segment::Text(" damage.".to_owned()),
        ]
    );
    assert!(glossary.get("ignite").is_none());
    Ok(())
}

#[test]
fn spans_lead_to_the_keyword_ids_of_the_aliases() -> TestResult {
    let glossary = KeywordGlossary::from_json(&glossary_json().to_string())?;
    let text = "Ignited enemies take Fire damage";
    assert_eq!(
        glossary.spans(text),
        [
            KeywordSpan {
                range: 0..7,
                id: "Ignite".to_owned()
            },
            KeywordSpan {
                range: 21..25,
                id: "Fire".to_owned()
            },
        ]
    );
    Ok(())
}

#[test]
fn a_link_to_an_unknown_keyword_is_an_error() {
    let mut json = glossary_json();
    json["keywords"]["Fire"]["description"] = json!("See [Lightning].");
    let error = KeywordGlossary::from_json(&json.to_string()).err();
    assert!(
        matches!(&error, Some(KeywordGlossaryError::UnknownLink { keyword, link })
            if keyword == "Fire" && link == "Lightning"),
        "{error:?}"
    );
}

#[test]
fn an_alias_of_an_unknown_keyword_is_an_error() {
    let mut json = glossary_json();
    json["aliases"]["shock"] = json!("Shock");
    let error = KeywordGlossary::from_json(&json.to_string()).err();
    assert!(
        matches!(&error, Some(KeywordGlossaryError::UnknownAlias { alias, id })
            if alias == "shock" && id == "Shock"),
        "{error:?}"
    );
}

#[test]
fn a_file_without_aliases_is_an_error() {
    let mut json = glossary_json();
    json.as_object_mut().map(|file| file.remove("aliases"));
    let error = KeywordGlossary::from_json(&json.to_string()).err();
    assert!(
        matches!(error, Some(KeywordGlossaryError::Json(_))),
        "{error:?}"
    );
}
