use pob_core::Game;

use super::controls::item_controls_meta;
use crate::VariantSlot;
use crate::edit_tests::{doc, state_with};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn alternate_slots_round_trip_xml_and_text_for_both_games() -> TestResult {
    let selectors = "Alt Variant: 1\nSelected Alt Variant Two: 1\nAlt Variant 3: 1\n\
        Selected Alt Variant 4: 1\nHas Alt Variant Five: true";
    let text = format!(
        "Rarity: UNIQUE\nTest Amulet\nJade Amulet\nVariant: First\nVariant: Second\n\
         Selected Variant: 1\n{selectors}\nImplicits: 0\n{mod_line}",
        mod_line = "{variant:2}+(10-20) to maximum Life"
    );
    for (game, root) in [
        (Game::Poe1, "PathOfBuilding"),
        (Game::Poe2, "PathOfBuilding2"),
    ] {
        let xml = format!(
            "<{root}><Build/><Items><Item id=\"1\" variantAlt2=\"1\" variantAlt4=\"1\">\
             {text}</Item></Items></{root}>"
        );
        let mut state = state_with(&xml)?;
        let original = doc(&state)?.items[0].clone();
        assert_eq!(
            item_controls_meta(game, &original, None).alt_variants.len(),
            5
        );
        assert!(state.set_item_alt_variant(1, 0, 1).is_err());
        assert!(state.set_item_alt_variant(1, 5, 3).is_err());
        assert!(!state.can_undo());
        for slot in 1..=5 {
            state.set_item_alt_variant(1, slot, 2)?;
        }
        let updated = &doc(&state)?.items[0];
        let metadata = item_controls_meta(game, updated, None);
        assert_eq!(metadata.selected_variant, Some(1));
        assert!(
            metadata
                .alt_variants
                .iter()
                .all(|control| control.selected == Some(2))
        );
        assert_eq!(metadata.rollable_mods.len(), 1);
        assert!(updated.text.contains("Alt Variant 3: 2"));
        assert!(updated.text.contains("Selected Alt Variant Five: 2"));
        assert_eq!(
            [
                updated.variant_alt,
                updated.variant_alt2,
                updated.variant_alt3,
                updated.variant_alt4,
                updated.variant_alt5
            ],
            [Some(2); 5]
        );
        let exported = crate::import_build_input(&state.export_build_xml()?)?;
        assert_eq!(exported.items[0], *updated);
        state.undo()?;
        assert_eq!(doc(&state)?.items[0].variant_alt5, None);
        state.redo()?;
        assert_eq!(doc(&state)?.items[0].variant_alt5, Some(2));
    }
    Ok(())
}

#[test]
fn poe2_base_variant_is_independent_of_primary_and_group_selections() -> TestResult {
    let text = "Rarity: UNIQUE\nTest Amulet\nJade Amulet\nBase Variant: Jade Amulet\n\
        Base Variant: Gold Amulet\nVariant: First\nVariant: Second\nVariant: Third\nVariant: Fourth\n\
        Version: Current\nVersion: Old\nSelected Version: 1\nSelected Variant Group: 1 = 1\n\
        Selected Variant Group: 2 = 4\nImplicits: 0\n\
        {variant:1}{group:1}{base:1}+(10-20) to maximum Life\n\
        {variant:2}{group:1}{base:2}+(30-40) to maximum Life\n\
        {version:2}{variant:3}{group:1}+(50-60) to maximum Life\n\
        {variant:4}{group:2}+15 to Strength";
    let xml = format!(
        "<PathOfBuilding2><Build/><Items><Item id=\"1\" variant=\"1\">{text}</Item></Items></PathOfBuilding2>"
    );
    let mut state = state_with(&xml)?;
    let original = doc(&state)?.items[0].clone();
    let initial = item_controls_meta(Game::Poe2, &original, None);
    assert_eq!(
        initial.base_variant.ok_or("missing base choices")?.selected,
        Some(1)
    );
    assert!(state.set_item_alt_variant(1, 1, 3).is_err());
    assert!(
        state
            .set_item_variant_slot(1, VariantSlot::Base, 3)
            .is_err()
    );
    state.set_item_variant_slot(1, VariantSlot::Base, 2)?;
    state.set_item_alt_variant(1, 1, 2)?;
    let item = &doc(&state)?.items[0];
    assert_eq!(item.variant, Some(1));
    assert_eq!(item.variant_alt, None);
    assert!(item.text.contains("Selected Base Variant: 2"));
    assert!(item.text.contains("Selected Variant Group: 2 = 4"));
    let meta = item_controls_meta(Game::Poe2, item, None);
    assert!(!meta.has_alt_variants);
    assert_eq!(
        meta.base_variant.ok_or("missing base choices")?.selected,
        Some(2)
    );
    assert_eq!(meta.alt_variants[0].selected, Some(2));
    assert_eq!(meta.rollable_mods[0].text, "+(30-40) to maximum Life");
    state.undo()?;
    state.undo()?;
    assert_eq!(doc(&state)?.items[0], original);
    Ok(())
}

