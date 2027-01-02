//! The options of the crafting bench (`PoE` 1). The ranks of a modifier are one entry.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable};

use super::super::ModText;
use super::lines;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_bool, col_int, col_int_list, col_key, col_key_list, col_str};
use crate::reference::{ReferenceArt, ReferenceEntry, ReferenceTable};

/// The names of the kinds that the bench names in the singular.
const KINDS: &[(&str, &str)] = &[
    ("Prefix", "Prefixes"),
    ("Suffix", "Suffixes"),
    ("Enchantment", "Enchantments"),
    ("Other", "Other Options"),
];

struct Bench<'a> {
    mods: &'a ModText,
    bases: DatTable,
    categories: DatTable,
    sort: DatTable,
    strings: DatTable,
    /// Where the player learns each recipe.
    unlocks: HashMap<i32, String>,
}

/// The entries of the bench: each modifier with its ranks, in the order of the bench.
pub(super) fn options(
    install: &OpenInstall,
    mods: &ModText,
) -> Result<Vec<ReferenceEntry>, String> {
    let bench = Bench {
        mods,
        bases: read_table(install, "BaseItemTypes")?,
        categories: read_table(install, "CraftingItemClassCategories")?,
        sort: read_table(install, "CraftingBenchSortCategories")?,
        strings: read_table(install, "ClientStrings")?,
        unlocks: unlocks(install)?,
    };
    let table = read_table(install, "CraftingBenchOptions")?;
    let mut rows = Vec::new();
    for option in table.rows() {
        if !col_bool(option, "IsDisabled")? {
            let sort = col_key(option, "SortCategory")?;
            rows.push(((sort, col_int(option, "Order")?, option.index()), option));
        }
    }
    rows.sort_by_key(|(place, _)| *place);
    let mut entries: Vec<ReferenceEntry> = Vec::new();
    for (_, option) in rows {
        bench.add(option, &mut entries)?;
    }
    for table in entries.iter_mut().flat_map(|entry| &mut entry.tables) {
        drop_same_items(table);
    }
    Ok(entries)
}

/// The area or the trial where the player learns each recipe.
fn unlocks(install: &OpenInstall) -> Result<HashMap<i32, String>, String> {
    let areas = read_table(install, "WorldAreas")?;
    let mut unlocks = HashMap::new();
    for row in read_table(install, "RecipeUnlockDisplay")?.rows() {
        let place = col_str(row, "UnlockDescription")?;
        let area = col_key(row, "UnlockArea")?.and_then(|key| areas.row(key));
        let place = match area {
            Some(area) if place.is_empty() => col_str(area, "Name")?,
            _ => place,
        };
        if !place.is_empty() {
            let _ = unlocks.insert(col_int(row, "RecipeId")?, place);
        }
    }
    Ok(unlocks)
}

