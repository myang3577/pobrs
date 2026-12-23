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
        "lines": ["[Ignite|Ignited] enemies take #% increased [Fire] damage"]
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
fn spans_are_the_links_of_the_client_line() -> TestResult {
    let glossary = KeywordGlossary::from_json(&glossary_json().to_string())?;
    let text = "Ignited enemies take (10-20)% increased Fire damage";
    assert_eq!(
        glossary.spans(text),
        [
            KeywordSpan {
                range: 0..7,
                id: "Ignite".to_owned()
            },
            KeywordSpan {
                range: 40..44,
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
fn a_line_with_a_link_to_an_unknown_keyword_is_an_error() {
    let mut json = glossary_json();
    json["lines"] = json!(["Can [Shock]"]);
    let error = KeywordGlossary::from_json(&json.to_string()).err();
    assert!(
        matches!(&error, Some(KeywordGlossaryError::UnknownLineLink { line, link })
            if line == "Can [Shock]" && link == "Shock"),
        "{error:?}"
    );
}

#[test]
fn a_file_without_lines_is_an_error() {
    let mut json = glossary_json();
    json.as_object_mut().map(|file| file.remove("lines"));
    let error = KeywordGlossary::from_json(&json.to_string()).err();
    assert!(
        matches!(error, Some(KeywordGlossaryError::Json(_))),
        "{error:?}"
    );
}