#[test]
fn alt_variant_numeric_enable_word_alias_and_empty_spec_preserve_selections() -> TestResult {
    for (game, root) in [
        (Game::Poe1, "PathOfBuilding"),
        (Game::Poe2, "PathOfBuilding2"),
    ] {
        let xml = format!(
            "<{root}><Build/><Items><Item id=\"1\" variantAlt=\"2\">Rarity: UNIQUE\n\
             Alias Amulet\nJade Amulet\nVariant: One\nVariant: Two\n\
             Has Alt Variant: true\nSelected Alt Variant:\n\
             Has Alt Variant 2: true\nAlt Variant Two: 1\nImplicits: 0\n\
             {{variant:2}}+25 to maximum Life</Item></Items></{root}>"
        );
        let mut state = state_with(&xml)?;
        let before = item_controls_meta(game, &doc(&state)?.items[0], None);
        assert_eq!(before.alt_variants.len(), 2);
        assert_eq!(before.alt_variants[0].selected, Some(2));
        assert_eq!(before.alt_variants[1].selected, Some(1));

        state.set_item_alt_variant(1, 2, 2)?;
        let updated = &doc(&state)?.items[0];
        assert!(
            updated.text.contains("Alt Variant Two: 2"),
            "{}",
            updated.text
        );
        assert!(!updated.text.contains("Alt Variant Two: 1"));
        let after = item_controls_meta(game, updated, None);
        assert_eq!(after.alt_variants[0].selected, Some(2));
        assert_eq!(after.alt_variants[1].selected, Some(2));
    }
    Ok(())
}

#[test]
fn version_is_selected_in_both_games() -> TestResult {
    for (game, root) in [
        (Game::Poe1, "PathOfBuilding"),
        (Game::Poe2, "PathOfBuilding2"),
    ] {
        let xml = format!(
            "<{root}><Build/><Items><Item id=\"1\">Rarity: UNIQUE\nTest Amulet\nJade Amulet\n\
             Version: Old\nVersion: Current\nImplicits: 0\n\
             {{version:1}}+(10-20) to maximum Life\n\
             {{version:2}}+(30-40) to maximum Life</Item></Items></{root}>"
        );
        let mut state = state_with(&xml)?;
        let before = item_controls_meta(game, &doc(&state)?.items[0], None);
        assert_eq!(before.version.ok_or("missing versions")?.selected, Some(2));
        assert_eq!(before.rollable_mods[0].text, "+(30-40) to maximum Life");
        assert!(
            state
                .set_item_variant_slot(1, VariantSlot::Version, 3)
                .is_err()
        );
        state.set_item_variant_slot(1, VariantSlot::Version, 1)?;
        let after = item_controls_meta(game, &doc(&state)?.items[0], None);
        assert_eq!(after.version.ok_or("missing versions")?.selected, Some(1));
        assert_eq!(after.rollable_mods[0].text, "+(10-20) to maximum Life");
    }
    Ok(())
}
