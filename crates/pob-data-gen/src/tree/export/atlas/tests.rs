//! Converter tests for `PoE 1` Atlas passive trees.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::super::NodeKind;
use super::super::super::atlas::{
    AtlasConnection, AtlasGatewayPair, AtlasVariant, GroupBackgroundOffset,
};
use super::{convert, source::SourceAtlasTree};

fn fixture_json(ruthless: bool) -> Value {
    let mut value = json!({
        "tree": "Atlas",
        "constants": {
            "orbitRadii": [0, 82, 162, 335, 493, 662, 846],
            "skillsPerOrbit": [1, 6, 16, 16, 40, 72, 72]
        },
        "points": { "totalPoints": 150, "ascendancyPoints": 0 },
        "groups": {
            "1": {
                "x": 0.0, "y": 0.0, "orbits": [0, 1],
                "nodes": ["29045", "100", "200"],
                "background": { "image": "GroupBackgroundCleansingFire", "offsetX": 3, "offsetY": -14 }
            },
            "2": {
                "x": 500.0, "y": -500.0, "orbits": [0, 2],
                "nodes": ["300", "2017", "54197", "400"]
            }
        },
        "nodes": {
            "root": { "group": 0, "orbit": 0, "orbitIndex": 0, "out": ["29045"], "in": [] },
            "29045": {
                "name": "", "icon": "", "stats": [],
                "group": 1, "orbit": 0, "orbitIndex": 0,
                "out": ["100", "2017"], "in": []
            },
            "100": {
                "name": "Secrets Unveiled",
                "icon": "Art/2DArt/SkillIcons/passives/AtlasTrees/JunNotable4.png",
                "isNotable": true,
                "isMultipleChoiceVariant": true,
                "stats": ["[Mirage] encounters in your Maps have +10% [SurpassChance|Surpassing Chance]"],
                "variantEffects": [
                    {
                        "effect": 55878,
                        "stats": ["Immortal Syndicate Members in your Maps have 25% chance to\r\ndrop a [KaruiEnshroudingCrystal|Karui Enshrouding Crystal]"],
                        "reminderText": ["(Applies to [Mirage] targets)"]
                    },
                    {
                        "effect": 5301,
                        "stats": ["4% chance for Veiled Items found in your Maps to drop as Allflames instead"]
                    }
                ],
                "group": 1, "orbit": 1, "orbitIndex": 0,
                "out": ["200"], "in": ["29045"],
                "connections": [{ "to": "200", "orbit": 5, "orbitX": -100.5, "orbitY": 200.25 }]
            },
            "200": {
                "name": "Atlas Keystone",
                "isKeystone": true,
                "stats": ["Your Maps have [ContainsAbyss|Abysses]\nAnd no [Mirage]"],
                "reminderText": ["(Reminder with [SurpassChance|Surpassing Chance])\r\n"],
                "flavourText": ["Flavour line\r\n"],
                "group": 1, "orbit": 1, "orbitIndex": 1,
                "out": [], "in": ["100"]
            },
            "300": {
                "name": "Breach",
                "icon": "Art/2DArt/SkillIcons/passives/AtlasTrees/AtlasPassiveMasteryBreach.png",
                "isMastery": true,
                "stats": [],
                "group": 2, "orbit": 0, "orbitIndex": 0,
                "out": [], "in": []
            },
            "2017": {
                "name": "Cryptic Gateway",
                "isWormhole": true,
                "stats": ["Connects to Cryptic Gateway"],
                "group": 2, "orbit": 2, "orbitIndex": 0,
                "out": ["54197"], "in": ["29045"],
                "connections": [{ "to": "54197", "orbit": 0 }]
            },
            "54197": {
                "name": "Cryptic Gateway",
                "isWormhole": true,
                "stats": ["Connects to Cryptic Gateway"],
                "group": 2, "orbit": 2, "orbitIndex": 4,
                "out": ["400"], "in": ["2017"]
            },
            "400": {
                "name": "Small Node",
                "stats": [if ruthless { "2% increased Quantity" } else { "5% increased Quantity" }],
                "group": 2, "orbit": 2, "orbitIndex": 5,
                "out": [], "in": ["54197"]
            }
        }
    });
    if ruthless {
        value["ruthless"] = json!(true);
    }
    value
}

fn parse(value: Value) -> Result<SourceAtlasTree, String> {
    serde_json::from_value(value).map_err(|err| err.to_string())
}

