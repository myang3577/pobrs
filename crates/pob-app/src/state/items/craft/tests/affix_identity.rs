//! The name and the level requirement that crafted affixes give (upstream `ItemClass:Craft`).

use pob_core::Game;
use serde_json::{Value, json};

use super::affix::{apply_id, load_affix_data};
use super::{TestResult, apply, craft_build, raw};

fn flask_base(game: Game, name: &str, item_type: &str, req_level: u32) -> Value {
    let (flask, charm) = match game {
        Game::Poe1 => (
            json!({"life": 2400, "mana": 0, "duration": 3.5, "charges_used": 15,
                              "charges_max": 45, "buff": []}),
            Value::Null,
        ),
        Game::Poe2 => (
            Value::Null,
            json!({"life": 0, "mana": 0, "duration": 3.0,
                                           "charges_used": 20, "charges_max": 40, "buff": []}),
        ),
    };
    json!([{"implicit_mod_types": [], "name": name, "base_id": null, "item_type": item_type,
            "sub_type": null, "socket_limit": null, "tags": ["flask", "default"],
            "implicit": null, "req_level": req_level, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null, "flask": flask, "charm": charm,
            "tincture": null}])
}

fn affix(id: &str, source: &str, affix_type: &str, name: &str, line: &str, level: u32) -> Value {
    json!({"id": id, "affix_type": affix_type, "source": source, "affix_name": name,
           "lines": [line], "level": level, "group": id, "mod_tags": [],
           "weight_keys": ["default"], "weight_vals": [1000]})
}

fn header(text: &str) -> Vec<&str> {
    text.lines()
        .take_while(|line| !line.starts_with("Implicits:"))
        .collect()
}

#[test]
fn affixes_name_a_magic_flask_and_set_its_level_requirement() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: NORMAL\nDivine Life Flask\nImplicits: 0",
    )?;
    load_affix_data(
        &mut state,
        Game::Poe1,
        flask_base(Game::Poe1, "Divine Life Flask", "Flask", 60),
        json!([
            affix(
                "Ample",
                "flask",
                "prefix",
                "Ample",
                "+(10-15) to Maximum Charges",
                2
            ),
            affix(
                "Rainbow",
                "flask",
                "suffix",
                "of the Rainbow",
                "+(25-30)% to all Elemental Resistances during Effect",
                85
            ),
        ]),
    )?;
    apply_id(&mut state, "Ample")?;
    assert_eq!(
        header(&raw(&state)?.text),
        ["Rarity: MAGIC", "Ample Divine Life Flask", "LevelReq: 60"]
    );
    // 80% of level 85 is 68.
    apply_id(&mut state, "Rainbow")?;
    assert_eq!(
        header(&raw(&state)?.text),
        [
            "Rarity: MAGIC",
            "Ample Divine Life Flask of the Rainbow",
            "LevelReq: 68"
        ]
    );
    apply(&mut state, |patch| patch.remove_mod_index = Some(0))?;
    assert_eq!(
        header(&raw(&state)?.text),
        [
            "Rarity: MAGIC",
            "Divine Life Flask of the Rainbow",
            "LevelReq: 68"
        ]
    );
    Ok(())
}

#[test]
fn a_rare_poe2_item_gets_the_level_requirement_but_keeps_its_name() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: RARE\nGrim Bane\nRuby Charm\nImplicits: 0",
    )?;
    load_affix_data(
        &mut state,
        Game::Poe2,
        flask_base(Game::Poe2, "Ruby Charm", "Charm", 5),
        json!([affix(
            "Constant",
            "charm",
            "suffix",
            "of the Constant",
            "(23-30)% increased Charges gained",
            46
        )]),
    )?;
    apply_id(&mut state, "Constant")?;
    assert_eq!(
        header(&raw(&state)?.text),
        ["Rarity: RARE", "Grim Bane", "Ruby Charm", "LevelReq: 36"]
    );
    Ok(())
}
