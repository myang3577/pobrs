//! What timeless jewels make of the notables of the shipped tree: values from the game.

use std::collections::BTreeMap;

use pob_core::build_xml::{AttributeOverride, BuildDocument, OtherAttribute, Unmodeled};
use pob_core::tree_annotations::TimelessNodeAnnotation;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use pob_poe2::calc::{
    CalcOutput, Poe2GameData, TimelessSeedScan, TimelessSockets, passive_tree_annotations,
    timeless_jewel_kinds,
};

use crate::common::calc_purpose_output;
use crate::common::real_data::shipped;

const STAGGERING_WOUNDS: u32 = 61_104;
const SOCKET: u32 = 60_735;
const SINISTER_SOCKET: u32 = 3367;

fn undying_hate(seed: u32, conqueror: &str, becomes: &[&str]) -> String {
    let lines = becomes.iter().fold(String::new(), |lines, name| {
        lines + "\nOne Conquered Notable Passive Skill becomes " + name
    });
    format!(
        "Rarity: UNIQUE\nUndying Hate\nTimeless Jewel\nLimited to: 1 Historic\n\
         Radius: Very Large\nImplicits: 0\nGlorifying the defilement of {seed} souls in tribute \
         to {conqueror}{lines}"
    )
}

fn heroic_tragedy(seed: u32) -> String {
    format!(
        "Rarity: UNIQUE\nHeroic Tragedy\nTimeless Jewel\nLimited to: 1 Historic\n\
         Radius: Very Large\nImplicits: 0\nRemembrancing {seed} songworthy deeds by the line of \
         Vorana\nPassives in radius are Conquered by the Kalguur\nHistoric"
    )
}

/// A build with `jewel` in `socket` that allocates `nodes`, and with the gear `amulet`.
fn build(
    socket: u32,
    jewel: &str,
    nodes: &[u32],
    amulet: Option<&str>,
) -> Result<BuildDocument, String> {
    let nodes = std::iter::once(&socket).chain(nodes).map(u32::to_string);
    let nodes = nodes.collect::<Vec<_>>().join(",");
    let (item, slot) = amulet.map_or_default(|text| {
        (
            format!("<Item id=\"2\">{text}</Item>"),
            "<Slot name=\"Amulet\" itemId=\"2\"/>",
        )
    });
    BuildDocument::parse(&format!(
        "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" treeVersion=\"1_0\" nodes=\"{nodes}\">\
         <Sockets><Socket itemId=\"1\" nodeId=\"{socket}\"/></Sockets></Spec></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">{jewel}</Item>{item}\
         <ItemSet id=\"1\">{slot}</ItemSet></Items><Skills/><Config/></PathOfBuilding2>"
    ))
    .map_err(|err| err.to_string())
}

fn game() -> Result<Poe2GameData<'static>, String> {
    let shipped = shipped()?;
    Ok(Poe2GameData::new(
        &shipped.tree,
        &shipped.data,
        &shipped.constants,
        &shipped.parser,
    ))
}

fn conquered(socket: u32, jewel: &str) -> Result<Vec<TimelessNodeAnnotation>, String> {
    let doc = build(socket, jewel, &[], None)?;
    Ok(passive_tree_annotations(&doc, game()?).timeless_nodes)
}

fn output(doc: &BuildDocument) -> Result<CalcOutput, String> {
    calc_purpose_output(doc, &game()?, pob_core::CalcPurpose::Main)
}

#[test]
fn desecrated_lines_land_on_the_notables_of_the_game() -> Result<(), String> {
    type Case<'a> = (u32, u32, &'a str, &'a [(&'a str, &'a str)]);
    let cases: [Case<'_>; 7] = [
        (
            60_735,
            20_173,
            "Ulaman",
            &[
                ("Certain Hand", "Catapult"),
                ("Unburdened Shadow", "Wasting"),
            ],
        ),
        (60_735, 15_242, "Kulemak", &[("Kingslayer", "Strike Fast")]),
        (
            60_735,
            27_832,
            "Kurgal",
            &[
                ("Terse Curses", "Prolonged Assault"),
                ("Heightened Shadows", "Non Lethal"),
            ],
        ),
        (
            61_834,
            7717,
            "Kulemak",
            &[("Unsavored Feast", "Explosives Expert")],
        ),
        (
            46_882,
            15_340,
            "Amanamu",
            &[
                ("Twisted Steel", "Dread Engineer's Concoction"),
                ("Unburdened Shadow", "Bond of the Ape"),
            ],
        ),
        (
            32_763,
            15_340,
            "Amanamu",
            &[
                ("Twisted Steel", "Inescapable Cold"),
                ("Unburdened Shadow", "Archon of the Blizzard"),
            ],
        ),
        (
            21_984,
            15_340,
            "Amanamu",
            &[
                ("Twisted Steel", "Bone Armour"),
                ("Unburdened Shadow", "Forthcoming"),
            ],
        ),
    ];
    let overrides = &shipped()?.data.legion.conquest.overrides;
    for (socket, seed, conqueror, expected) in cases {
        let names: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
        let found: BTreeMap<String, String> =
            conquered(socket, &undying_hate(seed, conqueror, &names))?
                .into_iter()
                .filter(|node| {
                    overrides
                        .iter()
                        .any(|o| o.passive.name == node.display_name)
                })
                .map(|node| (node.display_name, node.original_name))
                .collect();
        let expected: BTreeMap<String, String> = expected
            .iter()
            .map(|(name, original)| ((*name).to_owned(), (*original).to_owned()))
            .collect();
        assert_eq!(found, expected, "socket {socket}, seed {seed}");
    }
    Ok(())
}

