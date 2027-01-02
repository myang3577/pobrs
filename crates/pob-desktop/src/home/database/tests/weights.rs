//! The estimated weights of the `PoE` 2 modifiers.

use std::collections::{BTreeMap, BTreeSet};

use pob_data_gen::game_data::{SpawnWeightClass, SpawnWeights};

use super::*;

/// Adds a ring whose modifier has an estimated weight, and a quiver with one whose weight is not
/// known.
pub(super) fn add_to(data: &mut GameDataBundle) -> Result<(), serde_json::Error> {
    let mut classes = Vec::new();
    for (name, item_type, tag, unknown) in [
        ("Iron Ring", "Ring", "ring", None),
        ("Fire Quiver", "Quiver", "quiver", Some("QuiverPierce")),
    ] {
        let mut base = item_base(name, item_type, &[tag, "default"]);
        base["base_id"] = json!(item_type);
        data.bases.push(serde_json::from_value(base)?);
        let known = format!("{item_type}Accuracy");
        for id in [known.as_str()].into_iter().chain(unknown) {
            let affix = json!({"id": id, "affix_type": "suffix", "source": "explicit",
                "affix_name": "", "lines": [format!("Estimated {id}")], "level": 1, "group": id,
                "mod_tags": [], "weight_keys": [tag, "default"], "weight_vals": [1, 0]});
            data.item_affixes.push(serde_json::from_value(affix)?);
        }
        classes.push(SpawnWeightClass {
            bases: BTreeSet::from([item_type.to_owned()]),
            weights: BTreeMap::from([(known, 750)]),
        });
    }
    data.spawn_weights = Some(SpawnWeights {
        patch: "1.0".to_owned(),
        classes,
    });
    Ok(())
}

#[gpui::test]
fn only_known_weights_give_odds(cx: &mut TestAppContext) {
    let Some(mut test) = open_overview("database_estimated_weights", cx) else {
        return;
    };
    test.switch_game(Game::Poe2);
    click(test.cx, "rail-item-database");
    click(test.cx, "database-all-Modifiers");
    for (item_type, has_odds) in [("Ring", true), ("Quiver", false)] {
        test.search(&format!("Estimated {item_type}Accuracy"));
        let selected = test.selected().map(|(category, _)| category);
        assert_eq!(selected, Some(DatabaseCategory::Modifiers), "{item_type}");
        let mut shows = |name| test.cx.debug_bounds(name).is_some();
        assert!(shows("database-weights-note-0"), "{item_type}");
        assert_eq!(shows("database-want-0-0"), has_odds, "{item_type}");
        assert_eq!(shows("database-odds"), has_odds, "{item_type}");
    }
}
