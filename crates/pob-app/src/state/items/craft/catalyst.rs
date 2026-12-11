//! Catalysts of jewellery and `PoE` 2 jewels.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::ParsedItem;
use pob_poe2::item::CATALYSTS;

use super::identity::{resolve_base, resolve_item_type};
use super::properties::same_line_field;
use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::AppError;

/// The catalyst of `game` with the given name, ignoring case.
fn catalyst_name(game: Game, name: &str) -> Result<&'static str, AppError> {
    let matches = |known: &&str| known.eq_ignore_ascii_case(name.trim());
    match game {
        Game::Poe1 => ParsedItem::CATALYST_NAMES.iter().copied().find(matches),
        Game::Poe2 => CATALYSTS.iter().map(|known| known.name).find(matches),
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
    ) -> Result<(), AppError> {
        if patch.catalyst.is_none() && patch.catalyst_quality.is_none() {
            return Ok(());
        }
        let catalyst = match &patch.catalyst {
            Some(catalyst) => catalyst.as_deref(),
            None => self.properties.catalyst.as_deref(),
        };
        if (catalyst.is_some() || patch.catalyst_quality.is_some())
            && !self.takes_catalyst(game, patch, data)
        {
            return Err(invalid("this item does not take catalysts"));
        }
        let quality = patch.catalyst_quality.or(self.properties.catalyst_quality);
        let mut lines = Vec::new();
        if let Some(name) = catalyst {
            lines.push(format!("Catalyst: {}", catalyst_name(game, name)?));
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

    fn takes_catalyst(
        &self,
        game: Game,
        patch: &ItemCraftPatch,
        data: Option<&GameDataBundle>,
    ) -> bool {
        let base_name = patch
            .base_name
            .as_deref()
            .unwrap_or(&self.properties.base_name);
        let item_class = patch
            .base_name
            .is_none()
            .then(|| self.item_class())
            .flatten();
        match game {
            Game::Poe1 => is_jewellery_base(base_name, item_class, data),
            Game::Poe2 => {
                let text = self.current_text();
                let item_type = resolve_item_type(game, base_name, item_class, &text, data);
                takes_poe2_catalyst(item_type.as_deref(), &text)
            }
        }
    }
}

fn is_jewellery_base(
    base_name: &str,
    item_class: Option<&str>,
    data: Option<&GameDataBundle>,
) -> bool {
    if let Some(base) = data.and_then(|data| resolve_base(base_name, data)) {
        return matches!(base.item_type.as_str(), "Ring" | "Amulet" | "Belt");
    }
    if item_class.is_some_and(|class| {
        matches!(
            class.to_ascii_lowercase().as_str(),
            "rings" | "amulets" | "belts" | "ring" | "amulet" | "belt"
        )
    }) {
        return true;
    }
    let lower = base_name.to_ascii_lowercase();
    [
        "ring", "amulet", "belt", "talisman", "vise", "sash", "obi", "hoop",
    ]
    .into_iter()
    .any(|kind| {
        lower
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|word| word == kind)
    })
}
