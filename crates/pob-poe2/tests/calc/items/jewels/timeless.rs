//! Timeless jewels: `Heroic Tragedy` and `Undying Hate` conquests (`PassiveSpec.lua:1608-1790`),
//! the `Historic` jewel limit (`CalcSetup.lua:1281`), and their tree annotations.

use std::fmt::Write;

use crate::{calculate_build, passive_tree_annotations};
use pob_core::CalcRequest;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{Poe2GameData, calculate_request};
use serde_json::{Value, json};

use crate::common::builders::sorceress_class;

/// Test passives: `(id, name, kind, x)`. Sockets 2 and 9 sit near the origin. Every non-socket
/// passive gives `+10 to Strength`. Node 7 is an ascendancy keystone.
const PASSIVES: [(u32, &str, &str, f64); 8] = [
    (1, "Start", "class_start", -9000.0),
    (2, "Socket A", "jewel_socket", 0.0),
    (9, "Socket B", "jewel_socket", 50.0),
    (3, "Some Keystone", "keystone", 100.0),
    (4, "Strength", "normal", 200.0),
    (5, "Plain", "normal", 300.0),
    (6, "Big", "notable", 400.0),
    (7, "Ascended", "keystone", 500.0),
];

const UNDYING_HATE: &str = "Undying Hate\nTimeless Jewel\nLimited to: 1 Historic\n\
    Radius: Very Large\nGlorifying the defilement of 1000 souls in tribute to Amanamu\n\
    Passives in radius are Conquered by the Abyssals\nHistoric";

const HEROIC_TRAGEDY: &str = "Heroic Tragedy\nTimeless Jewel\nLimited to: 1 Historic\n\
    Radius: Very Large\nRemembrancing 1765 songworthy deeds by the line of Vorana\n\
    Passives in radius are Conquered by the Kalguur\nHistoric";

fn tree() -> Result<PassiveTreeData, serde_json::Error> {
    let (groups, nodes): (Vec<Value>, Vec<Value>) = PASSIVES
        .iter()
        .map(|&(id, name, kind, x)| {
            let stats: &[&str] = if kind.ends_with("socket") || kind == "class_start" {
                &[]
            } else {
                &["+10 to Strength"]
            };
            (
                json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}),
                json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": name, "kind": kind, "stats": stats, "in_edges": [],
                       "out_edges": [], "grant_passive_points": 0, "group_id": id, "orbit": 0,
                       "orbit_index": 0, "ascendancy_name": (id == 7).then_some("Stormweaver")}),
            )
        })
        .unzip();
    serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": groups,
        "nodes": nodes, "classes": [sorceress_class()]
    }))
}

fn legion_node(id: &str, name: &str, lines: &[&str]) -> Value {
    json!({"id": id, "name": name, "stat_lines": lines, "sorted_stats": [], "stats": []})
}

/// Game data with the Legion passives that the conquests use.
fn data() -> Result<GameDataBundle, serde_json::Error> {
    let nodes = [
        legion_node(
            "kalguur_keystone_1",
            "Black Scythe Training",
            &["Gain no inherent bonus from Strength"],
        ),
        legion_node(
            "abyss_keystone_1",
            "Sacrifice of Flesh",
            &["+1 to Dexterity"],
        ),
        legion_node("abyss_small_tribute", "Tribute", &["+5 to Tribute"]),
    ];
    serde_json::from_value(pob_fixtures::complete_game_data(
        json!({"game": "poe2", "upstream_commit": "t",
               "legion": {"nodes": nodes, "additions": [], "abyss_notable_names": {}}}),
    ))
}

/// Build with every passive allocated and the jewels in `(socket, text)` pairs.
fn doc(jewels: &[(u32, &str)], config: &str) -> Result<BuildDocument, String> {
    let (mut items, mut sockets) = (String::new(), String::new());
    for (index, (socket, text)) in jewels.iter().enumerate() {
        let id = index + 1;
        write!(items, "<Item id=\"{id}\">Rarity: UNIQUE\n{text}</Item>")
            .map_err(|e| e.to_string())?;
        write!(sockets, "<Socket itemId=\"{id}\" nodeId=\"{socket}\"/>")
            .map_err(|e| e.to_string())?;
    }
    let allocated: Vec<String> = PASSIVES.iter().map(|p| p.0.to_string()).collect();
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"{}\"><Sockets>{sockets}</Sockets>\
         </Spec></Tree><Items>{items}</Items><Skills/><Config activeConfigSet=\"1\">\
         <ConfigSet id=\"1\">{config}</ConfigSet></Config></PathOfBuilding2>",
        allocated.join(",")
    );
    BuildDocument::parse(&xml).map_err(|e| e.to_string())
}

