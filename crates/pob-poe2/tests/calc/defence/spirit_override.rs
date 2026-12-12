//! The minimum and the `OVERRIDE` of the Spirit pool.

use crate::{NO_QUESTS, build, num, run};

fn spirit(nodes: &str, config: &str) -> Result<f64, String> {
    let config = format!("{NO_QUESTS}{config}");
    Ok(num(&run(&build(1, nodes, "", "", &config)?)?, "Spirit"))
}

#[test]
fn spirit_override_replaces_the_minimum_of_one() -> Result<(), String> {
    // Like Life and Mana, the pool is at least 1 (`CalcDefence.lua:94`). Upstream gives Spirit 1
    // when Hyrri's Ire replaces Kaom's Heart in a build without other Spirit.
    assert_eq!(spirit("1", "")?, 1.0);
    assert_eq!(spirit("1,8", "")?, 30.0);
    let no_spirit = r#"<Input name="customMods" string="You have no Spirit"/>"#;
    assert_eq!(spirit("1,8", no_spirit)?, 0.0);
    assert_eq!(spirit("1", no_spirit)?, 0.0);
    Ok(())
}

#[test]
fn a_passive_can_forbid_the_spirit_of_equipment() -> Result<(), String> {
    let items = r#"<Item id="1">Rarity: NORMAL
Test Robe
Spirit: 40
Implicits: 0</Item><ItemSet id="1"><Slot name="Body Armour" itemId="1"/></ItemSet>"#;
    let spirit = |nodes: &str, config: &str| -> Result<f64, String> {
        let config = format!("{NO_QUESTS}{config}");
        Ok(num(&run(&build(1, nodes, "", items, &config)?)?, "Spirit"))
    };
    assert_eq!(spirit("1,8", "")?, 70.0);
    // Only an allocated passive forbids it (`CalcSetup.lua:1739`).
    assert_eq!(spirit("1,8,18", "")?, 30.0);
    let custom = r#"<Input name="customMods" string="Cannot gain Spirit from Equipment"/>"#;
    assert_eq!(spirit("1,8", custom)?, 70.0);
    Ok(())
}
