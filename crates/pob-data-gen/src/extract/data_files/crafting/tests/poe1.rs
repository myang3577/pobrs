use pob_core::Game;
use pob_game_files::Value;

use super::super::client::Items;
use super::super::{bench, currencies, delve, essences, harvest};
use super::fixture::{Row, ints, key, keys, text, with_client};
use crate::crafting::{EssenceUse, FossilEffect, HarvestAction, HarvestDef};

const CLASSES: [&[(&str, &str)]; 4] = [
    &[("Id", "Dagger"), ("Name", "Daggers")],
    &[("Id", "Rune Dagger"), ("Name", "Rune Daggers")],
    &[("Id", "Ring"), ("Name", "Rings")],
    &[("Id", "UtilityFlask"), ("Name", "Utility Flasks")],
];

/// `ItemClasses` rows. Both dagger classes have the category in row 0.
fn classes() -> Vec<Vec<(&'static str, Value)>> {
    CLASSES
        .iter()
        .enumerate()
        .map(|(index, cells)| {
            let mut row: Vec<_> = cells
                .iter()
                .map(|&(name, cell)| (name, text(cell)))
                .collect();
            if index < 2 {
                row.push(("ItemClassCategory", key(0)));
            }
            row
        })
        .collect()
}

fn rows<'a>(rows: &'a [Vec<(&'a str, Value)>]) -> Vec<Row<'a>> {
    rows.iter().map(Vec::as_slice).collect()
}

/// `Id` cells, or `Id` and `Name` cells, of a table.
fn named<'a>(names: &[(&str, &str)]) -> Vec<Vec<(&'a str, Value)>> {
    names
        .iter()
        .map(|(id, name)| vec![("Id", text(id)), ("Name", text(name))])
        .collect()
}

fn with_ids<'a>(ids: &[&str]) -> Vec<Vec<(&'a str, Value)>> {
    ids.iter().map(|id| vec![("Id", text(id))]).collect()
}

/// `CurrencyExchange` rows that trade the base items `traded`.
fn exchange<'a>(traded: &[usize]) -> Vec<Vec<(&'a str, Value)>> {
    traded
        .iter()
        .map(|&base| {
            vec![
                ("BaseItemType", key(base)),
                ("EnabledInLeague", Value::Bool(true)),
            ]
        })
        .collect()
}

#[test]
fn essences_use_the_column_of_the_class_or_of_its_category() -> Result<(), String> {
    let bases = named(&[
        ("Essence1", "Whispering"),
        ("Essence5", "Screaming"),
        ("R", "Remnant"),
    ]);
    let essence = |base, level, ring| {
        vec![
            ("BaseItemType", key(base)),
            ("ItemLevelRestriction", Value::Int(level)),
            ("DaggerMod", key(0)),
            ("RingMod", key(ring)),
        ]
    };
    let currency = |base, action| vec![("BaseItemType", key(base)), ("Action", text(action))];
    let extracted = with_client(
        Game::Poe1,
        "crafting-essences-poe1",
        &[
            ("BaseItemTypes", &rows(&bases)),
            ("ItemClasses", &rows(&classes())),
            ("ItemClassCategories", &rows(&with_ids(&["Dagger"]))),
            ("CurrencyExchange", &rows(&exchange(&[0, 1]))),
            ("Mods", &rows(&with_ids(&["ColdDamage", "ColdResist"]))),
            (
                "CurrencyItems",
                &rows(&[
                    currency(0, "use_essence"),
                    currency(1, "use_high_essence"),
                    currency(2, "corrupt_monolith"),
                ]),
            ),
            (
                "Essences",
                &rows(&[essence(0, 35, 1), essence(1, 0, 0), essence(2, 0, 1)]),
            ),
        ],
        |client| essences::extract(client, &Items::load(client)?),
    )?;

    assert_eq!(extracted.len(), 2);
    assert_eq!(extracted[0].usage, EssenceUse::UpgradeNormal);
    assert_eq!(extracted[0].max_mod_level, Some(35));
    let outcomes: Vec<_> = extracted[0]
        .outcomes
        .iter()
        .map(|outcome| (outcome.item_classes.join(","), outcome.mods[0].0.as_str()))
        .collect();
    assert_eq!(
        outcomes,
        [
            ("Daggers,Rune Daggers".to_owned(), "ColdDamage"),
            ("Rings".to_owned(), "ColdResist"),
        ]
    );
    assert_eq!(extracted[1].usage, EssenceUse::UpgradeNormalOrReforgeRare);
    assert_eq!(extracted[1].max_mod_level, None);
    assert_eq!(extracted[1].outcomes.len(), 1);
    Ok(())
}

