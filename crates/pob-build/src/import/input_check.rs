//! The check of the import boxes of upstream `ImportTab.lua` and `PartyTab.lua`, which tells the
//! user while they type if the text is a build link, a build code, or neither.

use pob_core::Game;
use pob_core::codec::decode_share_code;

use super::build_link::find_build_link;
use crate::build_state::is_planner_build;

/// What the text of an import box is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildInputKind {
    /// A link to a build on a build site: upstream "URL is valid (site)".
    Link {
        /// Name of the build site.
        site: &'static str,
        /// The link of the build page, which a save writes as `importLink`.
        link: String,
    },
    /// A share code that decodes: upstream "Code is valid".
    Code,
    /// Build XML, which `pobrs` also imports. As for a code, the import reads the build.
    Xml,
    /// A build planner file of `PoE` 2, or the planner files of one build.
    Planner,
    /// Upstream "Invalid input".
    Invalid,
}

/// Tells what the text of an import box is, without the network. Like upstream, a code is valid
/// when it decodes; the import reads the build in it. `active_game` selects the site list for a
/// link that both lists have.
#[must_use]
pub fn check_build_input(text: &str, active_game: Game) -> BuildInputKind {
    match find_build_link(text, active_game) {
        Ok(Some(found)) => {
            return BuildInputKind::Link {
                site: found.site,
                link: found.link,
            };
        }
        Ok(None) => {}
        Err(_) => return BuildInputKind::Invalid,
    }
    let trimmed = text.trim();
    if trimmed.starts_with('<') {
        BuildInputKind::Xml
    } else if is_planner_build(trimmed) {
        BuildInputKind::Planner
    } else if !trimmed.is_empty() && decode_share_code(trimmed).is_ok() {
        BuildInputKind::Code
    } else {
        BuildInputKind::Invalid
    }
}

#[cfg(test)]
mod tests {
    use pob_core::codec::encode_share_code;

    use super::*;

    #[test]
    fn the_check_tells_links_codes_and_xml_from_invalid_text()
    -> Result<(), Box<dyn std::error::Error>> {
        let code = encode_share_code("<PathOfBuilding/>")?;
        let cases = [
            (
                " https://pobb.in/abc ",
                BuildInputKind::Link {
                    site: "pobb.in",
                    link: "https://pobb.in/abc".to_owned(),
                },
            ),
            (code.as_str(), BuildInputKind::Code),
            ("<PathOfBuilding/>", BuildInputKind::Xml),
            (r#"{"passives": []}"#, BuildInputKind::Planner),
            (r#"[{"skills": []}]"#, BuildInputKind::Planner),
            (r#"{"name": "A"}"#, BuildInputKind::Invalid),
            ("", BuildInputKind::Invalid),
            ("not a build!", BuildInputKind::Invalid),
            ("https://example.com/abc", BuildInputKind::Invalid),
        ];
        for (text, expected) in cases {
            assert_eq!(check_build_input(text, Game::Poe1), expected, "{text}");
        }
        Ok(())
    }
}
