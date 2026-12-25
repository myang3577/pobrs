//! Offline fixture tests for the `PoE` 2 trade query-mod generator.

use std::collections::BTreeMap;

use super::super::api::TradeSiteCategory;
use super::super::{QueryModEntry, poe2};
use super::{exported_mod, stat, test_base};
use crate::extract::data_files::runes::RuneTradeSlot;
use crate::extract::descriptions::poe2_lookups::Poe2Names;
use crate::extract::mods::ExportedMod;
use crate::extract::small::essence::{EssenceEntry, EssenceTable};
use crate::game_data::BaseItemDef;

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

/// Owned `PoE` 2 generator inputs that each test can change before it runs the generator.
struct Poe2Fixture {
    pools: BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
    bases: Vec<BaseItemDef>,
    essences: EssenceTable,
    rune_slots: BTreeMap<String, Vec<RuneTradeSlot>>,
    categories: Vec<TradeSiteCategory>,
    lookup_formats: BTreeMap<&'static str, &'static str>,
    names: Poe2Names,
}

impl Poe2Fixture {
    fn new() -> Result<Self, String> {
        let mut pools = poe2_pools();
        let item_pool = pools.entry("ModItem").or_default();
        for name in [
            "EssencePercentStrength1",
            "EssencePercentDexterity1",
            "EssencePercentIntelligence1",
        ] {
            item_pool.insert(
                name.to_owned(),
                exported_mod(Some("Suffix"), &[], &[], "Attribute", &[]),
            );
        }
        for name in [
            "ModCorrupted",
            "ModJewel",
            "ModFlask",
            "ModCharm",
            "ModBloodmarked",
        ] {
            pools.entry(name).or_default();
        }
        Ok(Self {
            pools,
            bases: vec![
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
            ],
            essences: BTreeMap::new(),
            rune_slots: BTreeMap::from([(
                "Iron Rune".to_owned(),
                vec![RuneTradeSlot {
                    slot: "armour".to_owned(),
                    has_lines: true,
                    trade_hashes: BTreeMap::from([(
                        4_220_027_924,
                        vec!["+14% to Cold Resistance".to_owned()],
                    )]),
                }],
            )]),
            categories: poe2_categories(),
            lookup_formats: BTreeMap::new(),
            names: Poe2Names::new(),
        })
    }

    fn generate(&self) -> Result<BTreeMap<String, BTreeMap<String, QueryModEntry>>, String> {
        poe2::generate_from_inputs(&poe2::Poe2Inputs {
            pools: &self.pools,
            bases: &self.bases,
            essences: &self.essences,
            rune_slots: &self.rune_slots,
            categories: &self.categories,
            lookup_formats: &self.lookup_formats,
            names: &self.names,
        })
    }
}

#[test]
fn matches_named_rolls_by_index_and_adds_affinity_jewel_mods() -> Result<(), String> {
    let mut fixture = Poe2Fixture::new()?;
    let mut modifier = exported_mod(
        Some("Suffix"),
        &["Legacy of (1-2)"],
        &[1.0],
        "Legacy",
        &[("belt", 1)],
    );
    modifier
        .trade_hashes
        .insert(123, vec!["Legacy of (1-2)".to_owned()]);
    fixture
        .pools
        .entry("ModBloodmarked")
        .or_default()
        .insert("Legacy".to_owned(), modifier);
    let explicit = &mut fixture.categories[0].entries;
    explicit.extend([
        stat("explicit.stat_123|10", "Legacy of Gold"),
        stat("explicit.stat_123|1", "Legacy of Amethyst"),
        stat(
            "explicit.stat_3850797892|1",
            "Grants Moderate Molten Affinity",
        ),
        stat("explicit.stat_3850797892|2", "Grants Unknown Affinity"),
    ]);
    fixture
        .lookup_formats
        .insert("Legacy of #", "mages_legacy_index");
    fixture.names.insert(
        "mages_legacy_index".to_owned(),
        BTreeMap::from([(1, "Amethyst".to_owned()), (2, "Ruby".to_owned())]),
    );
    fixture.names.insert(
        "moderate_affinity".to_owned(),
        BTreeMap::from([(1, "Moderate Molten Affinity".to_owned())]),
    );
    let groups = fixture.generate()?;
    assert_eq!(groups["Explicit"]["123|1"].trade_id, "explicit.stat_123|1");
    assert!(!groups["Explicit"].contains_key("123"));
    assert!(!groups["Explicit"].contains_key("123|2"));
    assert_eq!(
        groups["PaleSovereignsDemand"]["explicit.stat_3850797892|1"].ranges["AnyJewel"],
        [1.0, 1.0]
    );
    assert_eq!(groups["PaleSovereignsDemand"].len(), 1);
    Ok(())
}

#[test]
fn generates_poe2_query_mods_from_fixtures() -> Result<(), String> {
    let groups = Poe2Fixture::new()?.generate()?;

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

#[test]
fn rejects_missing_or_empty_poe2_trade_stat_categories() -> Result<(), String> {
    let mut fixture = Poe2Fixture::new()?;
    fixture.categories.retain(|category| category.id != "rune");
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("no \"rune\" category")));

    let mut fixture = Poe2Fixture::new()?;
    for category in &mut fixture.categories {
        if category.id == "enchant" {
            category.entries.clear();
        }
    }
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("\"enchant\" is empty")));
    Ok(())
}

#[test]
fn rejects_unknown_poe2_essence_mods_and_missing_pools() -> Result<(), String> {
    let mut fixture = Poe2Fixture::new()?;
    if let Some(pool) = fixture.pools.get_mut("ModItem") {
        pool.remove("EssencePercentDexterity1");
    }
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("'EssencePercentDexterity1'")));

    let mut fixture = Poe2Fixture::new()?;
    fixture.essences.insert(
        "Metadata/Items/Currency/CurrencyPerfectEssenceBody".to_owned(),
        EssenceEntry {
            name: "Perfect Essence of the Body".to_owned(),
            mods: BTreeMap::from([("Ring".to_owned(), "Renamed1".to_owned())]),
        },
    );
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("mod 'Renamed1' is not in ModItem")));

    let mut fixture = Poe2Fixture::new()?;
    fixture.pools.remove("ModCharm");
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("no ModCharm pool")));
    Ok(())
}

#[test]
fn a_rune_for_a_type_of_shield_has_the_categories_of_that_shield() -> Result<(), String> {
    let mut fixture = Poe2Fixture::new()?;
    for slot in fixture.rune_slots.values_mut().flatten() {
        "targe".clone_into(&mut slot.slot);
    }
    let groups = fixture.generate()?;
    let categories: Vec<&str> = groups["Rune"]["4220027924"]
        .ranges
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(categories, ["Shield", "Targe"]);
    Ok(())
}