#[test]
fn fossils_join_both_weight_lists_and_skip_unnamed_outcomes() -> Result<(), String> {
    let fossils = with_client(
        Game::Poe1,
        "crafting-fossils",
        &[
            (
                "BaseItemTypes",
                &rows(&named(&[("Fire", "Scorched Fossil"), ("Outcome", "")])),
            ),
            ("ItemClasses", &[]),
            ("CurrencyExchange", &rows(&exchange(&[0, 1]))),
            ("Mods", &rows(&with_ids(&["GemLevel"]))),
            ("Tags", &rows(&with_ids(&["fire", "cold", "weapon"]))),
            ("DelveCraftingTags", &[&[("TagsKey", key(2))]]),
            (
                "DelveCraftingModifierDescriptions",
                &[&[(
                    "Description",
                    text("More Fire modifiers\r\nNo Cold modifiers"),
                )]],
            ),
            (
                "DelveCraftingModifiers",
                &[
                    &[
                        ("BaseItemType", key(0)),
                        ("AddedMods", keys(&[0])),
                        ("Weight_Tags", keys(&[0])),
                        ("Weight_Values", ints(&[1000])),
                        ("NegativeWeight_Tags", keys(&[1])),
                        ("NegativeWeight_Values", ints(&[0])),
                        ("AllowedDelveCraftingTags", keys(&[0])),
                        ("DelveCraftingModifierDescriptions", keys(&[0])),
                        ("FracturesItem", Value::Bool(true)),
                    ],
                    &[("BaseItemType", key(1))],
                ],
            ),
        ],
        |client| delve::fossils(client, &Items::load(client)?),
    )?;
    assert_eq!(fossils.len(), 1);
    let fossil = &fossils[0];
    assert_eq!(
        fossil.descriptions,
        ["More Fire modifiers", "No Cold modifiers"]
    );
    assert_eq!(fossil.added_mods, ["GemLevel"]);
    assert_eq!(
        fossil.tag_weights,
        [("fire".to_owned(), 1000), ("cold".to_owned(), 0)]
    );
    assert_eq!(fossil.allowed_tags, ["weapon"]);
    assert_eq!(fossil.effects, [FossilEffect::Fractures]);
    Ok(())
}

#[test]
fn resonators_take_the_socket_count_from_their_id() -> Result<(), String> {
    let currency = |base, action| vec![("BaseItemType", key(base)), ("Action", text(action))];
    let resonators = with_client(
        Game::Poe1,
        "crafting-resonators",
        &[
            (
                "BaseItemTypes",
                &rows(&with_ids(&["Upgrade1", "Reroll3", "Reroll4"])),
            ),
            ("ItemClasses", &[]),
            ("CurrencyExchange", &rows(&exchange(&[0, 1]))),
            (
                "CurrencyItems",
                &rows(&[
                    currency(0, "delve_currency_upgrade"),
                    currency(1, "delve_currency_reroll"),
                    currency(2, "delve_currency_reroll"),
                ]),
            ),
        ],
        |client| delve::resonators(client, &Items::load(client)?),
    )?;
    let sockets: Vec<_> = resonators
        .iter()
        .map(|resonator| (resonator.sockets, resonator.reforges_rare))
        .collect();
    assert_eq!(sockets, [(1, false), (3, true)]);
    Ok(())
}

