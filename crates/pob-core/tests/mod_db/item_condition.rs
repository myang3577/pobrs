//! `ItemCondition`: tags that read the equipped items.

use pob_core::mod_db::{
    EvalConfig, ItemConditionTag, ItemInfo, ItemScope, Mod, ModDB, ModStore, ModTag, ModType,
};

use super::support::{close, sum_with, tagged};

fn ring(name: &str, lines: &[&str]) -> ItemInfo {
    ItemInfo {
        name: name.into(),
        item_type: "Ring".into(),
        rarity: "RARE".into(),
        explicit_lines: lines.iter().map(|l| (*l).to_owned()).collect(),
        ..ItemInfo::default()
    }
}

fn with_rings(tag: ItemConditionTag) -> ModDB<'static> {
    let mut db = tagged(ModTag::ItemCondition(tag));
    let mut one = ring("Ring A", &["+10 to Maximum Life"]);
    one.other_lines.push("+10% to Fire Resistance".into());
    one.other_lines.push("Has a Cold modifier".into());
    one.shaper = true;
    db.state.items.insert("Ring 1".into(), one);
    db.state
        .items
        .insert("Ring 2".into(), ring("Ring B", &["+5 to Mana"]));
    db
}

#[test]
fn item_condition_searches_modifier_lines() {
    let tag = |search: &str, slot: &str, neg| ItemConditionTag {
        item_slot: slot.into(),
        search_cond: Some(search.into()),
        neg,
        ..ItemConditionTag::default()
    };
    let cfg = EvalConfig::default();
    assert!(close(
        sum_with(&with_rings(tag("maximum life", "ring 1", false)), &cfg),
        10.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("maximum life", "Ring 2", false)), &cfg),
        0.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("maximum life", "Ring 2", true)), &cfg),
        10.0
    ));
    // Lines of other kinds count, but not with the `explicit ` prefix, and not as a modifier name.
    assert!(close(
        sum_with(&with_rings(tag("fire", "Ring 1", false)), &cfg),
        10.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("explicit fire", "Ring 1", false)), &cfg),
        0.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("fire", "Ring 1", true)), &cfg),
        0.0
    ));
    // A missing item fails, unless the tag is negated.
    assert!(close(
        sum_with(&with_rings(tag("life", "Amulet", false)), &cfg),
        0.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("life", "Amulet", true)), &cfg),
        10.0
    ));
}

#[test]
fn item_condition_excludes_non_life_body_armour_lines() {
    let body_tag = ItemConditionTag {
        item_slot: "Body Armour".into(),
        search_cond: Some("life".into()),
        neg: true,
        ..ItemConditionTag::default()
    };
    let make_db = |lines: &[&str]| {
        let mut db = ModDB::new();
        db.add_mod(
            Mod::number("Life", ModType::Inc, 15.0)
                .with_tag(ModTag::ItemCondition(body_tag.clone())),
        );
        db.state.items.insert(
            "Body Armour".into(),
            ItemInfo {
                name: "Servant of Decay".into(),
                item_type: "Body Armour".into(),
                explicit_lines: lines.iter().map(|s| (*s).to_owned()).collect(),
                ..ItemInfo::default()
            },
        );
        db
    };
    let cfg = EvalConfig::default();
    assert!(close(
        make_db(&[
            "6% of Damage from Hits is taken from Void Spawns' Life before you per Void Spawn"
        ])
        .sum(ModType::Inc, &["Life"], &cfg),
        15.0
    ));
    assert!(close(
        make_db(&["+80 to maximum Life"]).sum(ModType::Inc, &["Life"], &cfg),
        0.0
    ));
}

#[test]
fn item_condition_counts_keystones_as_body_armour_life_lines() {
    // "15% increased maximum Life if there are no Life Modifiers on Equipped Body Armour"
    let tag = ItemConditionTag {
        item_slot: "body armour".into(),
        search_cond: Some("life".into()),
        neg: true,
        ..ItemConditionTag::default()
    };
    let life_inc = |slot: &str, line: &str| {
        let mut db = tagged(ModTag::ItemCondition(ItemConditionTag {
            item_slot: slot.into(),
            ..tag.clone()
        }));
        let item = ItemInfo {
            explicit_lines: vec![line.to_owned()],
            ..ItemInfo::default()
        };
        db.state.items.insert(slot.into(), item);
        sum_with(&db, &EvalConfig::default())
    };
    // Upstream's `data.itemTagSpecial`: these lines count only on a body armour.
    let armour = "Body Armour";
    assert!(close(
        life_inc(armour, "You have Vaal Pact while all Socketed Gems are Red"),
        0.0
    ));
    assert!(close(life_inc(armour, "Cannot Leech"), 0.0));
    assert!(close(life_inc(armour, "Cannot Leech Mana"), 10.0));
    assert!(close(life_inc(armour, "+20 to Strength"), 10.0));
    assert!(close(life_inc("Helmet", "Vaal Pact"), 10.0));
    // Exclusions of the weapon slots.
    assert!(close(
        life_inc(
            "Weapon 2",
            "Socketed Gems Cost and Reserve Life instead of Mana"
        ),
        10.0
    ));
    assert!(close(life_inc("Weapon 1", "Allocates Life Leech"), 10.0));
}

#[test]
fn item_condition_flags_both_slots_and_cfg_item() {
    let shaper = ItemConditionTag {
        item_slot: "Ring 1".into(),
        shaper_cond: Some(true),
        ..ItemConditionTag::default()
    };
    let cfg = EvalConfig::default();
    assert!(close(sum_with(&with_rings(shaper), &cfg), 10.0));

    let both = ItemConditionTag {
        item_slot: "Ring".into(),
        scope: ItemScope::BothSlots,
        rarity_cond: Some("RARE".into()),
        ..ItemConditionTag::default()
    };
    assert!(close(sum_with(&with_rings(both.clone()), &cfg), 10.0));
    let named = ItemConditionTag {
        name_cond: Some("ring b".into()),
        ..both
    };
    // Ring A does not have that name.
    assert!(close(sum_with(&with_rings(named), &cfg), 0.0));

    let fallback = tagged(ModTag::ItemCondition(ItemConditionTag {
        item_slot: "Ring 1".into(),
        rarity_cond: Some("UNIQUE".into()),
        ..ItemConditionTag::default()
    }));
    let cfg = EvalConfig {
        item: Some(ItemInfo {
            rarity: "UNIQUE".into(),
            ..ItemInfo::default()
        }),
        ..EvalConfig::default()
    };
    assert!(close(sum_with(&fallback, &cfg), 10.0));
}

#[test]
fn item_condition_kalandras_touch_uses_the_other_slot() {
    let mut db = tagged(ModTag::ItemCondition(ItemConditionTag {
        item_slot: "Ring 1".into(),
        rarity_cond: Some("RARE".into()),
        ..ItemConditionTag::default()
    }));
    let mut touch = ring("Kalandra's Touch", &[]);
    touch.rarity = "UNIQUE".into();
    db.state.items.insert("Ring 1".into(), touch);
    db.state.items.insert("Ring 2".into(), ring("Ring B", &[]));
    assert!(close(sum_with(&db, &EvalConfig::default()), 10.0));
}
