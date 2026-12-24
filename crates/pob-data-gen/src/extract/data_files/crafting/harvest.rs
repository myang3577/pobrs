//! `PoE` 1 Harvest crafts that change the modifiers of an item (`HarvestCraftOptions`).

use pob_game_files::{DatRow, DatTable};

use super::client::{Client, Items, row};
use super::plain_text;
use crate::crafting::{HarvestAction, HarvestDef};
use crate::extract::tables::{col_int_list, col_key, col_str, index_by_str};

/// Commands that change no modifier of equipment and jewels.
const OTHER_COMMANDS: [&str; 8] = [
    "add_enchant_to_class",
    "change_gem_to_random_alternate_gem_of_same_colour",
    "exchange_essences_for_other_essence_of_same_tier",
    "exchange_item_in_set_for_other_item_in_set",
    "reroll_into_new_div_card",
    "reroll_num_div_cards",
    "sacrifice_corrupted_map_for_new_corrupted_map",
    "sacrifice_gem_for_currency",
];

/// The lifeforce of kind 5. In `BaseItemTypes`, it follows the four lifeforces of the filters.
const FIFTH_LIFEFORCE: &str = "Metadata/Items/Currency/HarvestSeedFaridun";

/// Extracts the Harvest crafts in client order.
pub(super) fn extract(client: &Client<'_>, items: &Items) -> Result<Vec<HarvestDef>, String> {
    let lifeforces = Lifeforces::load(client)?;
    let mut crafts = Vec::new();
    for option in client.table("HarvestCraftOptions")?.rows() {
        let id = col_str(option, "Id")?;
        let command = col_str(option, "Command")?;
        let parameters = col_str(option, "Parameters")?;
        let Some(action) = parse_action(&command, &parameters)
            .map_err(|err| format!("Harvest craft {id}: {err}"))?
        else {
            continue;
        };
        crafts.push(HarvestDef {
            description: plain_text(&col_str(option, "Description")?),
            action,
            cost: lifeforces.cost(option, items)?,
            id,
        });
    }
    Ok(crafts)
}

/// The base item of each lifeforce kind of `HarvestCraftOptions.LifeforceTypes`.
struct Lifeforces {
    filters: DatTable,
    fifth: usize,
}

impl Lifeforces {
    fn load(client: &Client<'_>) -> Result<Self, String> {
        let fifth = index_by_str(&client.table("BaseItemTypes")?, "Id")?
            .remove(FIFTH_LIFEFORCE)
            .ok_or_else(|| format!("no base item {FIFTH_LIFEFORCE}"))?;
        Ok(Self {
            filters: client.table("HarvestCraftFilters")?,
            fifth,
        })
    }

    fn cost(&self, option: DatRow<'_>, items: &Items) -> Result<Vec<(String, u32)>, String> {
        let kinds = col_int_list(option, "LifeforceTypes")?
            .into_iter()
            .map(|kind| self.item(kind))
            .collect::<Result<Vec<_>, _>>()?;
        items.cost(&kinds, &col_int_list(option, "LifeforceCosts")?)
    }

    /// Kinds 1 to 4 are taken as the rows of `HarvestCraftFilters` in their order. No client table
    /// states this. The kinds of the crafts do not prove it, because they do not follow the element
    /// of the craft: a craft for cold modifiers can cost kind 2, and one for lightning kind 3.
    fn item(&self, kind: i32) -> Result<usize, String> {
        match kind {
            1..=4 => {
                let filter = usize::try_from(kind - 1).map_err(|err| err.to_string())?;
                col_key(
                    row(&self.filters, filter, "HarvestCraftFilters")?,
                    "BaseItem",
                )?
                .ok_or_else(|| format!("HarvestCraftFilters row {filter} has no base item"))
            }
            5 => Ok(self.fifth),
            _ => Err(format!("unknown lifeforce kind {kind}")),
        }
    }
}

/// The action of a craft, or `None` if it changes no modifier of equipment and jewels.
fn parse_action(command: &str, parameters: &str) -> Result<Option<HarvestAction>, String> {
    let words: Vec<&str> = parameters.split_whitespace().collect();
    let action = match (command, words.as_slice()) {
        ("reroll_with_mod", [tag, "ON", "rare"]) => HarvestAction::ReforgeWithTag {
            tag: (*tag).to_owned(),
        },
        ("reroll_with_current_tags_affinity_multiplier", [percent]) => {
            HarvestAction::ReforgeTagAffinity {
                added_percent: percent
                    .parse()
                    .map_err(|err| format!("invalid percent {percent}: {err}"))?,
            }
        }
        ("reroll_with_influence_mod", []) => HarvestAction::ReforgeWithInfluence,
        ("reroll_influence_types", [_, ..]) => HarvestAction::RerollInfluences,
        ("remove_type_and_add_type_mod", ["ANY", "FOR", tag, "noinfluence"]) => {
            HarvestAction::ReplaceWithTag {
                tag: (*tag).to_owned(),
            }
        }
        ("convert_mod", [groups @ .., "CONVERT", from, to]) if !groups.is_empty() => {
            HarvestAction::ConvertTag {
                groups: groups.iter().map(|&group| group.to_owned()).collect(),
                from: (*from).to_owned(),
                to: (*to).to_owned(),
            }
        }
        _ if OTHER_COMMANDS.contains(&command) => return Ok(None),
        _ => return Err(format!("unknown command {command} {parameters}")),
    };
    Ok(Some(action))
}
