//! Expedition: its factions, its merchants, what remnants do, and the recipes of the runes
//! (`PoE` 2).

use super::super::bench::without_numbers;
use super::super::{fact, is_unused, join_names, lines, merge_same_names, named, table};
use super::{League, Row, StatDescriptorTable};
use crate::reference::{ReferenceArt, ReferenceEntry};

/// The `GenerationType` of a modifier that makes the monsters stronger.
const DANGER: i32 = 1;

/// The columns of a recipe.
const RECIPE: [&str; 3] = ["Runes", "Rewards", "Area level"];

impl League<'_> {
    pub(super) fn expedition(
        &self,
        descriptions: &StatDescriptorTable,
    ) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = self.factions()?;
        entries.append(&mut self.merchants()?);
        entries.append(&mut self.remnants(descriptions)?);
        if self.game == pob_core::Game::Poe2 {
            entries.append(&mut self.rune_recipes()?);
        }
        Ok(entries)
    }

    fn factions(&self) -> Result<Vec<ReferenceEntry>, String> {
        let factions = self.dat.rows("ExpeditionFactions")?.into_iter();
        let entries = factions.map(|faction| {
            Ok(ReferenceEntry {
                art: Some(ReferenceArt::File(faction.str("FactionIcon")?)),
                ..named(faction.str("Id")?, &faction.str("Name")?, "Factions")
            })
        });
        entries.collect()
    }

    fn merchants(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for merchant in self.dat.rows("ExpeditionNPCs")? {
            let Some(npc) = merchant.links("NPCs", "NPCs")?.first().copied() else {
                continue;
            };
            let currency = merchant.link("RerollItem", "BaseItemTypes")?;
            let currency = currency.map(|item| item.str("Name")).transpose()?;
            let facts = currency.map(|name| fact("Currency for new offers", &name));
            entries.push(ReferenceEntry {
                facts: facts.into_iter().collect(),
                ..named(merchant.str("Id")?, &npc.str("Name")?, "Merchants")
            });
        }
        Ok(entries)
    }

    /// What the remnants do. The rewards come after the dangers.
    fn remnants(&self, descriptions: &StatDescriptorTable) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries = Vec::new();
        for row in self.dat.rows("ExpeditionRelicMods")? {
            let Some(modifier) = row.link("Mod", "Mods")? else {
                continue;
            };
            let described = self.describe(modifier, descriptions)?;
            let kind = if described.generation == DANGER {
                "Remnant Dangers"
            } else {
                "Remnant Rewards"
            };
            let text = lines(&described.lines.join("\n"));
            let name = without_numbers(&text.join("\n"));
            if !name.is_empty() {
                entries.push(ReferenceEntry {
                    text: vec![text],
                    ..named(described.id, &name, kind)
                });
            }
        }
        entries.sort_by(|a, b| a.kind.cmp(&b.kind));
        // The forms of a modifier have different numbers.
        Ok(merge_same_names(entries))
    }

    /// The rewards of the runes on a remnant, each with its recipes.
    fn rune_recipes(&self) -> Result<Vec<ReferenceEntry>, String> {
        let mut entries: Vec<(ReferenceEntry, Vec<Vec<String>>)> = Vec::new();
        for recipe in self.dat.rows("Expedition2Recipes")? {
            let reward = recipe.link("Reward", "BaseItemTypes")?;
            let name = match reward {
                Some(reward) => reward.str("Name")?,
                None => lines(&recipe.str("Description")?).join(" "),
            };
            if is_unused(&name) {
                continue;
            }
            let row = recipe_row(recipe)?;
            let mut known = entries.iter_mut();
            if let Some((_, rows)) = known.find(|(entry, _)| entry.name == name) {
                rows.push(row);
                continue;
            }
            let art = reward.map(|reward| reward.str("Id").map(ReferenceArt::Item));
            let entry = ReferenceEntry {
                art: art.transpose()?,
                ..named(recipe.str("Id")?, &name, "Rune Recipes")
            };
            entries.push((entry, vec![row]));
        }
        let entries = entries.into_iter().map(|(mut entry, rows)| {
            entry.tables = table("Recipes", &RECIPE, rows).into_iter().collect();
            entry
        });
        Ok(entries.collect())
    }
}

fn recipe_row(recipe: Row<'_>) -> Result<Vec<String>, String> {
    let runes = recipe.link_ids("Runes", "Expedition2Runes")?;
    let levels = match (recipe.int("MinLevelReq")?, recipe.int("MaxLevelReq")?) {
        (..=1, 100..) => "Any".to_owned(),
        (min, 100..) => format!("{min} or higher"),
        (min, max) => format!("{min}-{max}"),
    };
    let count = recipe.int("RewardCount")?.max(1);
    Ok(vec![join_names(&runes), count.to_string(), levels])
}
