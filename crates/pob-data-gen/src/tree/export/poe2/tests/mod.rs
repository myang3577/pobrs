//! Unit tests for the `PoE` 2 game-file passive tree exporter.

mod fixture;
mod passives;

use self::fixture::{build_synthetic_tree, encode_psg};
use super::psg::{PsgConnection, PsgGraph, PsgGroup, PsgPassive, parse_psg};
use crate::tree::{NodeKind, NodeOverlay, VariantRequirement};

#[test]
fn parses_psg_v3_with_signed_connection_orbits() -> Result<(), String> {
    let expected = PsgGraph {
        roots: vec![100],
        groups: vec![PsgGroup {
            x: 12.5,
            y: -4.25,
            passives: vec![PsgPassive {
                id: 100,
                orbit: 2,
                orbit_index: 5,
                connections: vec![
                    PsgConnection { id: 200, orbit: 0 },
                    PsgConnection { id: 201, orbit: -5 },
                ],
            }],
        }],
    };
    let bytes = encode_psg(3, &[100], &expected.groups);
    assert_eq!(parse_psg(&bytes)?, expected);
    Ok(())
}

#[test]
fn rejects_unsupported_psg_version() {
    let bytes = encode_psg(2, &[], &[]);
    assert!(
        parse_psg(&bytes)
            .err()
            .is_some_and(|err| err.contains("unsupported PSG version 2"))
    );
}

#[test]
fn exports_quest_switch_overrides_weapon_set_and_recipe_from_game_files() -> Result<(), String> {
    let tree = build_synthetic_tree()?;

    // Dangling edge 100 -> 9999 was dropped.
    assert_eq!(tree.node(100).ok_or("start")?.out_edges, [200]);

    // Both Shadow and Monk class-switch overrides are preserved (fixes upstream 1-row bug).
    let switchable = tree.node(200).ok_or("switchable")?;
    assert_eq!(switchable.options.len(), 2);
    assert_eq!(switchable.options["Shadow"].name, "Shadow Edge");
    assert_eq!(switchable.options["Shadow"].stats, ["+15 to maximum Life"]);
    assert_eq!(switchable.options["Monk"].name, "Monk Focus");
    assert_eq!(switchable.options["Monk"].stats, ["+25 to maximum Life"]);
    assert_eq!(switchable.recipe, ["Paranoia", "Greed"]);

    // Quest reward node gets quest_reward, free_allocate, UIImage icon, and Bonus overlay.
    let quest = tree.node(300).ok_or("quest")?;
    assert!(quest.quest_reward);
    assert!(quest.free_allocate);
    assert_eq!(quest.icon.as_deref(), Some("art/textures/bonusicon.dds"));
    assert_eq!(
        quest.node_overlay,
        Some(NodeOverlay {
            alloc: "art/textures/bonusactive.dds".to_owned(),
            path: "art/textures/bonuscan.dds".to_owned(),
            unalloc: "art/textures/bonusnormal.dds".to_owned(),
        })
    );

    // Ascendancy start takes ascendancy name ("Invoker").
    let asc_start = tree.node(400).ok_or("asc start")?;
    assert_eq!(asc_start.kind, NodeKind::AscendancyStart);
    assert_eq!(asc_start.name, "Invoker");

    // Lessons in War variants, blank preview node, and DuelistMultiChoice2 variant requirement.
    let lessons = tree.node(635).ok_or("lessons")?;
    assert_eq!(lessons.variants.len(), 1);
    assert_eq!(lessons.variants[0].effect_id, 501);
    assert_eq!(lessons.variant_index(501), Some(1));
    assert_eq!(lessons.connection_orbits.get(&403), Some(&-2));
    assert_eq!(
        tree.node(402).ok_or("preview")?.variant_requirement,
        Some(VariantRequirement {
            node_id: 635,
            effect_id: None
        })
    );
    let warband = tree.node(403).ok_or("warband")?;
    assert_eq!(
        warband.variant_requirement,
        Some(VariantRequirement {
            node_id: 635,
            effect_id: Some(501)
        })
    );
    assert_eq!(warband.connection_art.as_deref(), Some("CharacterPlanned"));

    // Weapon mastery flags and passive points granted.
    let mastery = tree.node(404).ok_or("mastery")?;
    assert!(mastery.apply_to_armour);
    assert!(mastery.only_weapon_set);
    assert!(mastery.hide_connection);
    assert!(mastery.free_allocate);
    assert_eq!(mastery.stats, ["Grants 1 Passive Skill Point"]);
    Ok(())
}
