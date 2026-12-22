//! Catalysts of jewelry and `PoE` 2 jewels.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;

use super::identity::resolve_item_type;
use super::properties::same_line_field;
use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::BuildError;

/// A catalyst that the catalyst drop-down offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalystOption {
    /// Name, as the `Catalyst:` line of item text names it, for example `Flesh`.
    pub name: String,
    /// The modifiers that it scales, from its quality line, for example `Life`.
    pub modifiers: String,
}

/// The catalysts of `data` in their export order. Empty without data.
pub(super) fn catalyst_options(data: Option<&GameDataBundle>) -> Vec<CatalystOption> {
    data.map_or_default(|data| {
        data.catalysts
            .iter()
            .map(|catalyst| CatalystOption {
                name: catalyst.name.clone(),
                modifiers: catalyst.modifiers().to_owned(),
            })
            .collect()
    })
}

/// The name of the catalyst in `data` with the given name, ignoring case.
fn catalyst_name<'a>(name: &str, data: Option<&'a GameDataBundle>) -> Result<&'a str, BuildError> {
    data.and_then(|data| data.catalyst_by_name(name))
        .map(|catalyst| catalyst.name.as_str())
        .ok_or_else(|| invalid(format!("unknown catalyst '{name}'")))
}

/// Highest catalyst quality. `PoE` 2 Breach Rings go above 20.
const fn max_quality(game: Game) -> u32 {
    match game {
        Game::Poe1 => 20,
        Game::Poe2 => 50,
    }
}

/// Returns true when a `PoE` 2 item of `item_type` takes catalysts: the client gives the item
/// classes, and unique text can allow any item.
pub(super) fn takes_poe2_catalyst(
    item_type: Option<&str>,
    raw_text: &str,
    data: Option<&GameDataBundle>,
) -> bool {
    item_type.is_some_and(|kind| data.is_some_and(|data| data.takes_catalyst(kind)))
        || raw_text.lines().any(|line| {
            line.trim()
                .eq_ignore_ascii_case("catalysts can be applied to this item")
        })
}

impl CraftText {
    pub(super) fn edit_catalyst(
        &mut self,
        game: Game,
        patch: &ItemCraftPatch,
        data: Option<&GameDataBundle>,
    ) -> Result<(), BuildError> {
        if patch.catalyst.is_none() && patch.catalyst_quality.is_none() {
            return Ok(());
        }
        let catalyst = match &patch.catalyst {
            Some(catalyst) => catalyst.as_deref(),
            None => self.properties.catalyst.as_deref(),
        };
        if (catalyst.is_some() || patch.catalyst_quality.is_some())
            && !self.takes_catalyst(game, data)
        {
            return Err(invalid("this item does not take catalysts"));
        }
        let quality = patch.catalyst_quality.or(self.properties.catalyst_quality);
        let mut lines = Vec::new();
        if let Some(name) = catalyst {
            lines.push(format!("Catalyst: {}", catalyst_name(name, data)?));
            if let Some(quality) = quality {
                let max = max_quality(game);
                if quality > max {
                    return Err(invalid(format!("catalyst quality must be in 0..={max}")));
                }
                lines.push(format!("CatalystQuality: {quality}"));
            }
        } else if patch.catalyst_quality.is_some() {
            return Err(invalid("catalyst quality requires a catalyst"));
        }
        self.set_properties(
            |line| {
                same_line_field(line, "Catalyst")
                    || same_line_field(line, "CatalystQuality")
                    || line.starts_with("Quality (") && line.contains(" Modifiers):")
            },
            lines,
        );
        Ok(())
    }

    fn takes_catalyst(&self, game: Game, data: Option<&GameDataBundle>) -> bool {
        let text = self.current_text();
        let item_type =
            resolve_item_type(&self.properties.base_name, self.item_class(), &text, data);
        match game {
            Game::Poe1 => matches!(item_type.as_deref(), Some("Ring" | "Amulet" | "Belt")),
            Game::Poe2 => takes_poe2_catalyst(item_type.as_deref(), &text, data),
        }
    }
}