/// Returns `(Str, Dex)` of the build. Without a skill the calculation emits no `Tribute`, so the
/// annotations test the Tribute lines.
fn stats(jewels: &[(u32, &str)], config: &str) -> Result<[f64; 2], String> {
    let tree = tree().map_err(|e| e.to_string())?;
    let data = data().map_err(|e| e.to_string())?;
    let output = calculate_build(&doc(jewels, config)?, &tree, &data, &crate::constants()?)
        .map_err(|e| e.to_string())?
        .output;
    Ok(["Str", "Dex"].map(|stat| output.number(stat).unwrap_or_default()))
}

#[test]
fn undying_hate_replaces_keystones_and_small_passives_with_tribute() -> Result<(), String> {
    // Without a jewel: base Strength 7 plus `+10` from each of the four Strength passives.
    assert_eq!(stats(&[], "")?, [57.0, 7.0]);
    // Keystone 3 becomes `+1 to Dexterity`. Attribute passive 4 keeps its stats and gains `+3 to
    // Tribute`. Passive 5 becomes `+5 to Tribute`. Notable 6 and ascendancy keystone 7 stay.
    assert_eq!(stats(&[(2, UNDYING_HATE)], "")?, [37.0, 8.0]);
    Ok(())
}

#[test]
fn the_keystone_of_a_conqueror_comes_from_the_game_data() -> Result<(), String> {
    let tree = tree().map_err(|e| e.to_string())?;
    let mut data = data().map_err(|e| e.to_string())?;
    // Amanamu has `ConquerorIndex` 1 of `Abyss`. Its keystone passive becomes `+5 to Tribute`.
    let abyss = data
        .timeless_jewel_types
        .iter_mut()
        .find(|kind| kind.id == "Abyss")
        .ok_or("no Abyss jewel type")?;
    for keystone in &mut abyss.keystones {
        if keystone.conqueror_index == 1 {
            "abyss_small_tribute".clone_into(&mut keystone.passive);
        }
    }
    let doc = doc(&[(2, UNDYING_HATE)], "")?;
    let output = calculate_build(&doc, &tree, &data, &crate::constants()?)
        .map_err(|e| e.to_string())?
        .output;
    assert_eq!(output.number("Dex"), Some(7.0));
    assert_eq!(output.number("Str"), Some(37.0));
    Ok(())
}

#[test]
fn heroic_tragedy_replaces_only_keystones() -> Result<(), String> {
    assert_eq!(stats(&[(2, HEROIC_TRAGEDY)], "")?, [47.0, 7.0]);
    Ok(())
}

#[test]
fn only_one_historic_jewel_has_an_effect() -> Result<(), String> {
    let jewels = [(2, HEROIC_TRAGEDY), (9, UNDYING_HATE)];
    // Socket 2 comes first, so Undying Hate in socket 9 is over the limit.
    assert_eq!(stats(&jewels, "")?, [47.0, 7.0]);
    // Without limits both apply. The later Undying Hate wins the keystone.
    let ignore = r#"<Input name="ignoreJewelLimits" boolean="true"/>"#;
    assert_eq!(stats(&jewels, ignore)?, [37.0, 8.0]);
    // Reversed order: later Heroic Tragedy wins every node, clearing Undying Hate's small-node
    // Tribute override as well as its keystone.
    let reversed = [(2, UNDYING_HATE), (9, HEROIC_TRAGEDY)];
    assert_eq!(stats(&reversed, ignore)?, [47.0, 7.0]);
    // Two overlapping Undying Hate jewels apply the winning conquest once, not twice.
    let doubled = [(2, UNDYING_HATE), (9, UNDYING_HATE)];
    assert_eq!(stats(&doubled, ignore)?, [37.0, 8.0]);
    // Timeless flavor lines (`Passives in radius are Conquered by ...` and `Historic`) must not
    // produce unparsed modifier warnings.
    let tree = tree().map_err(|e| e.to_string())?;
    let bundle = data().map_err(|e| e.to_string())?;
    let out = calculate_build(
        &doc(&[(2, HEROIC_TRAGEDY)], "")?,
        &tree,
        &bundle,
        &crate::constants()?,
    )
    .map_err(|e| e.to_string())?;
    assert!(
        !out.warnings
            .iter()
            .any(|warning| warning.contains("Conquered") || warning.contains("Historic")),
        "unexpected timeless warning: {:?}",
        out.warnings
    );
    Ok(())
}

