//! Shipped `PoE` 2 game data loaded once per test binary from `data/`.

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::{constants::Poe2Constants, game_data::GameDataBundle, tree::PassiveTreeData};
use pob_poe2::calc::{CalcOutput, Poe2GameData, calculate_request};
use pob_poe2::mod_parser::ModParser;

/// Shipped `PoE` 2 bundle, constants, target passive tree, and parser from `data/`.
pub(crate) struct ShippedPoe2Data {
    pub(crate) tree: PassiveTreeData,
    pub(crate) data: GameDataBundle,
    pub(crate) constants: Poe2Constants,
    pub(crate) parser: ModParser,
}

fn load() -> Result<ShippedPoe2Data, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let read =
        |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| format!("read {name}: {e}"));
    let data: GameDataBundle =
        serde_json::from_str(&read("game-data-poe2.json")?).map_err(|e| e.to_string())?;
    let constants: Poe2Constants =
        serde_json::from_str(&read("constants-poe2.json")?).map_err(|e| e.to_string())?;
    let tree: PassiveTreeData =
        serde_json::from_str(&read("tree-poe2-1_0.json")?).map_err(|e| e.to_string())?;
    let trees = pob_fixtures::shipped_tree_names(Game::Poe2)?;
    let parser = ModParser::new(&data, trees);
    Ok(ShippedPoe2Data {
        tree,
        data,
        constants,
        parser,
    })
}

/// Returns the shipped `PoE` 2 game data loaded once for the test binary.
pub(crate) fn shipped() -> Result<&'static ShippedPoe2Data, String> {
    static DATA: OnceLock<Result<ShippedPoe2Data, String>> = OnceLock::new();
    DATA.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// Evaluates a level-90 Sorceress build against the shipped `PoE` 2 game data.
pub(crate) fn eval_real(
    raised: &str,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<CalcOutput, String> {
    eval_real_with(
        ("Sorceress", 7, 0, ""),
        (raised, items, skill_block, config_block),
        CalcPurpose::Main,
    )
}

/// Evaluates a level-90 build with explicit class, ascendancy, allocated nodes, and `purpose`
/// against the shipped `PoE` 2 game data.
pub(crate) fn eval_real_with(
    (class_name, class_id, ascend_id, nodes): (&str, u32, u32, &str),
    (raised, items, skill_block, config_block): (&str, &str, &str, &str),
    purpose: CalcPurpose,
) -> Result<CalcOutput, String> {
    let shipped = shipped()?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"90\" className=\"{class_name}\" mainSocketGroup=\"1\">{raised}</Build>\
         <Tree activeSpec=\"1\"><Spec classId=\"{class_id}\" ascendClassId=\"{ascend_id}\" nodes=\"{nodes}\"/></Tree>{items}\
         <Skills>{skill_block}</Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config_block}</ConfigSet></Config>\
         </PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let game = Poe2GameData {
        tree: &shipped.tree,
        data: &shipped.data,
        constants: &shipped.constants,
        parser: &shipped.parser,
        conquest_source: None,
    };
    let request = CalcRequest {
        purpose,
        ..CalcRequest::default()
    };
    Ok(calculate_request(&doc, &game, &request).output)
}