#[test]
fn desecrated_notables_take_the_passives_of_the_game() -> Result<(), String> {
    let jewel = undying_hate(8205, "Amanamu", &["Grand Tribute", "Ephemeral Contact"]);
    let nodes = conquered(61_834, &jewel)?;
    let name = |id: u32| {
        let node = nodes.iter().find(|node| node.node_id == id);
        node.map(|node| node.display_name.as_str())
    };
    assert_eq!(name(63_659), Some("Grand Tribute"));
    assert_eq!(name(37_688), Some("Ephemeral Contact"));
    Ok(())
}

#[test]
fn a_conquered_notable_gives_its_new_stats() -> Result<(), String> {
    let nodes = conquered(SOCKET, &heroic_tragedy(5998))?;
    let wounds = nodes
        .iter()
        .find(|node| node.node_id == STAGGERING_WOUNDS)
        .ok_or("Staggering Wounds is not conquered")?;
    assert_eq!(wounds.original_name, "Staggering Wounds");
    assert_eq!(wounds.display_name, "Natural Energies");
    assert!(wounds.replaced);
    assert_eq!(
        wounds.stats,
        [
            "40% increased maximum Energy Shield",
            "+10% to Lightning Resistance"
        ]
    );

    let resistance = |jewel: &str, nodes: &[u32], amulet: Option<&str>| {
        let output = output(&build(SOCKET, jewel, nodes, amulet)?)?;
        output
            .number("LightningResist")
            .ok_or_else(|| "no Lightning Resistance".to_owned())
    };
    let jewel = heroic_tragedy(5998);
    let base = resistance(&jewel, &[], None)?;
    assert_eq!(resistance(&jewel, &[STAGGERING_WOUNDS], None)?, base + 10.0);
    let no_seed_of_an_item = heroic_tragedy(8001);
    assert_eq!(
        resistance(&no_seed_of_an_item, &[STAGGERING_WOUNDS], None)?,
        base
    );
    // An amulet that allocates the notable gives the conquered one.
    let amulet =
        "Rarity: RARE\nTest Amulet\nAmber Amulet\nImplicits: 0\nAllocates Staggering Wounds";
    assert_eq!(resistance(&jewel, &[], Some(amulet))?, base + 10.0);
    Ok(())
}

#[test]
fn conquered_notables_scale_with_the_tribute_of_small_passives() -> Result<(), String> {
    let jewel = undying_hate(16_345, "Ulaman", &["Calloused Marrow"]);
    let nodes = conquered(26_196, &jewel)?;
    let named = |name: &str| -> Vec<u32> {
        let nodes = nodes.iter().filter(|node| node.display_name == name);
        nodes.map(|node| node.node_id).collect()
    };
    let small = named("Tribute");
    let stats = |small: &[u32], notable: &str| -> Result<[Option<f64>; 3], String> {
        let notable = *named(notable).first().ok_or("no such conquered notable")?;
        let output = output(&build(26_196, &jewel, &[small, &[notable]].concat(), None)?)?;
        Ok(["Tribute", "ManaRecoveryRateMod", "Life"].map(|stat| output.number(stat)))
    };
    // 2% increased Mana Recovery rate per 10 Tribute
    let [tribute, recovery, life] = stats(&small[..19], "Ravenous Mind")?;
    assert_eq!((tribute, recovery), (Some(95.0), Some(1.18)));
    // 5% increased maximum Life if you have at least 100 Tribute
    let life = life.ok_or("no Life")?;
    assert_eq!(stats(&small[..19], "Calloused Marrow")?[2], Some(life));
    let more_life = Some((life * 1.05).round());
    assert_eq!(stats(&small[..20], "Calloused Marrow")?[2], more_life);
    Ok(())
}

