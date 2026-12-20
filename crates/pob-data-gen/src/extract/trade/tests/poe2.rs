//! Offline fixture tests for the `PoE` 2 trade query-mod generator.

use std::collections::BTreeMap;

use super::super::api::TradeSiteCategory;
use super::super::poe2;
use super::{exported_mod, stat, test_base};
use crate::extract::data_files::runes::RuneTradeSlot;
use crate::extract::mods::ExportedMod;

fn poe2_pools() -> BTreeMap<&'static str, BTreeMap<String, ExportedMod>> {
    let mut reduced_mod = exported_mod(
        Some("Suffix"),
        &["(14-22)% reduced Movement Speed Penalty while Readied"],
        &[10.0],
        "Penalty",
        &[("sword", 1)],
    );
    reduced_mod.trade_hashes.insert(
        227_374_493,
        vec!["(14-22)% reduced Movement Speed Penalty while Readied".to_owned()],
    );
    let mut ring_imp = exported_mod(None, &["+20% to Maximum Quality"], &[20.0], "MaxQual", &[]);
    ring_imp
        .trade_hashes
        .insert(2_039_822_488, vec!["+20% to Maximum Quality".to_owned()]);
    let mut bow_imp = exported_mod(
        None,
        &["+20% to Maximum Quality", "50% reduced Projectile Range"],
        &[20.0, 21.0],
        "BowMaxQual",
        &[],
    );
    bow_imp
        .trade_hashes
        .insert(2_039_822_488, vec!["+20% to Maximum Quality".to_owned()]);
    bow_imp.trade_hashes.insert(
        3_398_402_065,
        vec!["50% reduced Projectile Range".to_owned()],
    );
    BTreeMap::from([
        (
            "ModVeiled",
            BTreeMap::from([("UlamanSword".to_owned(), reduced_mod)]),
        ),
        (
            "ModItemExclusive",
            BTreeMap::from([
                ("BowImplicitMaxQual".to_owned(), bow_imp),
                ("RingImplicitMaxQual".to_owned(), ring_imp),
            ]),
        ),
    ])
}

fn poe2_categories() -> Vec<TradeSiteCategory> {
    vec![
        TradeSiteCategory {
            id: "explicit".to_owned(),
            entries: vec![stat(
                "explicit.stat_227374493",
                "#% increased Movement Speed Penalty while Readied",
            )],
        },
        TradeSiteCategory {
            id: "implicit".to_owned(),
            entries: vec![
                stat("implicit.stat_2039822488", "+#% to Maximum Quality"),
                stat("implicit.stat_3398402065", "#% increased Projectile Range"),
            ],
        },
        TradeSiteCategory {
            id: "enchant".to_owned(),
            entries: vec![stat("enchant.stat_2954116742|999", "Allocates Beef")],
        },
        TradeSiteCategory {
            id: "rune".to_owned(),
            entries: vec![stat("rune.stat_4220027924", "#% to Cold Resistance")],
        },
    ]
}

#[test]
fn generates_poe2_query_mods_from_fixtures() -> Result<(), String> {
    let bases = vec![
        test_base(
            "Ring1",
            "Breach Ring",
            "Ring",
            None,
            &["ring"],
            Some("+20% to Maximum Quality"),
        )?,
        test_base(
            "Sword1",
            "Great Sword",
            "Two Hand Sword",
            None,
            &["sword"],
            None,
        )?,
    ];
    let pools = poe2_pools();
    let categories = poe2_categories();
    let rune_slots = BTreeMap::from([(
        "Iron Rune".to_owned(),
        vec![RuneTradeSlot {
            slot: "armour".to_owned(),
            has_lines: true,
            trade_hashes: BTreeMap::from([(
                4_220_027_924,
                vec!["+14% to Cold Resistance".to_owned()],
            )]),
        }],
    )]);

    let groups = poe2::generate_from_inputs(&poe2::Poe2Inputs {
        pools: &pools,
        bases: &bases,
        essences: &BTreeMap::new(),
        rune_slots: &rune_slots,
        categories: &categories,
    });

    let penalty = &groups["Explicit"]["227374493"];
    assert!(penalty.invert_on_negative);
    assert_eq!(penalty.ranges["2HSword"], [-22.0, -14.0]);
    assert!(groups["Implicit"].contains_key("2039822488"));
    assert!(!groups["Implicit"].contains_key("3398402065"));
    assert_eq!(groups["AllocatesXEnchant"]["999"].text, "Allocates Beef");
    let cold_rune = &groups["Rune"]["4220027924"];
    assert!(cold_rune.use_positive_sign);
    assert_eq!(cold_rune.ranges["Chest"], [14.0, 14.0]);
    Ok(())
}