#[test]
fn annotations_list_the_conquered_passives() -> Result<(), String> {
    let tree = tree().map_err(|e| e.to_string())?;
    let data = data().map_err(|e| e.to_string())?;
    let annotations = passive_tree_annotations(&doc(&[(2, UNDYING_HATE)], "")?, &tree, &data);
    let summary: Vec<_> = annotations
        .timeless_nodes
        .iter()
        .map(|node| {
            (
                node.node_id,
                node.original_name.as_str(),
                node.display_name.as_str(),
                node.replaced,
                node.stats.join("|"),
                node.jewel_name.as_str(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                3,
                "Some Keystone",
                "Sacrifice of Flesh",
                true,
                "+1 to Dexterity".to_owned(),
                "Undying Hate"
            ),
            (
                4,
                "Strength",
                "Strength",
                false,
                "+3 to Tribute".to_owned(),
                "Undying Hate"
            ),
            (
                5,
                "Plain",
                "Tribute",
                true,
                "+5 to Tribute".to_owned(),
                "Undying Hate"
            ),
        ]
    );
    // The second Historic jewel is over the limit, so it adds no annotations.
    let doc = doc(&[(2, HEROIC_TRAGEDY), (9, UNDYING_HATE)], "")?;
    let annotations = passive_tree_annotations(&doc, &tree, &data);
    let ids: Vec<u32> = annotations
        .timeless_nodes
        .iter()
        .map(|n| n.node_id)
        .collect();
    assert_eq!(ids, [3]);
    Ok(())
}

/// `(Str, Dex)` of the build with the jewels of `items` while the tree keeps the spec's jewels.
fn stats_with_spec_jewels(items: &[(u32, &str)], spec: &[(u32, &str)]) -> Result<[f64; 2], String> {
    let tree = tree().map_err(|e| e.to_string())?;
    let data = data().map_err(|e| e.to_string())?;
    let constants = crate::constants()?;
    let spec_doc = doc(spec, "")?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        parser: &parser,
        conquest_source: Some(&spec_doc),
    };
    let output = calculate_request(&doc(items, "")?, &game, &CalcRequest::default())
        .map_err(|e| e.to_string())?
        .output;
    Ok(["Str", "Dex"].map(|stat| output.number(stat).unwrap_or_default()))
}

#[test]
fn another_jewel_in_the_socket_keeps_the_conquests_of_the_spec() -> Result<(), String> {
    assert_eq!(
        stats_with_spec_jewels(&[(2, HEROIC_TRAGEDY)], &[(2, UNDYING_HATE)])?,
        [37.0, 8.0]
    );
    assert_eq!(
        stats_with_spec_jewels(&[(2, HEROIC_TRAGEDY)], &[])?,
        [57.0, 7.0]
    );
    assert_eq!(
        stats_with_spec_jewels(&[], &[(2, HEROIC_TRAGEDY)])?,
        [47.0, 7.0]
    );
    Ok(())
}

#[test]
fn historic_limit_uses_the_original_socket_order_for_conquests() -> Result<(), String> {
    // Item calculation takes the new Heroic Tragedy in socket 2. The tree still has
    // Undying Hate's conquests, since socket 9 was within the Historic limit of the spec.
    let candidate = format!("{HEROIC_TRAGEDY}\n+4 to Strength");
    assert_eq!(
        stats_with_spec_jewels(&[(2, &candidate), (9, UNDYING_HATE)], &[(9, UNDYING_HATE)])?,
        [41.0, 8.0]
    );
    Ok(())
}