#[test]
fn the_seed_finder_reads_the_conquests_of_the_calculation() -> Result<(), String> {
    let shipped = shipped()?;
    let kind = &timeless_jewel_kinds()[0];
    let scan = TimelessSeedScan::new(&shipped.data, &shipped.tree, kind, SOCKET, None)
        .ok_or("the socket holds timeless jewels")?;
    let found: BTreeMap<u32, String> = scan
        .seed_nodes(5998)
        .into_iter()
        .map(|node| (node.node_id, node.mods[0].def.name.clone()))
        .collect();
    let conquered: BTreeMap<u32, String> = conquered(SOCKET, &kind.item_text(5998, "vorana"))?
        .into_iter()
        .filter(|node| {
            shipped
                .tree
                .node(node.node_id)
                .is_some_and(|node| node.kind == NodeKind::Notable)
        })
        .map(|node| (node.node_id, node.display_name))
        .collect();
    assert!(found.len() > 10);
    assert_eq!(found, conquered);
    assert_eq!(scan.seeds().len(), 7901);
    assert_eq!(scan.seed_nodes(99), []);
    let change = scan.node_change(5998, STAGGERING_WOUNDS);
    assert_eq!(
        change.map(|change| change.name),
        Some("Natural Energies".to_owned())
    );
    Ok(())
}

#[test]
fn sinister_sockets_hold_no_timeless_jewel() -> Result<(), String> {
    let shipped = shipped()?;
    let sockets = shipped
        .tree
        .nodes
        .iter()
        .filter(|node| TimelessSockets::accepts(&shipped.data, node));
    assert_eq!(sockets.count(), 60);
    assert_eq!(conquered(SINISTER_SOCKET, &heroic_tragedy(5998))?, []);
    Ok(())
}

#[test]
fn a_socket_has_the_name_of_its_closest_keystone_or_notable() -> Result<(), String> {
    let shipped = shipped()?;
    let sockets = TimelessSockets::new(&shipped.data, &shipped.tree);
    assert_eq!(sockets.area_name(SOCKET), Some("Staggering Wounds"));
    assert_eq!(sockets.area_name(47_055), Some("Chaos Inoculation"));
    Ok(())
}

/// The passive has the name of the option (`PassiveSpec.lua` `SwitchAttributeNode`), so the Abyss
/// replaces it instead of adding Tribute to it.
#[test]
fn the_abyss_replaces_the_attribute_options_of_the_pathfinder() -> Result<(), String> {
    const ATTRIBUTE: u32 = 11_604;
    const WISDOM: u32 = 46_454;
    let conquest = |option: &str| -> Result<(bool, String), String> {
        let mut doc = build(
            32_671,
            &undying_hate(5000, "Ulaman", &[]),
            &[ATTRIBUTE, WISDOM],
            None,
        )?;
        let spec = doc.specs.first_mut().ok_or("no spec")?;
        spec.attribute_overrides.push(AttributeOverride {
            others: vec![OtherAttribute {
                node_id: ATTRIBUTE,
                name: option.to_owned(),
                unmodeled: Unmodeled::default(),
            }],
            ..AttributeOverride::default()
        });
        let nodes = passive_tree_annotations(&doc, game()?).timeless_nodes;
        let node = nodes.into_iter().find(|node| node.node_id == ATTRIBUTE);
        let node = node.ok_or("the passive is not conquered")?;
        Ok((node.replaced, node.stats.join(", ")))
    };
    assert_eq!(conquest("Strength")?, (false, "+3 to Tribute".to_owned()));
    assert_eq!(conquest("Damage")?, (true, "+5 to Tribute".to_owned()));
    Ok(())
}

/// Upstream has the conquests of notables for the current tree only.
#[test]
fn notables_of_earlier_trees_keep_their_stats() -> Result<(), String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/tree-poe2-0_4.json");
    let tree = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    let tree: PassiveTreeData = serde_json::from_str(&tree).map_err(|err| err.to_string())?;
    let shipped = shipped()?;
    let game = Poe2GameData::new(&tree, &shipped.data, &shipped.constants, &shipped.parser);
    let doc = build(26_196, &undying_hate(13_891, "Amanamu", &[]), &[], None)?;
    let nodes = passive_tree_annotations(&doc, game).timeless_nodes;
    assert!(nodes.iter().any(|node| node.display_name == "Tribute"));
    let notables = nodes.iter().filter(|node| {
        let node = tree.node(node.node_id);
        node.is_some_and(|node| node.kind == NodeKind::Notable)
    });
    assert_eq!(notables.count(), 0);
    Ok(())
}
