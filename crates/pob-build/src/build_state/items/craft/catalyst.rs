//! Catalysts of jewelry and `PoE` 2 jewels.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::item::{Item, LineFlag};

use super::identity::resolve_item_type;
use super::properties::same_line_field;
use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::BuildError;

/// Base maximum catalyst quality when no item modifier changes it.
///
/// The `PoE` 2 client stores `max_quality = 20` on weapon, armour, flask, map, and gem `.it`
/// files, not on `AbstractRing.it`, `AbstractAmulet.it`, `AbstractJewel.it`, `GameConstants`,
/// `ItemClasses`, `BaseItemTypes`, `AlternateQualityTypes`, or `CurrencyItems`.
pub(super) const BASE_MAX_CATALYST_QUALITY: u32 = 20;

/// A catalyst that the catalyst drop-down offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalystOption {
    /// Name, as the `Catalyst:` line of item text names it, for example `Flesh`.
    pub name: String,
    /// The modifiers that it scales, from its quality line, for example `Life`.
    pub modifiers: String,
    /// Metadata path of the catalyst item for the item, which keys the item art.
    pub base_id: String,
}

/// The catalysts of `data` for items of `item_type`, in their export order. Empty without data.
pub(super) fn catalyst_options(
    item_type: Option<&str>,
    data: Option<&GameDataBundle>,
) -> Vec<CatalystOption> {
    data.map_or_default(|data| {
        data.catalysts
            .iter()
            .map(|catalyst| CatalystOption {
                name: catalyst.name.clone(),
                modifiers: catalyst.modifiers().to_owned(),
                base_id: catalyst.base_id_for(item_type).to_owned(),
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

/// Maximum catalyst quality of a `PoE` 2 item from its active modifiers:
/// `Maximum Quality is <N>%` overrides the cap, otherwise each `+<N>% to Maximum Quality`
/// modifier adds to [`BASE_MAX_CATALYST_QUALITY`].
pub(super) fn poe2_max_catalyst_quality(item: &Item) -> u32 {
    let mut override_max: Option<u32> = None;
    let mut bonus: u32 = 0;
    for line in item
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
    {
        if let Some(value) = max_quality_override(&line.line) {
            override_max = Some(override_max.map_or(value, |prev| prev.max(value)));
        } else if let Some(value) = additional_max_quality(&line.line) {
            bonus = bonus.saturating_add(value);
        }
    }
    override_max.unwrap_or_else(|| BASE_MAX_CATALYST_QUALITY.saturating_add(bonus))
}

fn additional_max_quality(line: &str) -> Option<u32> {
    let lower = line.trim().to_ascii_lowercase();
    lower
        .strip_prefix('+')?
        .strip_suffix("% to maximum quality")?
        .trim()
        .parse()
        .ok()
}

fn max_quality_override(line: &str) -> Option<u32> {
    let lower = line.trim().to_ascii_lowercase();
    lower
        .strip_prefix("maximum quality is ")?
        .strip_suffix('%')?
        .trim()
        .parse()
        .ok()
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
        let lines = self.catalyst_lines(catalyst, patch.catalyst_quality, data)?;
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

    fn catalyst_lines(
        &self,
        catalyst: Option<&str>,
        patched_quality: Option<u32>,
        data: Option<&GameDataBundle>,
    ) -> Result<Vec<String>, BuildError> {
        let Some(name) = catalyst else {
            if patched_quality.is_some() {
                return Err(invalid("catalyst quality requires a catalyst"));
            }
            return Ok(Vec::new());
        };
        let mut lines = vec![format!("Catalyst: {}", catalyst_name(name, data)?)];
        if let Some(quality) = patched_quality {
            let max = self.properties.max_catalyst_quality;
            if quality > max {
                return Err(invalid(format!("catalyst quality must be in 0..={max}")));
            }
        }
        if let Some(quality) = patched_quality.or(self.properties.catalyst_quality) {
            lines.push(format!("CatalystQuality: {quality}"));
        }
        Ok(lines)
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
