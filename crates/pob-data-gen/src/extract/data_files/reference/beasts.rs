//! The recipes of the Menagerie (`PoE` 1): what the player gets for captured beasts.

use pob_game_files::{DatRow, DatTable};

use super::{join_names, lines};
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_int, col_key, col_key_list, col_str};
use crate::reference::{ReferenceArt, ReferenceEntry};

/// The value of `GameMode` for a recipe of Ruthless. The others are for the normal game or for
/// both.
const RUTHLESS_MODE: i32 = 2;

/// The tables that name the beasts of a recipe.
struct Beasts {
    components: DatTable,
    capturable: DatTable,
    monsters: DatTable,
    /// The column of a component and the table that it points to, from the smallest group of beasts
    /// to the largest.
    groups: [(&'static str, DatTable); 3],
}

impl Beasts {
    fn load(install: &OpenInstall) -> Result<Self, String> {
        Ok(Self {
            components: read_table(install, "BestiaryRecipeComponent")?,
            capturable: read_table(install, "BestiaryCapturableMonsters")?,
            monsters: read_table(install, "MonsterVarieties")?,
            groups: [
                ("BestiaryGenusKey", read_table(install, "BestiaryGenus")?),
                ("BestiaryGroupsKey", read_table(install, "BestiaryGroups")?),
                (
                    "BestiaryFamiliesKey",
                    read_table(install, "BestiaryFamilies")?,
                ),
            ],
        })
    }

    /// The name and the icon of the beasts that fit the component `key`.
    fn component(&self, key: usize) -> Result<Option<(String, String)>, String> {
        let Some(component) = self.components.row(key) else {
            return Ok(None);
        };
        let beast = col_key(component, "BestiaryCapturableMonstersKey")?;
        if let Some(beast) = beast.and_then(|key| self.capturable.row(key)) {
            let monster = col_key(beast, "MonsterVarietiesKey")?;
            let monster = monster.and_then(|key| self.monsters.row(key));
            let name = monster
                .map(|monster| col_str(monster, "Name"))
                .transpose()?;
            return Ok(name.zip(Some(col_str(beast, "Icon")?)));
        }
        for (column, table) in &self.groups {
            if let Some(group) = col_key(component, column)?.and_then(|key| table.row(key)) {
                return Ok(Some((col_str(group, "Name")?, col_str(group, "Icon")?)));
            }
        }
        Ok(None)
    }
}

/// The item whose picture stands for a beast without its own.
const ANY_BEAST: &str = "Metadata/Items/Currency/CurrencyItemisedCapturedMonster";

/// The recipes, in the order of their kinds.
pub(super) fn recipes(install: &OpenInstall) -> Result<Vec<ReferenceEntry>, String> {
    let beasts = Beasts::load(install)?;
    let categories = read_table(install, "BestiaryRecipeCategories")?;
    let mut entries = Vec::new();
    for recipe in read_table(install, "BestiaryRecipes")?.rows() {
        if col_int(recipe, "GameMode")? == RUTHLESS_MODE {
            continue;
        }
        let Some(category) = col_key(recipe, "Category")?.and_then(|key| categories.row(key))
        else {
            continue;
        };
        entries.push((category.index(), entry(recipe, category, &beasts)?));
    }
    entries.sort_by_key(|(category, _)| *category);
    Ok(entries.into_iter().map(|(_, entry)| entry).collect())
}

fn entry(
    recipe: DatRow<'_>,
    category: DatRow<'_>,
    beasts: &Beasts,
) -> Result<ReferenceEntry, String> {
    let components = col_key_list(recipe, "BestiaryRecipeComponentKeys")?;
    let components = components.into_iter().map(|key| beasts.component(key));
    let components: Vec<_> = components
        .filter_map(Result::transpose)
        .collect::<Result<_, _>>()?;
    let names: Vec<_> = components.iter().map(|(name, _)| name.as_str()).collect();
    let mut text = vec![vec![join_names(&names)], lines(&col_str(recipe, "Notes")?)];
    text.retain(|lines| lines.iter().any(|line| !line.is_empty()));
    let icon = components.into_iter().map(|(_, icon)| icon);
    let icon = icon.into_iter().find(|icon| !icon.is_empty());
    Ok(ReferenceEntry {
        id: col_str(recipe, "Id")?,
        name: lines(&col_str(recipe, "Description")?).join(" "),
        kind: col_str(category, "Text")?,
        text,
        facts: Vec::new(),
        tables: Vec::new(),
        art: Some(icon.map_or_else(
            || ReferenceArt::Item(ANY_BEAST.to_owned()),
            ReferenceArt::File,
        )),
    })
}
