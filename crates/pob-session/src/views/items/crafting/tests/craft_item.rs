use pob_core::Game;

use super::fixtures::{base, ring_base};
use crate::views::items::crafting::craft_item::{
    CraftRarity, base_types, bases_of_type, crafted_item_text, needs_text_edit,
};

fn ring() -> pob_build::BaseItemOption {
    base(
        "Steel Ring",
        "Ring",
        &[
            "Implicits: 1",
            "Adds (1-4) to (5-9) Physical Damage to Attacks",
        ],
    )
}

#[test]
fn lists_the_types_with_their_sub_types_and_the_bases_of_a_type_highest_level_first() {
    let opal = pob_build::BaseItemOption {
        req_level: 80,
        ..ring_base("Opal Ring")
    };
    let sword = base("Rusted Sword", "One Handed Sword", &[]);
    let charm = pob_build::BaseItemOption {
        sub_type: Some("Charm".to_owned()),
        ..base("Ursine Charm", "Jewel", &[])
    };
    let bases = [ring(), opal, sword, charm];
    assert_eq!(
        base_types(&bases),
        ["Jewel: Charm", "One Handed Sword", "Ring"]
    );
    let names: Vec<&str> = bases_of_type(&bases, "Ring", Game::Poe1)
        .iter()
        .map(|base| base.name.as_str())
        .collect();
    assert_eq!(names, ["Opal Ring", "Steel Ring"]);
}

#[test]
fn poe2_orders_bases_by_name_then_highest_level() {
    let level = |label: &str, req_level| pob_build::BaseItemOption {
        label: label.to_owned(),
        req_level,
        ..ring_base("Opal Ring")
    };
    let steel = pob_build::BaseItemOption {
        req_level: 80,
        ..ring_base("Steel Ring")
    };
    let bases = [
        steel,
        level("Opal Ring (Level 54)", 54),
        level("Opal Ring (Level 65)", 65),
    ];
    let order: Vec<_> = bases_of_type(&bases, "Ring", Game::Poe2)
        .iter()
        .map(|base| base.label.as_str())
        .collect();
    assert_eq!(
        order,
        ["Opal Ring (Level 65)", "Opal Ring (Level 54)", "Steel Ring"]
    );
}

#[test]
fn writes_a_named_crafted_rare_item_with_its_implicits() {
    assert_eq!(
        crafted_item_text(Game::Poe1, &ring(), CraftRarity::Rare, ""),
        "Rarity: RARE\nNew Item\nSteel Ring\nCrafted: true\nImplicits: 1\nAdds (1-4) to (5-9) \
         Physical Damage to Attacks"
    );
    let unique = crafted_item_text(Game::Poe1, &ring(), CraftRarity::Unique, " Doom Bite ");
    assert!(unique.contains("Rarity: UNIQUE\nDoom Bite\n"));
    assert!(!unique.contains("Crafted: true"));
    let normal = crafted_item_text(Game::Poe1, &ring(), CraftRarity::Normal, "");
    assert!(!normal.contains("Crafted: true"));
}

#[test]
fn writes_the_quality_line_of_the_base_and_gives_a_crafted_magic_item_no_name() {
    let sword = base(
        "Rusted Sword",
        "One Handed Sword",
        &["Quality: 20", "Implicits: 0"],
    );
    assert_eq!(
        crafted_item_text(Game::Poe1, &sword, CraftRarity::Magic, "Ignored"),
        "Rarity: MAGIC\nRusted Sword\nCrafted: true\nQuality: 20\nImplicits: 0"
    );
}

#[test]
fn makes_a_rare_flask_or_charm_magic_and_a_viscera_normal() {
    let flask = base("Divine Life Flask", "Flask", &[]);
    assert!(
        crafted_item_text(Game::Poe1, &flask, CraftRarity::Rare, "")
            .starts_with("Rarity: MAGIC\nDivine Life Flask")
    );
    let charm = pob_build::BaseItemOption {
        sub_type: Some("Charm".to_owned()),
        ..base("Ursine Charm", "Jewel", &[])
    };
    assert!(
        crafted_item_text(Game::Poe1, &charm, CraftRarity::Rare, "")
            .starts_with("Rarity: MAGIC\nUrsine Charm")
    );
    let viscera = base("Viscera Arm", "Viscera", &["Quality: 0"]);
    assert_eq!(
        crafted_item_text(Game::Poe1, &viscera, CraftRarity::Unique, ""),
        "Rarity: NORMAL\nViscera Arm\nQuality: 0"
    );
}

#[test]
fn follows_the_poe2_rules_for_charms_coins_and_transcendent_limbs() {
    let charm = base("Ruby Charm", "Charm", &["Quality: 0"]);
    assert_eq!(
        crafted_item_text(Game::Poe2, &charm, CraftRarity::Rare, ""),
        "Rarity: MAGIC\nRuby Charm\nCrafted: true\nQuality: 0"
    );
    let coin = base("Prospero's Coin", "Prospero's Coin", &[]);
    assert!(
        crafted_item_text(Game::Poe2, &coin, CraftRarity::Rare, "").starts_with("Rarity: MAGIC\n")
    );
    let limb = base("Arm", "Transcendent Limb", &[]);
    assert_eq!(
        crafted_item_text(Game::Poe2, &limb, CraftRarity::Unique, "Ignored"),
        "Rarity: NORMAL\nArm"
    );
    assert!(!needs_text_edit(Game::Poe2, &limb, CraftRarity::Unique));
    assert!(
        crafted_item_text(Game::Poe1, &charm, CraftRarity::Rare, "").starts_with("Rarity: RARE\n")
    );
}

#[test]
fn names_the_base_id_of_a_base_that_shares_its_name() {
    let shared = pob_build::BaseItemOption {
        base_id: Some("Rings/Steel2".to_owned()),
        shares_name: true,
        ..ring()
    };
    assert!(
        crafted_item_text(Game::Poe1, &shared, CraftRarity::Normal, "")
            .contains("Steel Ring\nBase Type Id: Rings/Steel2\n")
    );
}

#[test]
fn opens_the_text_of_a_new_unique_or_relic_for_an_edit() {
    let edits: Vec<bool> = CraftRarity::ALL
        .iter()
        .map(|rarity| needs_text_edit(Game::Poe1, &ring(), *rarity))
        .collect();
    assert_eq!(edits, [false, false, false, true, true]);
}
