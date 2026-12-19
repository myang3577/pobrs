//! Instill limits of item variants.

use pob_core::Game;

use super::{TestResult, apply, craft_build, raw};
use crate::{AnointPatch, item_craft_state};

#[test]
fn strugglescream_uses_the_instill_limit_of_the_selected_variant() -> TestResult {
    for (variant, slots) in [(1, 3), (2, 4)] {
        let mut state = craft_build(
            Game::Poe2,
            &format!(
                "Rarity: UNIQUE\nStrugglescream\nStellar Amulet\nVariant: Pre 0.4.0\nVariant: Current\n\
                 Selected Variant: {variant}\nImplicits: 1\n+(5-7) to all Attributes\n\
                 {{variant:1}}Can have 2 additional Instilled Modifiers\n\
                 {{variant:2}}Can have 3 additional Instilled Modifiers"
            ),
        )?;
        assert_eq!(
            item_craft_state(Game::Poe2, raw(&state)?).anoint_slots,
            slots
        );
        for slot in 0..slots {
            apply(&mut state, |patch| {
                patch.anoint = Some(AnointPatch {
                    slot,
                    notable: Some("Heavy Buffer".to_owned()),
                });
            })?;
        }
        assert_eq!(
            item_craft_state(Game::Poe2, raw(&state)?).anoints.len(),
            slots
        );
        assert!(
            apply(&mut state, |patch| {
                patch.anoint = Some(AnointPatch {
                    slot: slots,
                    notable: Some("Heavy Buffer".to_owned()),
                });
            })
            .is_err()
        );
    }
    Ok(())
}
