//! Instill limits of item variants and the previews of candidate anoints.

use pob_core::Game;

use super::{TestResult, apply, craft_build, raw};
use crate::{AnointPatch, ComparedItem, item_craft_state};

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

#[test]
fn previews_each_candidate_anoint_without_changing_the_item() -> TestResult {
    for (game, base) in [(Game::Poe1, "Onyx Amulet"), (Game::Poe2, "Stellar Amulet")] {
        let text = format!("Rarity: RARE\nGlyph Charm\n{base}\nImplicits: 0\n+10 to Intelligence");
        let state = craft_build(game, &text)?;
        let before = raw(&state)?.text.clone();
        let notables = ["Heavy Buffer".to_owned(), "Quick Recovery".to_owned()];
        let previews = state.anoint_previews(1, 0, &notables)?;
        assert_eq!(previews.slot.as_deref(), Some("Amulet"));
        for (preview, notable) in previews.texts.iter().zip(&notables) {
            let preview = preview.as_deref().ok_or("missing preview")?;
            assert!(
                preview.contains(&format!("Allocates {notable}")),
                "{preview}"
            );
        }
        assert_eq!(raw(&state)?.text, before);
        let anointed = previews.texts[0].clone().ok_or("missing preview")?;
        let comparisons = state
            .item_comparison_snapshot(&ComparedItem::Text(anointed), Some("Amulet"))?
            .compute()?;
        let life = comparisons
            .iter()
            .flat_map(|comparison| &comparison.deltas)
            .find(|delta| delta.stat == "Life");
        assert!(
            life.is_some_and(|delta| delta.delta > 0.0),
            "{game:?} {comparisons:?}"
        );
    }
    Ok(())
}
