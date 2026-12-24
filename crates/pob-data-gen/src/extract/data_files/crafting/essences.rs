//! Essences of both games, and the `PoE` 2 alloys, which use the same tables.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable};

use super::client::{Client, Items, currencies, id, ids, row, to_u16, to_u32};
use crate::crafting::{EssenceDef, EssenceOutcome, EssenceUse};
use crate::extract::small::essence::POE1_COL_MAP;
use crate::extract::tables::{col_int, col_int_list, col_key, col_key_list, col_str, group_by_key};

/// Extracts the essences in client order.
pub(super) fn extract(client: &Client<'_>, items: &Items) -> Result<Vec<EssenceDef>, String> {
    let currencies = currencies(client)?;
    let mods = client.table("Mods")?;
    let outcomes = match client.game {
        Game::Poe1 => Outcomes::Poe1(poe1_columns(client, items)?),
        Game::Poe2 => Outcomes::Poe2(Box::new(Poe2Outcomes::load(client)?)),
    };
    let mut essences = Vec::new();
    for essence in client.table("Essences")?.rows() {
        let Some(item) = items.traded(essence)? else {
            continue;
        };
        let currency = currencies
            .get(&item.key)
            .ok_or_else(|| format!("{} is not a currency item", item.id))?;
        let (usage, max_mod_level, outcomes) = match &outcomes {
            Outcomes::Poe1(columns) => {
                let level = to_u16(col_int(essence, "ItemLevelRestriction")?)?;
                let outcomes = poe1_outcomes(essence, columns, items, &mods)?;
                (poe1_use(&currency.action)?, level, outcomes)
            }
            Outcomes::Poe2(tables) => {
                let outcomes = tables.of_essence(essence.index(), items, &mods)?;
                (poe2_use(&currency.description)?, 0, outcomes)
            }
        };
        if outcomes.is_empty() {
            return Err(format!("{} has no modifiers", item.id));
        }
        essences.push(EssenceDef {
            base_id: item.id,
            name: item.name,
            usage,
            max_mod_level: (max_mod_level > 0).then_some(max_mod_level),
            outcomes,
        });
    }
    Ok(essences)
}

enum Outcomes {
    /// The item class key and `Essences` column of each class that essences work on.
    Poe1(Vec<(usize, &'static str)>),
    Poe2(Box<Poe2Outcomes>),
}

fn poe1_use(action: &str) -> Result<EssenceUse, String> {
    match action {
        "use_essence" => Ok(EssenceUse::UpgradeNormal),
        "use_high_essence" => Ok(EssenceUse::UpgradeNormalOrReforgeRare),
        _ => Err(format!("an essence has the unknown action {action}")),
    }
}

/// `PoE` 2 has one action for all essences, and only the description tells them apart.
fn poe2_use(description: &str) -> Result<EssenceUse, String> {
    if description.starts_with("Upgrades a Magic item to a Rare item") {
        Ok(EssenceUse::UpgradeMagic)
    } else if description.starts_with("Removes a random modifier") {
        Ok(EssenceUse::ReplaceOnRare)
    } else {
        Err(format!(
            "an essence has the unknown description {description}"
        ))
    }
}

/// A class without its own column uses the column of its category: rune daggers are daggers, and
/// warstaves are staves.
fn poe1_columns(client: &Client<'_>, items: &Items) -> Result<Vec<(usize, &'static str)>, String> {
    let categories = client.table("ItemClassCategories")?;
    let mut columns = Vec::new();
    for class in items.crafted_classes()? {
        let class_id = col_str(class, "Id")?;
        let category = col_key(class, "ItemClassCategory")?
            .map(|key| id(&categories, key, "ItemClassCategories"))
            .transpose()?;
        let column = [Some(class_id), category]
            .into_iter()
            .flatten()
            .find_map(|name| {
                POE1_COL_MAP
                    .iter()
                    .find(|(item_type, _)| item_type.replace("Handed", "Hand") == name)
            });
        if let Some(&(_, column)) = column {
            columns.push((class.index(), column));
        }
    }
    Ok(columns)
}

fn poe1_outcomes(
    essence: DatRow<'_>,
    columns: &[(usize, &str)],
    items: &Items,
    mods: &DatTable,
) -> Result<Vec<EssenceOutcome>, String> {
    let mut classes_by_mod: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(class, column) in columns {
        if let Some(key) = col_key(essence, column)? {
            classes_by_mod.entry(key).or_default().push(class);
        }
    }
    classes_by_mod
        .into_iter()
        .map(|(key, classes)| {
            Ok(EssenceOutcome {
                item_classes: items.crafted_class_names(classes)?,
                mods: vec![(id(mods, key, "Mods")?, 1)],
                only_spawnable: false,
            })
        })
        .collect()
}

struct Poe2Outcomes {
    essence_mods: DatTable,
    categories: DatTable,
    /// `EssenceMods` rows by `Essences` row.
    by_essence: HashMap<usize, Vec<usize>>,
}

impl Poe2Outcomes {
    fn load(client: &Client<'_>) -> Result<Self, String> {
        let essence_mods = client.table("EssenceMods")?;
        Ok(Self {
            by_essence: group_by_key(&essence_mods, "Essence")?,
            categories: client.table("EssenceTargetItemCategories")?,
            essence_mods,
        })
    }

    fn of_essence(
        &self,
        essence: usize,
        items: &Items,
        mods: &DatTable,
    ) -> Result<Vec<EssenceOutcome>, String> {
        let mut outcomes = Vec::new();
        for &key in self.by_essence.get(&essence).into_iter().flatten() {
            let outcome = row(&self.essence_mods, key, "EssenceMods")?;
            let category = col_key(outcome, "TargetItemCategory")?
                .ok_or_else(|| format!("EssenceMods row {key} has no item category"))?;
            let category = row(&self.categories, category, "EssenceTargetItemCategories")?;
            let (mods, only_spawnable) = outcome_mods(outcome, mods)?;
            outcomes.push(EssenceOutcome {
                item_classes: items.crafted_class_names(col_key_list(category, "ItemClasses")?)?,
                mods,
                only_spawnable,
            });
        }
        Ok(outcomes)
    }
}

/// The modifiers and weights of an `EssenceMods` row, and whether only the spawnable ones count.
/// `Mod1` and `Mod2` of a row with outcomes are for the item text only.
fn outcome_mods(
    outcome: DatRow<'_>,
    mods: &DatTable,
) -> Result<(Vec<(String, u32)>, bool), String> {
    let outcomes = ids(mods, &col_key_list(outcome, "OutcomeMods")?, "Mods")?;
    if outcomes.is_empty() {
        let row = outcome.index();
        let key = match (col_key(outcome, "Mod1")?, col_key(outcome, "Mod2")?) {
            (Some(key), None) | (None, Some(key)) => key,
            (None, None) => return Err(format!("EssenceMods row {row} has no modifier")),
            (Some(_), Some(_)) => {
                return Err(format!(
                    "EssenceMods row {row} has two modifiers without outcomes"
                ));
            }
        };
        return Ok((vec![(id(mods, key, "Mods")?, 1)], false));
    }
    let weights = col_int_list(outcome, "OutcomeModWeights")?;
    if weights.is_empty() {
        return Ok((outcomes.into_iter().map(|id| (id, 1)).collect(), true));
    }
    if weights.len() != outcomes.len() {
        return Err(format!(
            "EssenceMods row {} has {} modifiers and {} weights",
            outcome.index(),
            outcomes.len(),
            weights.len()
        ));
    }
    let weights = weights
        .into_iter()
        .map(to_u32)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((outcomes.into_iter().zip(weights).collect(), false))
}
