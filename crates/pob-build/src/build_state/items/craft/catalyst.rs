//! Catalysts of jewelry and `PoE` 2 jewels.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::item::CATALYSTS;

use super::identity::resolve_item_type;
use super::properties::same_line_field;
use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::BuildError;

/// The catalyst of `game` with the given name, ignoring case. The `PoE` 1 catalysts come from
/// `data`.
fn catalyst_name<'a>(
    game: Game,
    name: &str,
    data: Option<&'a GameDataBundle>,
) -> Result<&'a str, BuildError> {
    match game {
        Game::Poe1 => data
            .and_then(|data| data.catalyst_by_name(name))
            .map(|catalyst| catalyst.name.as_str()),
        Game::Poe2 => CATALYSTS
            .iter()
            .map(|known| known.name)
            .find(|known| known.eq_ignore_ascii_case(name.trim())),
    }
    .ok_or_else(|| invalid(format!("unknown catalyst '{name}'")))
}

/// Highest catalyst quality. `PoE` 2 Breach Rings go above 20.
const fn max_quality(game: Game) -> u32 {
    match game {
        Game::Poe1 => 20,
        Game::Poe2 => 50,
    }
}

/// Returns true when a `PoE` 2 item of `item_type` takes catalysts.
pub(super) fn takes_poe2_catalyst(item_type: Option<&str>, raw_text: &str) -> bool {
    matches!(item_type, Some("Ring" | "Amulet" | "Jewel"))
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
            lines.push(format!("Catalyst: {}", catalyst_name(game, name, data)?));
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
            Game::Poe2 => takes_poe2_catalyst(item_type.as_deref(), &text),
        }
    }
}
