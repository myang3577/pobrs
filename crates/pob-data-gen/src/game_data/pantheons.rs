//! `PoE` 1 pantheon gods from the client `PantheonPanelLayout` table (upstream
//! `Data/Pantheons.lua`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::GameDataBundle;

/// A pantheon god and the souls that upgrade it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PantheonDef {
    /// `PantheonPanelLayout.Id`, which builds save as `pantheonMajorGod` or `pantheonMinorGod`,
    /// such as `TheBrineKing`.
    pub id: String,
    /// Whether the god is a major god.
    pub major: bool,
    /// The souls in client order. The first is the soul of the god itself.
    pub souls: Vec<PantheonSoulDef>,
}

/// One soul of a pantheon god.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PantheonSoulDef {
    /// Name, such as `Soul of the Brine King` or `Merveil, the Returned`.
    pub name: String,
    /// Modifier lines, one for each stat of the soul.
    pub lines: Vec<String>,
}

impl PantheonDef {
    /// The name of the soul of the god itself, which names the god in the app and is the source of
    /// its modifiers.
    #[must_use]
    pub fn name(&self) -> &str {
        self.souls.first().map_or(&self.id, |soul| &soul.name)
    }
}

impl GameDataBundle {
    /// Returns the pantheon god with the given id, such as `TheBrineKing`.
    #[must_use]
    pub fn pantheon(&self, id: &str) -> Option<&PantheonDef> {
        self.pantheons.iter().find(|god| god.id == id)
    }
}

/// Checks that each god has a unique id and at least one soul.
pub(super) fn check_pantheons(pantheons: &[PantheonDef]) -> Result<(), String> {
    let mut ids = HashSet::new();
    for god in pantheons {
        if !ids.insert(god.id.as_str()) {
            return Err(format!("duplicate pantheon god {}", god.id));
        }
        if god.souls.is_empty() {
            return Err(format!("pantheon god {} has no soul", god.id));
        }
    }
    Ok(())
}
