//! The game of the build in import text, read before the import so that the desktop can ask about
//! the unsaved changes of the open build that the import replaces.

use pob_core::Game;
use pob_core::codec::decode_share_code;

use crate::build_state::is_planner_build;

/// The game of the build in build XML or a `PoB` share code, from the name of its root element.
/// Only `PoE` 2 has build planner files. `None` when the text is not a build.
#[must_use]
pub fn build_input_game(input: &str) -> Option<Game> {
    let trimmed = input.trim();
    if trimmed.starts_with('<') {
        return root_game(trimmed);
    }
    if is_planner_build(trimmed) {
        return Some(Game::Poe2);
    }
    root_game(&decode_share_code(trimmed).ok()?)
}

/// The game of the root element of build XML. The XML declaration, comments, and the document
/// type come before the root and do not start with a letter.
fn root_game(xml: &str) -> Option<Game> {
    let (start, _) = xml.match_indices('<').find(|(start, _)| {
        xml[start + 1..]
            .chars()
            .next()
            .is_some_and(char::is_alphabetic)
    })?;
    let name = xml[start + 1..]
        .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .next()?;
    match name {
        "PathOfBuilding" => Some(Game::Poe1),
        "PathOfBuilding2" => Some(Game::Poe2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use pob_core::codec::encode_share_code;

    use super::*;

    #[test]
    fn the_root_element_of_xml_or_a_code_tells_the_game() -> Result<(), Box<dyn std::error::Error>>
    {
        let poe2_code = encode_share_code("<PathOfBuilding2><Build/></PathOfBuilding2>")?;
        let cases = [
            (
                "<PathOfBuilding><Build/></PathOfBuilding>",
                Some(Game::Poe1),
            ),
            (
                "<?xml version=\"1.0\"?>\n<!-- note --><PathOfBuilding2 x=\"1\"/>",
                Some(Game::Poe2),
            ),
            (poe2_code.as_str(), Some(Game::Poe2)),
            ("<Other><PathOfBuilding2/></Other>", None),
            (r#"{"passives": []}"#, Some(Game::Poe2)),
            ("not a build!", None),
            ("", None),
        ];
        for (text, expected) in cases {
            assert_eq!(build_input_game(text), expected, "{text}");
        }
        Ok(())
    }
}
