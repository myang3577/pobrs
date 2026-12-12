//! Turning a modifier line of an item off and on (upstream
//! `ItemsTabClass:ToggleDisplayItemModLine`).

use pob_poe2::item::{LineFlag, parse_mod_line};
use serde::{Deserialize, Serialize};

use super::controls::{find_item_mut, find_item_ref, item_controls_meta};
use crate::state::edit::not_found;
use crate::{AppError, AppState};

/// A modifier line of an item card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardLineRef {
    /// Text with the rolled values.
    pub text: String,
    /// Text with the ranges of the values.
    pub range_text: String,
    /// Number of earlier lines of the card with the same text.
    pub occurrence: usize,
}

/// `line` with the `disabled` flag added or removed.
fn toggled(line: &str) -> String {
    if parse_mod_line(line.trim()).has(LineFlag::Disabled) {
        line.replacen("{disabled}", "", 1)
            .replacen(" (disabled)", "", 1)
    } else {
        format!("{{disabled}}{}", line.trim_start())
    }
}

impl AppState {
    /// Turns a modifier line of `item_id` off, or on when it is off, and records it for undo.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or the item has no such line in its selected
    /// variant.
    pub fn toggle_item_mod_line(
        &mut self,
        item_id: u32,
        line: &CardLineRef,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let raw = find_item_ref(doc, item_id)?;
            let meta = item_controls_meta(game, raw, state.bundle(game).map(|bundle| &bundle.data));
            let selected = meta.selected_variant.filter(|_| !meta.uses_variant_groups);
            let index = raw
                .text
                .lines()
                .enumerate()
                .filter(|(_, text)| {
                    let parsed = parse_mod_line(text.trim());
                    (parsed.line == line.text || parsed.line == line.range_text)
                        && match (&parsed.variants, selected) {
                            (Some(variants), Some(selected)) => variants.contains(&selected),
                            _ => true,
                        }
                })
                .nth(line.occurrence)
                .map(|(index, _)| index)
                .ok_or_else(|| not_found(format_args!("modifier line '{}'", line.text)))?;
            let text: Vec<_> = raw
                .text
                .lines()
                .enumerate()
                .map(|(at, text)| {
                    if at == index {
                        toggled(text)
                    } else {
                        text.to_owned()
                    }
                })
                .collect();
            find_item_mut(state, item_id)?.text = text.join("\n");
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use super::CardLineRef;
    use crate::edit_tests::{doc, state_with};
    use crate::tests::bundle;
    use crate::{AppState, evaluate_build};

    fn line(text: &str, occurrence: usize) -> CardLineRef {
        CardLineRef {
            text: text.to_owned(),
            range_text: text.to_owned(),
            occurrence,
        }
    }

    fn strength(state: &AppState) -> Result<f64, Box<dyn std::error::Error>> {
        let build = doc(state)?;
        let bundle = state.bundle(build.game).ok_or("missing bundle")?;
        evaluate_build(build, bundle)?
            .stat("Str")
            .ok_or_else(|| "missing strength".into())
    }

    #[test]
    fn a_disabled_line_stops_counting_until_it_is_turned_on()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut state = state_with(
            "<PathOfBuilding><Build level=\"40\" className=\"Marauder\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
             <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nDoom Loop\nIron Ring\n\
             +10 to Strength\n{range:0.5}+(20-40) to Strength\n+10 to Strength</Item>\
             <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items></PathOfBuilding>",
        )?;
        state.load_bundle(bundle(Game::Poe1)?);
        let full = strength(&state)?;
        state.toggle_item_mod_line(1, &line("+10 to Strength", 1))?;
        assert_eq!(
            doc(&state)?.items[0].text,
            "Rarity: RARE\nDoom Loop\nIron Ring\n+10 to Strength\n{range:0.5}+(20-40) to Strength\n{disabled}+10 to Strength"
        );
        assert!((full - strength(&state)? - 10.0).abs() < f64::EPSILON);
        let ranged = CardLineRef {
            text: "+30 to Strength".to_owned(),
            range_text: "+(20-40) to Strength".to_owned(),
            occurrence: 0,
        };
        state.toggle_item_mod_line(1, &ranged)?;
        assert!(
            doc(&state)?.items[0]
                .text
                .contains("{disabled}{range:0.5}+(20-40) to Strength")
        );
        state.toggle_item_mod_line(1, &ranged)?;
        state.toggle_item_mod_line(1, &line("+10 to Strength", 1))?;
        assert!(!doc(&state)?.items[0].text.contains("{disabled}"));
        assert!(
            state
                .toggle_item_mod_line(1, &line("+99 to Strength", 0))
                .is_err()
        );
        Ok(())
    }
}
