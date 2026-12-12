//! Crafting on `PoE` 2 bases that share a name.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::affix_tests::load_affix_data;
use super::{TestResult, craft_build, raw};
use crate::{AffixQuery, ItemCraftPatch};

fn mail(id: &str, req_level: u32, tag: &str) -> Value {
    json!({
        "implicit_mod_types": [],
        "name": "Grasping Mail", "base_id": id, "item_type": "Body Armour", "tags": [tag],
        "req_level": req_level, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false
    })
}

fn affix(id: &str, tag: &str) -> Value {
    json!({
        "id": id, "affix_type": "prefix", "source": "explicit", "affix_name": id,
        "lines": ["+(1-9) to maximum Life"], "level": 1, "group": id, "mod_tags": [],
        "weight_keys": [tag, "default"], "weight_vals": [1000, 0]
    })
}

#[test]
fn swapping_the_base_replaces_its_saved_id() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: RARE\nDoom Coat\nGrasping Mail\nBase Type Id: Mail/Str\nImplicits: 0\n\
         +10 to maximum Life",
    )?;
    load_affix_data(
        &mut state,
        Game::Poe2,
        json!([
            mail("Mail/Str", 60, "str_armour"),
            mail("Mail/Dex", 65, "dex_armour")
        ]),
        json!([
            affix("StrAffix", "str_armour"),
            affix("DexAffix", "dex_armour")
        ]),
    )?;
    let affixes = |state: &crate::AppState| -> Result<Vec<String>, crate::AppError> {
        let pool = state.available_item_affixes(1, &AffixQuery::default())?;
        Ok(pool.groups.into_iter().map(|group| group.group).collect())
    };
    assert_eq!(affixes(&state)?, ["StrAffix"]);

    let swap = |id: Option<&str>| ItemCraftPatch {
        base_name: Some("Grasping Mail".to_owned()),
        base_type_id: id.map(str::to_owned),
        ..ItemCraftPatch::default()
    };
    state.update_item_craft(1, swap(Some("Mail/Dex")))?;
    assert!(raw(&state)?.text.contains("Base Type Id: Mail/Dex"));
    assert!(!raw(&state)?.text.contains("Mail/Str"));
    assert_eq!(affixes(&state)?, ["DexAffix"]);

    state.update_item_craft(1, swap(None))?;
    assert!(!raw(&state)?.text.contains("Base Type Id"));
    assert_eq!(affixes(&state)?, ["StrAffix"]);
    Ok(())
}
