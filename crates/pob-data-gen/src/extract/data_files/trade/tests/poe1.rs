//! Offline fixture tests for the `PoE` 1 trade query-mod generator and `PearlOfTsoatha` group.

use std::collections::BTreeMap;

use pob_core::Game;

use super::super::api::TradeSiteCategory;
use super::super::{QueryModEntry, TradeExport, poe1, serialize_trade_export};
use super::{exported_mod, stat, test_base};
use crate::extract::bases::BaseModIds;
use crate::extract::data_files::master_mods::MasterMod;
use crate::extract::mods::ExportedMod;
use crate::extract::small::essence::{EssenceEntry, EssenceTable};
use crate::game_data::BaseItemDef;
use crate::rule_tables::DropOnly;
use crate::stat_descriptions::{
    StatDescription, StatDescriptionScope, StatDescriptionVariant, StatDescriptions, StatLimit,
    StatTransform,
};

fn poe1_pools() -> BTreeMap<&'static str, BTreeMap<String, ExportedMod>> {
    BTreeMap::from([
        (
            "ModExplicit",
            BTreeMap::from([
                (
                    "Life1".to_owned(),
                    exported_mod(
                        Some("Prefix"),
                        &["+(20-30) to maximum Life"],
                        &[100.0],
                        "IncreasedLife",
                        &[("ring", 1000)],
                    ),
                ),
                (
                    "ReducedAttr1".to_owned(),
                    exported_mod(
                        Some("Suffix"),
                        &["(10-20)% reduced Attribute Requirements"],
                        &[200.0],
                        "ReducedAttributeRequirements",
                        &[("shield", 1000)],
                    ),
                ),
                (
                    "LocalBlock1".to_owned(),
                    exported_mod(
                        Some("Prefix"),
                        &["+(3-5)% Chance to Block"],
                        &[300.0],
                        "LocalBlockPercent",
                        &[("shield", 1000)],
                    ),
                ),
                (
                    "AddCurse1".to_owned(),
                    exported_mod(
                        Some("Prefix"),
                        &["You can apply an additional Curse"],
                        &[400.0],
                        "AdditionalCurse",
                        &[("ring", 1000)],
                    ),
                ),
                (
                    "EssenceLife".to_owned(),
                    exported_mod(
                        Some("Prefix"),
                        &["+(50-60) to maximum Life"],
                        &[100.0],
                        "IncreasedLife",
                        &[("default", 0)],
                    ),
                ),
            ]),
        ),
        (
            "ModItemExclusive",
            BTreeMap::from([(
                "ImplicitLife1".to_owned(),
                exported_mod(
                    None,
                    &["+(20-30) to maximum Life"],
                    &[100.0],
                    "IncreasedLife",
                    &[],
                ),
            )]),
        ),
    ])
}

fn poe1_categories() -> Vec<TradeSiteCategory> {
    vec![
        TradeSiteCategory {
            id: "explicit".to_owned(),
            entries: vec![
                stat("explicit.stat_1", "+# to maximum Life"),
                stat("explicit.stat_2", "#% increased Attribute Requirements"),
                stat("explicit.stat_3", "+#% Chance to Block (Shields)"),
                stat("explicit.stat_4", "You can apply # additional Curses"),
            ],
        },
        TradeSiteCategory {
            id: "implicit".to_owned(),
            entries: vec![stat("implicit.stat_1", "+# to maximum Life")],
        },
        TradeSiteCategory {
            id: "enchant".to_owned(),
            entries: vec![stat("enchant.stat_1", "#% increased Damage")],
        },
    ]
}

fn pearl_variant(slot_limit: StatLimit, text: &str) -> StatDescriptionVariant {
    StatDescriptionVariant {
        limits: vec![
            slot_limit,
            StatLimit::Range(None, None),
            StatLimit::Range(None, None),
        ],
        text: text.to_owned(),
        transforms: vec![
            StatTransform {
                name: "pelagic_pearl_slot".to_owned(),
                stat: 0,
            },
            StatTransform {
                name: "display_indexable_non_active_support".to_owned(),
                stat: 1,
            },
        ],
        gem_quality: false,
        reminder_ids: Vec::new(),
    }
}