fn harvest_crafts(tag: &str, options: &[Row<'_>]) -> Result<Vec<HarvestDef>, String> {
    let bases = with_ids(&[
        "Red",
        "Yellow",
        "Metadata/Items/Currency/HarvestSeedFaridun",
    ]);
    with_client(
        Game::Poe1,
        tag,
        &[
            ("BaseItemTypes", &rows(&bases)),
            ("ItemClasses", &[]),
            ("CurrencyExchange", &[]),
            (
                "HarvestCraftFilters",
                &[&[("BaseItem", key(0))], &[("BaseItem", key(1))]],
            ),
            ("HarvestCraftOptions", options),
        ],
        |client| harvest::extract(client, &Items::load(client)?),
    )
}

#[test]
fn harvest_crafts_parse_their_command() -> Result<(), String> {
    let craft =
        |command, parameters| vec![("Command", text(command)), ("Parameters", text(parameters))];
    let mut elemental = craft("reroll_with_mod", "elemental ON rare");
    elemental.push(("LifeforceTypes", ints(&[2, 5])));
    elemental.push(("LifeforceCosts", ints(&[200, 1])));
    let crafts = harvest_crafts(
        "crafting-harvest",
        &rows(&[
            elemental,
            craft("reroll_with_current_tags_affinity_multiplier", "-90"),
            craft("remove_type_and_add_type_mod", "ANY FOR fire noinfluence"),
            craft(
                "convert_mod",
                "ColdResistance MaximumColdResist CONVERT cold fire",
            ),
            craft("add_enchant_to_class", "Body_Armour ENCHANTS Some"),
        ]),
    )?;
    assert_eq!(
        crafts[0].cost,
        [
            ("Yellow".to_owned(), 200),
            ("Metadata/Items/Currency/HarvestSeedFaridun".to_owned(), 1)
        ]
    );
    let actions: Vec<_> = crafts.into_iter().map(|craft| craft.action).collect();
    assert_eq!(
        actions,
        [
            HarvestAction::ReforgeWithTag {
                tag: "elemental".to_owned()
            },
            HarvestAction::ReforgeTagAffinity { added_percent: -90 },
            HarvestAction::ReplaceWithTag {
                tag: "fire".to_owned()
            },
            HarvestAction::ConvertTag {
                groups: vec!["ColdResistance".to_owned(), "MaximumColdResist".to_owned()],
                from: "cold".to_owned(),
                to: "fire".to_owned(),
            },
        ]
    );
    Ok(())
}

#[test]
fn an_unknown_harvest_command_fails() {
    let result = harvest_crafts(
        "crafting-harvest-unknown",
        &[&[("Id", text("New")), ("Command", text("split_item"))]],
    );
    assert!(result.is_err_and(|err| err.contains("New") && err.contains("split_item")));
}

#[test]
fn bench_options_join_class_lists_and_number_the_bundle_affixes() -> Result<(), String> {
    let option = |modifier, class| {
        vec![
            ("Mod", key(modifier)),
            ("ItemClasses", keys(&[class])),
            ("ItemCategories", keys(&[0])),
            ("Cost_BaseItemTypes", keys(&[0])),
            ("CostValue", ints(&[4])),
        ]
    };
    let mut disabled = option(0, 2);
    disabled.push(("IsDisabled", Value::Bool(true)));
    let flask = vec![("Mod", key(0)), ("ItemClasses", keys(&[3]))];
    let options = with_client(
        Game::Poe1,
        "crafting-bench",
        &[
            ("BaseItemTypes", &rows(&with_ids(&["Chaos"]))),
            ("ItemClasses", &rows(&classes())),
            ("CurrencyExchange", &[]),
            (
                "CraftingItemClassCategories",
                &[&[("ItemClasses", keys(&[0, 1]))]],
            ),
            ("Mods", &rows(&with_ids(&["Life", "Mana"]))),
            (
                "CraftingBenchOptions",
                &rows(&[
                    disabled,
                    vec![("Links", Value::Int(6))],
                    flask,
                    option(1, 2),
                ]),
            ),
        ],
        |client| bench::extract(client, &Items::load(client)?),
    )?;
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].mod_id, "Mana");
    assert_eq!(options[0].affix_id, "master_2");
    assert_eq!(
        options[0].item_classes,
        ["Daggers", "Rings", "Rune Daggers"]
    );
    assert_eq!(options[0].cost, [("Chaos".to_owned(), 4)]);
    Ok(())
}

#[test]
fn a_missing_currency_action_fails() {
    let result = with_client(
        Game::Poe1,
        "crafting-currencies-poe1",
        &[
            ("BaseItemTypes", &rows(&with_ids(&["Chaos"]))),
            ("ItemClasses", &[]),
            ("CurrencyExchange", &rows(&exchange(&[0]))),
            (
                "CurrencyItems",
                &[&[("BaseItemType", key(0)), ("Action", text("reroll"))]],
            ),
        ],
        |client| currencies::extract(client, &Items::load(client)?),
    );
    assert!(result.is_err_and(|err| err.contains("no currency item has the action")));
}
