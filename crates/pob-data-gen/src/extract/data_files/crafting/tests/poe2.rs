use std::collections::BTreeSet;

use pob_core::Game;
use pob_game_files::Value;

use super::super::client::Items;
use super::super::modifiers::{Modifiers, rarity_limits};
use super::super::{currencies, desecration, essences};
use super::fixture::{Row, ints, key, keys, text, with_client};
use crate::crafting::{EssenceUse, ModLimits};

const UPGRADE: &str = "Upgrades a [ItemRarity|Magic] item to a [ItemRarity|Rare] item, adding a \
                       guaranteed modifier";
const REPLACE: &str = "Removes a random modifier and augments a [ItemRarity|Rare] item with a new \
                       guaranteed modifier";

#[test]
fn essences_read_the_outcomes_before_the_display_modifier() -> Result<(), String> {
    let extracted = with_client(
        Game::Poe2,
        "crafting-essences-poe2",
        &[
            (
                "BaseItemTypes",
                &[&[("Id", text("Infinite"))], &[("Id", text("Perfect"))]],
            ),
            (
                "ItemClasses",
                &[&[("Id", text("Ring")), ("Name", text("Rings"))]],
            ),
            (
                "CurrencyExchange",
                &[
                    &[
                        ("Item", key(0)),
                        ("EnabledInChallengeLeague", Value::Bool(true)),
                    ],
                    &[
                        ("Item", key(1)),
                        ("EnabledInChallengeLeague", Value::Bool(true)),
                    ],
                ],
            ),
            (
                "Mods",
                &[
                    &[("Id", text("Display"))],
                    &[("Id", text("Strength"))],
                    &[("Id", text("Dexterity"))],
                ],
            ),
            (
                "CurrencyItems",
                &[
                    &[("BaseItemType", key(0)), ("Description", text(UPGRADE))],
                    &[("BaseItemType", key(1)), ("Description", text(REPLACE))],
                ],
            ),
            (
                "Essences",
                &[&[("BaseItemType", key(0))], &[("BaseItemType", key(1))]],
            ),
            (
                "EssenceTargetItemCategories",
                &[&[("ItemClasses", keys(&[0]))]],
            ),
            (
                "EssenceMods",
                &[
                    &[
                        ("Essence", key(0)),
                        ("TargetItemCategory", key(0)),
                        ("Mod2", key(0)),
                        ("OutcomeMods", keys(&[1, 2])),
                    ],
                    &[
                        ("Essence", key(1)),
                        ("TargetItemCategory", key(0)),
                        ("OutcomeMods", keys(&[1, 2])),
                        ("OutcomeModWeights", ints(&[50, 25])),
                    ],
                    &[
                        ("Essence", key(1)),
                        ("TargetItemCategory", key(0)),
                        ("Mod1", key(2)),
                    ],
                ],
            ),
        ],
        |client| essences::extract(client, &Items::load(client)?),
    )?;
    let (strength, dexterity) = ("Strength".to_owned(), "Dexterity".to_owned());
    assert_eq!(extracted[0].usage, EssenceUse::UpgradeMagic);
    let attributes = &extracted[0].outcomes[0];
    assert_eq!(attributes.item_classes, ["Rings"]);
    assert_eq!(
        attributes.mods,
        [(strength.clone(), 1), (dexterity.clone(), 1)]
    );
    assert!(attributes.only_spawnable);

    assert_eq!(extracted[1].usage, EssenceUse::ReplaceOnRare);
    let weighted = &extracted[1].outcomes[0];
    assert_eq!(weighted.mods, [(strength, 50), (dexterity.clone(), 25)]);
    assert!(!weighted.only_spawnable);
    assert_eq!(extracted[1].outcomes[1].mods, [(dexterity, 1)]);
    Ok(())
}

