//! The keyword glossaries of the committed game data, loaded with the rest of the game data, and
//! the keywords they mark in real mod lines.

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
fn poe2_mod_lines_mark_ignite_and_leech() -> TestResult {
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
        marked(glossary, "Ignites as though dealing 10 to 20 Fire damage"),
        pairs(&[("Ignites", "Ignite"), ("Fire damage", "Fire")]),
    );
    // The multi-word aliases win over the single words they contain.
    assert_eq!(
        marked(glossary, "Your Aggravated Ignite deals more damage"),
        pairs(&[("Aggravated Ignite", "AggravateIgnite")]),
    );
    assert_eq!(
        marked(glossary, "6% of Physical Damage Leeched as Life"),
        pairs(&[
            ("Physical Damage", "Physical"),
            ("Leeched as Life", "LifeLeech")
        ]),
    );
    assert_eq!(
        marked(glossary, "Leech from Critical Hits is instant"),
        pairs(&[("Leech", "Leech"), ("Critical Hits", "Critical")]),
    );
    Ok(())
}

#[test]
fn poe1_mod_lines_mark_keywords() -> TestResult {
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
            "Enemies Blinded by you cannot inflict Elemental Ailments"
        ),
        pairs(&[
            ("Blinded", "Blind"),
            ("Elemental Ailments", "ElementalAilments"),
        ]),
    );
    assert_eq!(
        marked(glossary, "You gain Onslaught for 4 seconds on Kill"),
        pairs(&[("Onslaught", "Onslaught")]),
    );
    Ok(())
}
