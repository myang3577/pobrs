//! Crafting on `PoE` 2 bases that share a name.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::affix::load_affix_data;
use super::super::{TestResult, craft_build};
use crate::AffixQuery;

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
fn the_affix_pool_follows_the_saved_base_id() -> TestResult {
    let items = [("Mail/Str", "StrAffix"), ("Mail/Dex", "DexAffix")];
    for (id, expected) in items {
        let mut state = craft_build(
            Game::Poe2,
            &format!(
                "Rarity: RARE\nDoom Coat\nGrasping Mail\nBase Type Id: {id}\nImplicits: 0\n\
                 +10 to maximum Life"
            ),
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
        let pool = state.available_item_affixes(1, &AffixQuery::default())?;
        let groups: Vec<String> = pool.groups.into_iter().map(|group| group.group).collect();
        assert_eq!(groups, [expected]);
    }
    Ok(())
}