impl Bench<'_> {
    /// Adds `option` to `entries`: as a rank of the entry with the same text, else as a new one.
    fn add(&self, option: DatRow<'_>, entries: &mut Vec<ReferenceEntry>) -> Result<(), String> {
        let text = self.text(option)?;
        if text.is_empty() {
            return Ok(());
        }
        let name = without_numbers(&text);
        let kind = self.kind(option)?;
        let items = self.items(option)?;
        let row = vec![
            text,
            items.join(", "),
            self.cost(option)?,
            self.unlocked_in(option)?,
        ];
        let known = entries
            .iter_mut()
            .find(|entry| entry.name == name && entry.kind == kind);
        if let Some(entry) = known {
            let all = entry.text.iter_mut().flatten().next();
            if let Some(all) = all {
                add_items(all, &items);
            }
            entry
                .tables
                .iter_mut()
                .for_each(|table| table.rows.push(row.clone()));
            return Ok(());
        }
        let cost = col_key_list(option, "Cost_BaseItemTypes")?;
        let cost = cost.first().and_then(|key| self.bases.row(*key));
        let cost = cost.map(|base| col_str(base, "Id")).transpose()?;
        entries.push(ReferenceEntry {
            id: format!("CraftingBenchOptions{}", option.index()),
            name,
            kind,
            text: vec![vec![items.join(", ")]],
            facts: Vec::new(),
            tables: vec![ReferenceTable {
                title: "Ranks".to_owned(),
                columns: ["Modifier", "Item", "Cost", "Unlocked in"]
                    .map(str::to_owned)
                    .to_vec(),
                rows: vec![row],
            }],
            art: cost.map(ReferenceArt::Item),
        });
        Ok(())
    }

    /// The modifier that the option adds, or the name of another action.
    fn text(&self, option: DatRow<'_>) -> Result<String, String> {
        let key = col_key(option, "Mod")?.or(col_key(option, "AddEnchantment")?);
        let Some(key) = key else {
            return col_str(option, "Name");
        };
        let described = self.mods.describe(Game::Poe1, key)?;
        Ok(lines(&described.lines.join("\n")).join("\n"))
    }

    fn kind(&self, option: DatRow<'_>) -> Result<String, String> {
        let sort = col_key(option, "SortCategory")?.and_then(|key| self.sort.row(key));
        let name = sort.map(|sort| col_key(sort, "Name")).transpose()?;
        let name = name.flatten().and_then(|key| self.strings.row(key));
        let name = name.map_or_else(|| Ok("Other".to_owned()), |name| col_str(name, "Text"))?;
        let known = KINDS.iter().find(|(singular, _)| *singular == name);
        Ok(known.map_or(name.clone(), |(_, plural)| (*plural).to_owned()))
    }

    /// The item types that the option works on.
    fn items(&self, option: DatRow<'_>) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = Vec::new();
        for key in col_key_list(option, "ItemCategories")? {
            if let Some(category) = self.categories.row(key) {
                let name = item_label(&col_str(category, "Id")?);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Ok(names)
    }

    fn cost(&self, option: DatRow<'_>) -> Result<String, String> {
        let bases = col_key_list(option, "Cost_BaseItemTypes")?;
        let mut costs = Vec::new();
        for (key, count) in bases.into_iter().zip(col_int_list(option, "CostValue")?) {
            if let Some(base) = self.bases.row(key) {
                costs.push(format!("{count}x {}", col_str(base, "Name")?));
            }
        }
        Ok(costs.join(", "))
    }

    fn unlocked_in(&self, option: DatRow<'_>) -> Result<String, String> {
        let recipes = col_int_list(option, "RecipeIds")?;
        let mut places: Vec<&str> = Vec::new();
        for place in recipes.iter().filter_map(|id| self.unlocks.get(id)) {
            if !places.contains(&place.as_str()) {
                places.push(place);
            }
        }
        Ok(places.join(", "))
    }
}

/// Drops the item column of a table with the same items in each row, which the text of the entry
/// names.
pub(super) fn drop_same_items(table: &mut ReferenceTable) {
    const ITEM: usize = 1;
    let mut items = table.rows.iter().map(|row| &row[ITEM]);
    let first = items.next();
    if items.all(|item| Some(item) == first) {
        let _ = table.columns.remove(ITEM);
        for row in &mut table.rows {
            let _ = row.remove(ITEM);
        }
    }
}

/// Adds the item types `items` that the list `all` does not have.
fn add_items(all: &mut String, items: &[String]) {
    for item in items {
        if !all.split(", ").any(|known| known == item) {
            all.push_str(", ");
            all.push_str(item);
        }
    }
}

/// The label of an item type of the bench, such as `One Hand Melee` for `OneHandMelee`.
fn item_label(id: &str) -> String {
    match id {
        "MapKey" => return "Map".to_owned(),
        "MapLikeItems" => return "Other Map Items".to_owned(),
        _ => {}
    }
    let mut label = String::new();
    for character in id.chars() {
        if character.is_uppercase() && !label.is_empty() {
            label.push(' ');
        }
        label.push(character);
    }
    label
}

/// `text` with `#` in the place of each number and each range. The lines become one.
pub(super) fn without_numbers(text: &str) -> String {
    let text = text.replace('\n', ", ");
    let mut name = String::new();
    let mut rest = text.as_str();
    while let Some(character) = rest.chars().next() {
        let length = number_length(rest);
        if length > 0 {
            name.push('#');
            rest = &rest[length..];
        } else {
            name.push(character);
            rest = &rest[character.len_utf8()..];
        }
    }
    name
}

/// The bytes of the number or the range, such as `(10-19)`, at the start of `text`.
fn number_length(text: &str) -> usize {
    let digits = |text: &str| {
        text.find(|character: char| !character.is_ascii_digit() && character != '.')
            .unwrap_or(text.len())
    };
    if let Some(range) = text.strip_prefix('(') {
        let is_range = |part: &&str| {
            part.contains('-') && part.chars().all(|c| c.is_ascii_digit() || "-.".contains(c))
        };
        let inside = range.split_once(')').map(|(inside, _)| inside);
        return inside.filter(is_range).map_or(0, |inside| inside.len() + 2);
    }
    if text.starts_with(|character: char| character.is_ascii_digit()) {
        return digits(text);
    }
    0
}