#[test]
fn an_unknown_essence_description_fails() {
    let result = with_client(
        Game::Poe2,
        "crafting-essences-unknown",
        &[
            ("BaseItemTypes", &[&[("Id", text("New"))]]),
            ("ItemClasses", &[]),
            (
                "CurrencyExchange",
                &[&[
                    ("Item", key(0)),
                    ("EnabledInChallengeLeague", Value::Bool(true)),
                ]],
            ),
            ("Mods", &[]),
            (
                "CurrencyItems",
                &[&[
                    ("BaseItemType", key(0)),
                    ("Description", text("Splits an item")),
                ]],
            ),
            ("Essences", &[&[("BaseItemType", key(0))]]),
            ("EssenceTargetItemCategories", &[]),
            ("EssenceMods", &[]),
        ],
        |client| essences::extract(client, &Items::load(client)?),
    );
    assert!(result.is_err_and(|err| err.contains("Splits an item")));
}

#[test]
fn omens_leave_out_waystones_and_mark_disabled_items() -> Result<(), String> {
    let omens = with_client(
        Game::Poe2,
        "crafting-omens",
        &[
            (
                "BaseItemTypes",
                &[
                    &[("Id", text("Omens/OmenOnChaosPrefix"))],
                    &[("Id", text("Omens/OmenOnRegalPrefix"))],
                    &[("Id", text("Omens/OmenOnChaosMapPackSize"))],
                    &[("Id", text("Omens/OmenShrineAdditionalEffect"))],
                ],
            ),
            ("ItemClasses", &[]),
            (
                "CurrencyExchange",
                &[
                    &[
                        ("Item", key(0)),
                        ("EnabledInChallengeLeague", Value::Bool(true)),
                    ],
                    &[("Item", key(1))],
                ],
            ),
            (
                "CurrencyItems",
                &[
                    &[
                        ("BaseItemType", key(0)),
                        ("Action", text("toggle_item")),
                        ("Description", text("Acts on a [Waystone|Map]\r\nonce")),
                    ],
                    &[("BaseItemType", key(1)), ("Action", text("toggle_item"))],
                    &[("BaseItemType", key(2)), ("Action", text("toggle_item"))],
                    &[("BaseItemType", key(3)), ("Action", text("toggle_item"))],
                ],
            ),
        ],
        |client| desecration::omens(client, &Items::load(client)?),
    )?;
    assert_eq!(omens.len(), 2);
    assert_eq!(omens[0].description, "Acts on a Map\nonce");
    assert!(!omens[0].disabled);
    assert!(omens[1].disabled);
    Ok(())
}

#[test]
fn bones_leave_out_waystones() -> Result<(), String> {
    let enabled = ("EnabledInChallengeLeague", Value::Bool(true));
    let bones = with_client(
        Game::Poe2,
        "crafting-bones",
        &[
            (
                "BaseItemTypes",
                &[&[("Id", text("Low"))], &[("Id", text("Waystone"))]],
            ),
            (
                "ItemClasses",
                &[
                    &[("Id", text("Ring")), ("Name", text("Rings"))],
                    &[("Id", text("Map")), ("Name", text("Waystones"))],
                ],
            ),
            (
                "CurrencyExchange",
                &[
                    &[("Item", key(0)), enabled.clone()],
                    &[("Item", key(1)), enabled],
                ],
            ),
            ("Tags", &[&[("Id", text("breach_desecration"))]]),
            (
                "AbyssBenchTicketTypes",
                &[
                    &[
                        ("BaseItemType", key(0)),
                        ("UsableOnItemClasses", keys(&[0])),
                        ("MaximumItemLevel", Value::Int(64)),
                        ("Tag", key(0)),
                    ],
                    &[
                        ("BaseItemType", key(1)),
                        ("UsableOnItemClasses", keys(&[1])),
                    ],
                ],
            ),
        ],
        |client| desecration::bones(client, &Items::load(client)?),
    )?;
    assert_eq!(bones.len(), 1);
    assert_eq!(bones[0].item_classes, ["Rings"]);
    assert_eq!(bones[0].max_item_level, Some(64));
    assert_eq!(bones[0].tag.as_deref(), Some("breach_desecration"));
    Ok(())
}

