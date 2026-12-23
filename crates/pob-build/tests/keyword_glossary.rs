//! The keyword glossaries of the committed game data, loaded with the rest of the game data, and
//! the client links they mark in real lines.

use std::error::Error;
use std::path::Path;

use pob_build::GameData;
use pob_core::Game;
use pob_core::keywords::{KeywordGlossary, Segment};

type TestResult = Result<(), Box<dyn Error>>;

fn game_data(game: Game) -> Result<GameData, Box<dyn Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    Ok(GameData::load_from_dir(game, &dir)?)
}

/// The marked text and keyword id of each span in `text`.
fn marked<'a>(glossary: &KeywordGlossary, text: &'a str) -> Vec<(&'a str, String)> {
    glossary
        .spans(text)
        .into_iter()
        .map(|span| (&text[span.range], span.id))
        .collect()
}

fn pairs<'a>(expected: &[(&'a str, &str)]) -> Vec<(&'a str, String)> {
    expected
        .iter()
        .map(|&(text, id)| (text, id.to_owned()))
        .collect()
}

#[test]
fn poe2_client_lines_have_their_links() -> TestResult {
    let data = game_data(Game::Poe2)?;
    let glossary = &data.keywords;
    assert_eq!(glossary.game(), Game::Poe2);
    let ignite = glossary.get("Ignite").ok_or("no Ignite keyword")?;
    assert_eq!(ignite.name, "Ignite");
    assert_eq!(
        ignite.segments.get(..2),
        Some(
            &[
                Segment::Text("Ignite is an ".to_owned()),
                Segment::Link {
                    id: "Ailments".to_owned(),
                    label: "Ailment".to_owned(),
                },
            ][..]
        ),
    );

    assert_eq!(
        marked(glossary, "Leech from Critical Hits is instant"),
        pairs(&[("Leech", "Leech"), ("Critical Hits", "Critical")]),
    );
    assert_eq!(
        marked(glossary, "Breaches open and close (10-15)% faster"),
        pairs(&[("Breaches", "ContainsBreach")]),
    );
    // The rune text has a prefix, and the client line of the passive starts with a bullet.
    assert_eq!(
        marked(glossary, "Bonded: +12% to Cold Resistance"),
        pairs(&[("Cold", "Cold"), ("Resistance", "Resistances")]),
    );
    assert_eq!(
        marked(glossary, "Red: Ignite"),
        pairs(&[("Ignite", "Ignite")]),
    );
    Ok(())
}

#[test]
fn a_keyword_name_without_a_client_link_is_not_marked() -> TestResult {
    let data = game_data(Game::Poe2)?;
    let glossary = &data.keywords;
    assert_eq!(
        glossary.get("ContainsBreach").map(|k| k.name.as_str()),
        Some("Breach")
    );
    assert_eq!(marked(glossary, "Grants Skill: Into the Breach"), []);
    Ok(())
}

#[test]
fn poe1_client_lines_have_their_links() -> TestResult {
    let data = game_data(Game::Poe1)?;
    let glossary = &data.keywords;
    assert_eq!(glossary.game(), Game::Poe1);
    assert_eq!(
        glossary.get("Onslaught").map(|k| k.name.as_str()),
        Some("Onslaught")
    );

    assert_eq!(
        marked(
            glossary,
            "10% chance to gain Onslaught for 4 seconds on Kill"
        ),
        pairs(&[("Onslaught", "Onslaught")]),
    );
    Ok(())
}