fn pearl_fixture_stat_descriptions() -> StatDescriptions {
    let desc = StatDescription {
        stats: vec![
            "local_pearl_random_support_gem_2_slot_index".to_owned(),
            "local_pearl_random_support_gem_2_index".to_owned(),
            "local_pearl_random_support_gem_2_level".to_owned(),
        ],
        variants: vec![
            pearl_variant(
                StatLimit::Range(Some(4.0), Some(4.0)),
                "Skills granted by your {0} are Supported by level {2} {1}",
            ),
            pearl_variant(
                StatLimit::Range(None, None),
                "Skills Socketed in your {0} are Supported by level {2} {1}",
            ),
        ],
    };
    let scope = StatDescriptionScope {
        parent: None,
        descriptions: vec![desc],
        stat_index: BTreeMap::from([
            ("local_pearl_random_support_gem_2_slot_index".to_owned(), 0),
            ("local_pearl_random_support_gem_2_index".to_owned(), 0),
            ("local_pearl_random_support_gem_2_level".to_owned(), 0),
        ]),
    };
    StatDescriptions {
        scopes: BTreeMap::from([("stat_descriptions".to_owned(), scope)]),
        value_names: BTreeMap::from([
            (
                "pelagic_pearl_slot".to_owned(),
                vec![
                    "Helmet".to_owned(),
                    "Body Armour".to_owned(),
                    "Gloves".to_owned(),
                    "Ring".to_owned(),
                ],
            ),
            (
                "display_indexable_non_active_support".to_owned(),
                vec!["Pierce".to_owned(), "Brutality".to_owned()],
            ),
        ]),
        reminder_texts: BTreeMap::new(),
    }
}

/// Owned `PoE` 1 generator inputs that each test can change before it runs the generator.
struct Poe1Fixture {
    pools: BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
    bases: Vec<BaseItemDef>,
    base_mod_ids: BTreeMap<String, BaseModIds>,
    essences: EssenceTable,
    drop_only: DropOnly,
    master_mods: Vec<MasterMod>,
    stat_descriptions: StatDescriptions,
    categories: Vec<TradeSiteCategory>,
}

impl Poe1Fixture {
    fn new() -> Result<Self, String> {
        let mut pools = poe1_pools();
        for name in [
            "ModCorrupted",
            "ModDelve",
            "ModSynthesis",
            "ModScourge",
            "ModEldritch",
            "ModMercenary",
            "ModJewel",
            "ModJewelAbyss",
            "ModFlask",
            "ModVeiled",
            "ModJewelCluster",
            "Uniques/Special/WatchersEye",
        ] {
            pools.entry(name).or_default();
        }
        let mut bases = vec![
            test_base("Ring1", "Coral Ring", "Ring", None, &["ring"], None)?,
            test_base(
                "Shield1",
                "Tower Shield",
                "Shield",
                Some("Armour"),
                &["shield"],
                None,
            )?,
        ];
        // Upstream needs a visible base for every trade category type.
        for &(_, type_names) in poe1::TRADE_CATEGORY_NAMES {
            for type_name in type_names {
                let (item_type, sub_type) = type_name
                    .split_once(": ")
                    .map_or((*type_name, None), |(ty, sub)| (ty, Some(sub)));
                bases.push(test_base(
                    type_name,
                    type_name,
                    item_type,
                    sub_type,
                    &[],
                    None,
                )?);
            }
        }
        Ok(Self {
            pools,
            bases,
            base_mod_ids: BTreeMap::from([(
                "Coral Ring".to_owned(),
                BaseModIds {
                    implicit_ids: vec!["ImplicitLife1".to_owned()],
                    enchant_ids: Vec::new(),
                },
            )]),
            essences: BTreeMap::from([(
                "EssenceGreed".to_owned(),
                EssenceEntry {
                    name: "Essence of Greed".to_owned(),
                    mods: BTreeMap::from([("Ring".to_owned(), "EssenceLife".to_owned())]),
                },
            )]),
            drop_only: DropOnly {
                delve: BTreeMap::new(),
                incursion: BTreeMap::from([("AddCurse1".to_owned(), vec!["Ring".to_owned()])]),
            },
            master_mods: vec![MasterMod::for_test(
                Some("Prefix"),
                vec!["+(70-80) to maximum Life".to_owned()],
                vec![100.0],
                "IncreasedLife".to_owned(),
                BTreeMap::from([("Ring", true)]),
            )],
            stat_descriptions: pearl_fixture_stat_descriptions(),
            categories: poe1_categories(),
        })
    }

