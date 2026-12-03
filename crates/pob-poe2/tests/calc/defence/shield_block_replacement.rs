//! Block chance replaced by a tree or item mod while holding a shield.

use crate::common::{SHIELD_ITEMS, eval_build, shield_bases};
use serde_json::json;

const REPLACE_LINE: &str =
    "Gain 35% Base Chance to Block from Equipped Shield instead of the Shield's value";

fn custom_mods(line: &str) -> String {
    format!(r#"<Input name="customMods" string="{line}"/>"#)
}

#[test]
fn replace_shield_block_applies_only_with_a_shield_and_keeps_shield_value_output()
-> Result<(), String> {
    let config = custom_mods(REPLACE_LINE);
    let none = json!([]);
    let with_shield = eval_build(&none, &shield_bases(), SHIELD_ITEMS, "", &config)?;
    assert_eq!(with_shield.number("BlockChance"), Some(35.0));
    assert_eq!(with_shield.number("ShieldBlockChance"), Some(26.0));

    let plain = eval_build(&none, &shield_bases(), SHIELD_ITEMS, "", "")?;
    assert_eq!(plain.number("BlockChance"), Some(26.0));

    let no_shield = eval_build(&none, &shield_bases(), "", "", &config)?;
    assert_eq!(no_shield.number("BlockChance"), Some(0.0));
    Ok(())
}