#[test]
fn converts_atlas_graph_gateways_masteries_and_geometry() -> Result<(), String> {
    let standard = convert(
        "3_30",
        AtlasVariant::Standard,
        "3.30.0",
        parse(fixture_json(false))?,
    )?;

    assert_eq!(standard.variant, AtlasVariant::Standard);
    assert_eq!(standard.tree.game, Game::Poe1);
    assert_eq!(standard.tree.tree_version, "3_30");
    assert_eq!(standard.tree.upstream_commit, "3.30.0");
    assert_eq!(standard.tree.classes.len(), 0);
    assert_eq!(standard.start_node, 29045);
    assert_eq!(standard.points, 150);

    // Start node has ClassStart kind so TreeGraph and reachability handle it directly.
    let start = standard.tree.node(29045).ok_or("missing start node")?;
    assert_eq!(start.kind, NodeKind::ClassStart);
    assert_eq!(start.out_edges, [100, 2017]);

    // Gateways paired canonically and queryable.
    assert_eq!(
        standard.gateways,
        [AtlasGatewayPair {
            from: 2017,
            to: 54197,
        }]
    );
    assert!(standard.is_gateway(2017));
    assert_eq!(standard.gateway_partner(2017), Some(54197));
    assert_eq!(standard.gateway_partner(54197), Some(2017));
    assert!(!standard.is_gateway(100));

    // Decorative mastery marker: no stats, no links, Mastery kind.
    let mastery = standard.tree.node(300).ok_or("missing mastery")?;
    assert_eq!(mastery.kind, NodeKind::Mastery);
    assert_eq!(mastery.stats, [] as [String; 0]);
    assert_eq!(
        (mastery.out_edges.as_slice(), mastery.in_edges.as_slice()),
        (&[][..], &[][..])
    );
    assert!(standard.is_decorative_mastery(300));
    assert!(!standard.is_decorative_mastery(100));

    // Connections preserve both explicit arc center and straight-line orbit=0 override.
    assert_eq!(
        standard.connection(100, 200),
        Some(&AtlasConnection {
            from: 100,
            to: 200,
            orbit: 5,
            center: Some([-100.5, 200.25]),
        })
    );
    assert_eq!(
        standard.connection(54197, 2017),
        Some(&AtlasConnection {
            from: 2017,
            to: 54197,
            orbit: 0,
            center: None,
        })
    );

    // Group background offset preserved without touching character GroupBackground schema.
    assert_eq!(
        standard.group_background_offset(1),
        Some(GroupBackgroundOffset { x: 3.0, y: -14.0 })
    );
    assert_eq!(standard.group_background_offset(2), None);
    Ok(())
}

#[test]
fn cleans_atlas_markup_choices_and_distinguishes_variants() -> Result<(), String> {
    let standard = convert(
        "3_30",
        AtlasVariant::Standard,
        "3.30.0",
        parse(fixture_json(false))?,
    )?;
    let ruthless = convert(
        "3_30",
        AtlasVariant::Ruthless,
        "3.30.0",
        parse(fixture_json(true))?,
    )?;

    // Choice node: cleaned base stat, multiline variant stats, cleaned reminder text.
    let choice = standard.tree.node(100).ok_or("missing choice node")?;
    assert_eq!(choice.kind, NodeKind::Notable);
    assert_eq!(
        choice.stats,
        ["Mirage encounters in your Maps have +10% Surpassing Chance"]
    );
    assert_eq!(choice.variants.len(), 2);
    let first = choice.variant(55878).ok_or("missing choice 55878")?;
    assert_eq!(
        first.stats,
        [
            "Immortal Syndicate Members in your Maps have 25% chance to\ndrop a Karui Enshrouding Crystal"
        ]
    );
    assert_eq!(first.reminder_text, ["(Applies to Mirage targets)"]);
    let second = choice.variant(5301).ok_or("missing choice 5301")?;
    assert_eq!(second.reminder_text, [] as [String; 0]);
    assert_eq!(standard.choice_nodes().count(), 1);

    // Keystone markup cleaning and CRLF normalization.
    let keystone = standard.tree.node(200).ok_or("missing keystone")?;
    assert_eq!(keystone.kind, NodeKind::Keystone);
    assert_eq!(keystone.stats, ["Your Maps have Abysses\nAnd no Mirage"]);
    assert_eq!(
        keystone.reminder_text,
        ["(Reminder with Surpassing Chance)"]
    );
    assert_eq!(keystone.flavor_text, ["Flavour line"]);

    // Standard vs Ruthless differ in stats while keeping identical structure.
    assert_eq!(ruthless.variant, AtlasVariant::Ruthless);
    assert_eq!(
        standard.tree.node(400).map(|n| n.stats.as_slice()),
        Some(&["5% increased Quantity".to_owned()][..])
    );
    assert_eq!(
        ruthless.tree.node(400).map(|n| n.stats.as_slice()),
        Some(&["2% increased Quantity".to_owned()][..])
    );
    Ok(())
}

#[test]
fn rejects_mismatched_variant_and_malformed_atlas_inputs() -> Result<(), String> {
    // Ruthless JSON exported as Standard fails.
    assert!(
        convert(
            "3_30",
            AtlasVariant::Standard,
            "3.30.0",
            parse(fixture_json(true))?
        )
        .is_err()
    );
    // Standard JSON exported as Ruthless fails.
    assert!(
        convert(
            "3_30",
            AtlasVariant::Ruthless,
            "3.30.0",
            parse(fixture_json(false))?
        )
        .is_err()
    );

    // Choice node without variantEffects fails.
    let mut missing_effects = fixture_json(false);
    missing_effects["nodes"]["100"]["variantEffects"] = json!([]);
    assert!(
        convert(
            "3_30",
            AtlasVariant::Standard,
            "3.30.0",
            parse(missing_effects)?
        )
        .is_err()
    );

    // Unpaired gateway fails.
    let mut unpaired = fixture_json(false);
    unpaired["nodes"]["54197"]["isWormhole"] = json!(false);
    assert!(convert("3_30", AtlasVariant::Standard, "3.30.0", parse(unpaired)?).is_err());

    // Arc connection without orbitX/orbitY fails.
    let mut missing_center = fixture_json(false);
    missing_center["nodes"]["100"]["connections"] = json!([{ "to": "200", "orbit": 5 }]);
    assert!(
        convert(
            "3_30",
            AtlasVariant::Standard,
            "3.30.0",
            parse(missing_center)?
        )
        .is_err()
    );

    Ok(())
}
