//! Unit tests for the `PoE` 2 game-file passive tree exporter.

mod fixture;
mod passives;

use self::fixture::build_synthetic_tree;
use crate::tree::{AscendancyFlavour, NodeKind, NodeOverlay, VariantRequirement};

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
    assert!(!quest.quest_flag);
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

    // The Assassin of the fixture has no flavour text.
    let flavours: Vec<_> = tree
        .classes
        .iter()
        .flat_map(|class| &class.ascendancies)
        .map(|asc| (asc.name.as_str(), asc.flavour.clone()))
        .collect();
    let invoker = AscendancyFlavour {
        text: "Seek the storm.\nBe the storm.".to_owned(),
        color: [206, 205, 255],
        x: -50,
        y: -600,
        width: 1000,
    };
    assert!(flavours.contains(&("Invoker", Some(invoker))));
    assert!(flavours.contains(&("Assassin", None)));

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
    assert!(mastery.quest_flag);
    assert!(mastery.hide_connection);
    assert!(mastery.free_allocate);
    assert_eq!(mastery.stats, ["Grants 1 Passive Skill Point"]);
    Ok(())
}