    fn generate(&self) -> Result<BTreeMap<String, BTreeMap<String, QueryModEntry>>, String> {
        poe1::generate_from_inputs(&poe1::Poe1Inputs {
            pools: &self.pools,
            bases: &self.bases,
            base_mod_ids: &self.base_mod_ids,
            essences: &self.essences,
            drop_only: &self.drop_only,
            master_mods: &self.master_mods,
            stat_descriptions: &self.stat_descriptions,
            categories: &self.categories,
        })
    }
}

#[test]
fn generates_poe1_query_mods_and_pearl_group_from_fixtures() -> Result<(), String> {
    let groups = Poe1Fixture::new()?.generate()?;

    assert_eq!(
        groups["Explicit"]["100_IncreasedLife"].ranges["Ring"],
        [20.0, 80.0]
    );
    let attr = &groups["Explicit"]["200_ReducedAttributeRequirements"];
    assert_eq!(attr.inverse_key.as_deref(), Some("reduced"));
    assert_eq!(attr.ranges["Shield"], [-20.0, -10.0]);
    assert_eq!(
        groups["Explicit"]["300_LocalBlockPercent"]
            .override_line
            .as_deref(),
        Some("+#% Chance to Block")
    );
    let curse = &groups["Explicit"]["400_AdditionalCurse"];
    assert_eq!(
        curse.override_singular.as_deref(),
        Some("You can apply an additional Curse")
    );
    assert_eq!(curse.ranges["Ring"], [1.0, 1.0]);
    assert_eq!(
        groups["Implicit"]["100_IncreasedLife"].ranges["Ring"],
        [20.0, 30.0]
    );
    assert_eq!(groups["PearlOfTsoatha"].len(), 8);
    assert_eq!(
        groups["PearlOfTsoatha"]["1_001"].text,
        "Skills Socketed in your Helmet are Supported by level 20 Pierce"
    );
    assert_eq!(
        groups["PearlOfTsoatha"]["4_002"].text,
        "Skills granted by your Ring are Supported by level 20 Brutality"
    );

    let encoded = serialize_trade_export(&TradeExport {
        game: Game::Poe1,
        upstream_commit: "deadbeef".to_owned(),
        query_mods: groups,
        pseudo_stats: vec![stat("pseudo.total_life", "+# total Life")],
        stats: Vec::new(),
        wordings: Vec::new(),
        currency_names: BTreeMap::from([("Chaos".to_owned(), "Chaos Orb".to_owned())]),
    })?;
    assert!(encoded.contains("\"Ring\":[20,80]"));
    assert!(!encoded.contains("20.0"));
    Ok(())
}

#[test]
fn rejects_missing_or_empty_poe1_trade_stat_categories() -> Result<(), String> {
    let mut fixture = Poe1Fixture::new()?;
    fixture
        .categories
        .retain(|category| category.id != "enchant");
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("\"enchant\"")));

    let mut fixture = Poe1Fixture::new()?;
    for category in &mut fixture.categories {
        if category.id == "implicit" {
            category.entries.clear();
        }
    }
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("\"implicit\" is empty")));
    Ok(())
}

#[test]
fn rejects_unknown_poe1_essence_and_drop_only_mods() -> Result<(), String> {
    let mut fixture = Poe1Fixture::new()?;
    fixture
        .drop_only
        .delve
        .insert("Renamed1".to_owned(), vec!["Ring".to_owned()]);
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("drop-only mod 'Renamed1'")));

    let mut fixture = Poe1Fixture::new()?;
    if let Some(essence) = fixture.essences.get_mut("EssenceGreed") {
        essence
            .mods
            .insert("Amulet".to_owned(), "Renamed2".to_owned());
    }
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("mod 'Renamed2'")));
    Ok(())
}

#[test]
fn rejects_missing_poe1_mod_pools_and_category_bases() -> Result<(), String> {
    let mut fixture = Poe1Fixture::new()?;
    fixture.pools.remove("ModJewelAbyss");
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("no ModJewelAbyss pool")));

    let mut fixture = Poe1Fixture::new()?;
    fixture.bases.retain(|base| base.item_type != "Fishing Rod");
    let err = fixture.generate().err();
    assert!(err.is_some_and(|e| e.contains("type 'Fishing Rod' has no visible base")));
    Ok(())
}