#[test]
fn modifiers_have_their_families_and_added_tags() -> Result<(), String> {
    with_client(
        Game::Poe2,
        "crafting-modifiers",
        &[
            (
                "Mods",
                &[&[
                    ("Id", text("Accuracy")),
                    ("Family", keys(&[1])),
                    ("Tags", keys(&[0])),
                ]],
            ),
            (
                "ModFamily",
                &[
                    &[("Id", text("Other"))],
                    &[("Id", text("IncreasedAccuracy"))],
                ],
            ),
            ("ModType", &[]),
            ("Tags", &[&[("Id", text("has_attack_mod"))]]),
            (
                "Rarity",
                &[
                    &[("Id", text("Magic")), ("MinMods", Value::Int(1))],
                    &[("Id", text("Rare")), ("MaxMods", Value::Int(6))],
                ],
            ),
        ],
        |client| {
            let modifiers = Modifiers::load(client)?;
            let facts = modifiers.facts(&BTreeSet::from(["Accuracy"]))?;
            assert_eq!(facts["Accuracy"].families, ["IncreasedAccuracy"]);
            assert_eq!(facts["Accuracy"].adds_tags, ["has_attack_mod"]);
            assert!(modifiers.facts(&BTreeSet::from(["Unknown"])).is_err());
            let rare = ModLimits {
                min_mods: 0,
                max_mods: 6,
                max_prefixes: 0,
                max_suffixes: 0,
            };
            assert_eq!(rarity_limits(client)?.rare, rare);
            Ok(())
        },
    )
}

#[test]
fn currencies_must_be_on_the_exchange() -> Result<(), String> {
    let actions = currencies::POE2_ACTIONS;
    let untraded = actions.len();
    let unlisted = untraded + 1;
    let ids: Vec<String> = (0..=unlisted).map(|index| format!("Item{index}")).collect();
    let named: Vec<[(&str, Value); 2]> = ids
        .iter()
        .map(|id| [("Id", text(id)), ("Name", text(id))])
        .collect();
    let bases: Vec<Row<'_>> = named.iter().map(<[_; 2]>::as_slice).collect();
    let items: Vec<[(&str, Value); 2]> = (0..=unlisted)
        .map(|index| {
            let action = match index {
                index if index == untraded => "remove_random_mod",
                index if index == unlisted => "new_action",
                index => actions[index],
            };
            [("BaseItemType", key(index)), ("Action", text(action))]
        })
        .collect();
    let item_rows: Vec<Row<'_>> = items.iter().map(<[_; 2]>::as_slice).collect();
    let exchange: Vec<[(&str, Value); 2]> = (0..=unlisted)
        .map(|index| {
            let enabled = Value::Bool(index != untraded);
            [("Item", key(index)), ("EnabledInChallengeLeague", enabled)]
        })
        .collect();
    let exchange_rows: Vec<Row<'_>> = exchange.iter().map(<[_; 2]>::as_slice).collect();
    let currencies = with_client(
        Game::Poe2,
        "crafting-currencies-poe2",
        &[
            ("BaseItemTypes", &bases),
            ("ItemClasses", &[]),
            ("CurrencyExchange", &exchange_rows),
            (
                "TieredCurrency",
                &[&[
                    ("BaseItemType", key(1)),
                    ("MinimumModLevel", Value::Int(35)),
                ]],
            ),
            ("CurrencyItems", &item_rows),
        ],
        |client| currencies::extract(client, &Items::load(client)?),
    )?;
    assert_eq!(currencies.exported.len(), actions.len());
    assert_eq!(currencies.exported[0].min_mod_level, 0);
    assert_eq!(currencies.exported[1].min_mod_level, 35);
    let left_out: Vec<&str> = currencies
        .left_out
        .iter()
        .map(|item| item.action.as_str())
        .collect();
    assert_eq!(left_out, ["remove_random_mod", "new_action"]);
    Ok(())
}
