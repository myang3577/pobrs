//! The minimum and the `OVERRIDE` of the Spirit pool, the zero-Spirit guard, and the Spirit of
//! equipment.

use pob_core::mod_db::{ModQuery, ModType};
use pob_core::{CalcMode, CalcRequest};
use pob_poe2::calc::{Poe2GameData, calculate_request, stat_breakdown};

use crate::{NO_QUESTS, build, constants, data, num, run, tree};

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

#[test]
fn the_spirit_of_an_item_is_base_spirit_from_gear() -> Result<(), String> {
    let items = r#"<Item id="1">Rarity: NORMAL
Test Robe
Spirit: 40
Implicits: 0</Item><Item id="2">Rarity: NORMAL
Test Ring
Implicits: 0
+10 to Spirit</Item><ItemSet id="1"><Slot name="Body Armour" itemId="1"/>
<Slot name="Ring 1" itemId="2"/></ItemSet>"#;
    let doc = build(1, "1", "", items, NO_QUESTS)?;
    let (tree, data, constants) = (tree()?, data()?, constants()?);
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        conquest_source: None,
    };
    let gear = ModQuery {
        names: vec!["Spirit".to_owned()],
        is_list: false,
        mod_type: Some(ModType::Base),
        cfg: None,
        enemy: false,
        actor: None,
        source: Some("Item".to_owned()),
    };
    let request = CalcRequest {
        queries: &[&gear],
        ..CalcRequest::default()
    };
    let result = calculate_request(&doc, &game, &request);
    assert_eq!(result.mods[0].total, 50.0);
    assert_eq!(num(&result.output, "Spirit"), 50.0);
    let breakdown = stat_breakdown(&doc, &game, CalcMode::Effective, "Spirit")
        .map_err(|e| e.to_string())?
        .ok_or("missing Spirit breakdown")?;
    assert!(
        breakdown
            .entries
            .iter()
            .any(|e| e.source == "Item:Test Robe" && (e.value - 40.0).abs() < 1e-9),
        "expected Item:Test Robe in breakdown: {:?}",
        breakdown.entries
    );
    Ok(())
}
