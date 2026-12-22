//! Integration tests verifying the committed `data/keywords-<game>.json` bundles.

use std::path::Path;

use pob_core::Game;
use pob_data_gen::KeywordsExport;
use pob_data_gen::extract::pins::{game_pin, parse_pins};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PINS_TOML: &str = include_str!("../../../docs/upstream-pins.toml");

#[test]
fn committed_keyword_bundles_match_pins_and_invariants() -> TestResult {
    let pins = parse_pins(PINS_TOML)?;
    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");

    for game in [Game::Poe1, Game::Poe2] {
        let pin = game_pin(&pins, game)?;
        let expected_build = pin
            .client_build
            .ok_or_else(|| format!("missing client_build for {game}"))?;
        let path = data_dir.join(format!("keywords-{game}.json"));
        let exported = KeywordsExport::from_path(&path)?;

        assert_eq!(exported.game, game);
        assert_eq!(exported.client_build, expected_build);
        assert!(!exported.keywords.is_empty(), "{game} has no keywords");
        assert!(!exported.aliases.is_empty(), "{game} has no aliases");

        for (label, target) in &exported.aliases {
            assert_eq!(
                label,
                &label.trim().to_ascii_lowercase(),
                "{game} alias not normalized: {label:?}"
            );
            assert!(
                exported.keywords.contains_key(target),
                "{game} alias {label:?} targets missing keyword {target:?}"
            );
        }

        for (id, entry) in &exported.keywords {
            assert!(!entry.name.trim().is_empty(), "{game} {id} has empty name");
            assert!(
                !entry.description.trim().is_empty(),
                "{game} {id} has empty description"
            );
            for forbidden in ['\r', '<', '>', '{', '}'] {
                assert!(
                    !entry.description.contains(forbidden),
                    "{game} {id} description contains stray {forbidden:?}"
                );
            }
            assert_bracket_links_resolve(game, id, &entry.description, &exported)?;
        }
    }
    Ok(())
}

fn assert_bracket_links_resolve(
    game: Game,
    id: &str,
    description: &str,
    exported: &KeywordsExport,
) -> Result<(), String> {
    let mut rest = description;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            break;
        };
        let inner = &after[..close];
        if !inner.is_empty() && !inner.contains('[') {
            let target = inner.split_once('|').map_or(inner, |(lhs, _)| lhs);
            if !exported.keywords.contains_key(target) {
                return Err(format!("{game} {id} has unresolved bracket link [{inner}]"));
            }
        }
        rest = &after[close + 1..];
    }
    Ok(())
}
