//! Turning a modifier line of an item off and on (upstream
//! `ItemsTabClass:ToggleDisplayItemModLine`).

use pob_poe2::item::{LineFlag, parse_mod_line};

use super::ItemReader;
use super::display::{edited_item_mut, edited_item_ref};
use crate::state::edit::not_found;
use crate::{AppError, AppState};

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
    /// Turns the modifier line at index `line` of the text of `item_id` off, or on when it is
    /// off, and records it for undo. Each line of the item card gives its index.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the data of its game is not loaded, or no line of
    /// the item card is at `line`.
    pub fn toggle_item_mod_line(&mut self, item_id: u32, line: usize) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let raw = edited_item_ref(state, item_id)?;
            let bundle = state.bundle(game).ok_or(AppError::BundleNotLoaded(game))?;
            let card = ItemReader::new(game, Some(&bundle.data))
                .card(raw, &bundle.constants, doc.meta.level)
                .ok_or(AppError::BundleNotLoaded(game))?;
            if !card.lines.iter().any(|shown| shown.source == Some(line)) {
                return Err(not_found(format_args!("modifier line {line}")));
            }
            let text: Vec<_> = raw
                .text
                .lines()
                .enumerate()
                .map(|(at, text)| {
                    if at == line {
                        toggled(text)
                    } else {
                        text.to_owned()
                    }
                })
                .collect();
            edited_item_mut(state, item_id)?.text = text.join("\n");
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use crate::edit_tests::{doc, state_with};
    use crate::tests::bundle;
    use crate::{AppState, evaluate_build};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn strength(state: &AppState) -> Result<f64, Box<dyn std::error::Error>> {
        let build = doc(state)?;
        let bundle = state.bundle(build.game).ok_or("missing bundle")?;
        evaluate_build(build, bundle)?
            .stat("Str")
            .ok_or_else(|| "missing strength".into())
    }

    /// A `PoE` 1 build that wears the ring `text`.
    fn ring_state(text: &str) -> Result<AppState, Box<dyn std::error::Error>> {
        let mut state = state_with(&format!(
            "<PathOfBuilding><Build level=\"40\" className=\"Marauder\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
             <Items activeItemSet=\"1\"><Item id=\"1\">{text}</Item>\
             <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items></PathOfBuilding>"
        ))?;
        state.load_bundle(bundle(Game::Poe1)?);
        Ok(state)
    }

    fn item_text(state: &AppState) -> Result<String, Box<dyn std::error::Error>> {
        Ok(doc(state)?.items[0].text.clone())
    }

    #[test]
    fn a_disabled_line_stops_counting_until_it_is_turned_on() -> TestResult {
        let mut state = ring_state(
            "Rarity: RARE\nDoom Loop\nIron Ring\n\
             +10 to Strength\n{range:0.5}+(20-40) to Strength\n+10 to Strength",
        )?;
        let full = strength(&state)?;
        state.toggle_item_mod_line(1, 5)?;
        assert_eq!(
            item_text(&state)?,
            "Rarity: RARE\nDoom Loop\nIron Ring\n+10 to Strength\n{range:0.5}+(20-40) to Strength\n{disabled}+10 to Strength"
        );
        assert!((full - strength(&state)? - 10.0).abs() < f64::EPSILON);
        state.toggle_item_mod_line(1, 5)?;
        assert!(!item_text(&state)?.contains("{disabled}"));
        // Only the lines of the card can change.
        assert!(state.toggle_item_mod_line(1, 0).is_err());
        assert!(state.toggle_item_mod_line(1, 6).is_err());
        Ok(())
    }

    #[test]
    fn a_click_turns_off_the_line_it_is_on_when_another_line_has_its_rolled_text() -> TestResult {
        let mut state = ring_state(
            "Rarity: RARE\nDoom Loop\nIron Ring\n+30 to Strength\n{range:0.5}+(20-40) to Strength",
        )?;
        state.toggle_item_mod_line(1, 4)?;
        assert_eq!(
            item_text(&state)?,
            "Rarity: RARE\nDoom Loop\nIron Ring\n+30 to Strength\n{disabled}{range:0.5}+(20-40) to Strength"
        );
        Ok(())
    }

    #[test]
    fn a_line_of_an_alternate_variant_turns_off() -> TestResult {
        let mut state = ring_state(
            "Rarity: UNIQUE\nTwin Loop\nIron Ring\nVariant: Might\nVariant: Speed\n\
             Selected Variant: 1\nHas Alt Variant: true\nSelected Alt Variant: 2\nImplicits: 0\n\
             {variant:1}+10 to Strength\n{variant:2}+20 to Strength",
        )?;
        let card = {
            let build = doc(&state)?;
            let bundle = state.bundle(Game::Poe1).ok_or("missing bundle")?;
            crate::ItemReader::new(Game::Poe1, Some(&bundle.data))
                .card(&build.items[0], &bundle.constants, build.meta.level)
                .ok_or("missing card")?
        };
        let sources: Vec<_> = card.lines.iter().map(|line| line.source).collect();
        assert_eq!(sources, [Some(9), Some(10)]);
        state.toggle_item_mod_line(1, 10)?;
        assert!(
            item_text(&state)?
                .ends_with("{variant:1}+10 to Strength\n{disabled}{variant:2}+20 to Strength"),
            "{}",
            item_text(&state)?
        );
        Ok(())
    }
}
