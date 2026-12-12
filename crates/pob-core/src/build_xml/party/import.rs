//! Import of the buffs that another build exports (upstream `finishImport` of `PartyTab`).

use std::fmt;

use super::{PartyBox, PartySection, lua_trim};
use crate::Game;

/// Error of [`import_party_buffs`].
#[derive(Debug)]
pub enum PartyImportError {
    /// The text is not well-formed XML.
    Xml(roxmltree::Error),
    /// The root element is not the one of the game of the build.
    WrongRoot {
        /// The root element that the game needs.
        expected: &'static str,
    },
}

impl fmt::Display for PartyImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(e) => write!(f, "invalid build XML: {e}"),
            Self::WrongRoot { expected } => write!(f, "'{expected}' root element missing"),
        }
    }
}

impl std::error::Error for PartyImportError {}

/// Puts the `<ExportedBuffs>` of `xml`, a build of `game`, into the boxes of the destination of
/// `section`. Without `append`, it clears these boxes first. With `append`, the imported text
/// goes after the text of a box, but curses and links are replaced, and stay when the import has
/// none.
///
/// # Errors
///
/// Returns an error if `xml` is not well-formed or its root element is not that of `game`. The
/// section does not change then.
pub fn import_party_buffs(
    section: &mut PartySection,
    game: Game,
    xml: &str,
) -> Result<(), PartyImportError> {
    let doc = roxmltree::Document::parse(xml).map_err(PartyImportError::Xml)?;
    let expected = match game {
        Game::Poe1 => "PathOfBuilding",
        Game::Poe2 => "PathOfBuilding2",
    };
    if doc.root_element().tag_name().name() != expected {
        return Err(PartyImportError::WrongRoot { expected });
    }
    let replaced = take_replaced(section);
    section.effects_enabled = true;
    let Some(party) = doc
        .root_element()
        .children()
        .find(|node| node.has_tag_name("Party"))
    else {
        return Ok(());
    };
    for node in party.children().filter(|n| n.has_tag_name("ExportedBuffs")) {
        if let Some(b) = node.attribute("name").and_then(PartyBox::from_xml_name)
            && section.destination.includes(b)
        {
            let text = lua_trim(node.text().unwrap_or_default());
            merge(section, b, text, &replaced);
        }
    }
    Ok(())
}

/// The curses and links that an append replaces.
#[derive(Default)]
struct Replaced {
    curses: Option<String>,
    links: Option<String>,
}

/// Clears the boxes of the destination without `append`. With `append`, takes the curses and
/// links of the destination.
fn take_replaced(section: &mut PartySection) -> Replaced {
    let mut replaced = Replaced::default();
    if !section.append {
        section.clear();
        return replaced;
    }
    for (b, old) in [
        (PartyBox::Curse, &mut replaced.curses),
        (PartyBox::Link, &mut replaced.links),
    ] {
        if section.destination.includes(b) {
            *old = Some(std::mem::take(&mut section.boxes[b.index()]));
        }
    }
    replaced
}

fn merge(section: &mut PartySection, b: PartyBox, imported: &str, replaced: &Replaced) {
    let current = &section.boxes[b.index()];
    let mut text = if current.is_empty() {
        imported.to_owned()
    } else {
        format!("{current}\n{imported}")
    };
    let kept = match b {
        PartyBox::Curse if text == "--- Curse Limit ---\n1" => replaced.curses.as_ref(),
        PartyBox::Link if text.is_empty() => replaced.links.as_ref(),
        _ => None,
    };
    if let Some(kept) = kept {
        text.clone_from(kept);
    }
    section.boxes[b.index()] = text;
}
