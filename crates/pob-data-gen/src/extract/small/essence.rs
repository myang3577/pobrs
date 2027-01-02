//! Extracts essence crafting mappings (`Data/Essence.lua` upstream) from game `.datc64` tables.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};
use serde::{Deserialize, Serialize};

use crate::assets::game_files::GameInstall;
use crate::extract::tables::{
    base_id_and_name, col_int, col_key, col_key_list, col_str, open_game_install, read_table,
};

/// One essence entry with the fields that `game_data/item_tables/craft_sources.rs` reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct EssenceEntry {
    /// Display name (`BaseItemTypes.Name`).
    pub name: String,
    /// Mapping of item type or item class ID to modifier ID (`Mods.Id`).
    pub mods: BTreeMap<String, String>,
}

/// Extracted essence table keyed by `BaseItemTypes.Id`.
pub(crate) type EssenceTable = BTreeMap<String, EssenceEntry>;

const POE1_COL_MAP: &[(&str, &str)] = &[
    ("Amulet", "AmuletMod"),
    ("Belt", "BeltMod"),
    ("Body Armour", "BodyArmourMod"),
    ("Boots", "BootsMod"),
    ("Bow", "BowMod"),
    ("Claw", "ClawMod"),
    ("Dagger", "DaggerMod"),
    ("Gloves", "GlovesMod"),
    ("Helmet", "HelmetMod"),
    ("One Handed Axe", "OneHandAxeMod"),
    ("One Handed Mace", "OneHandMaceMod"),
    ("One Handed Sword", "OneHandSwordMod"),
    ("Quiver", "QuiverMod"),
    ("Ring", "RingMod"),
    ("Sceptre", "SceptreMod"),
    ("Shield", "ShieldMod"),
    ("Staff", "StaffMod"),
    ("Thrusting One Handed Sword", "ThrustingOneHandSwordMod"),
    ("Two Handed Axe", "TwoHandAxeMod"),
    ("Two Handed Mace", "TwoHandMaceMod"),
    ("Two Handed Sword", "TwoHandSwordMod"),
    ("Wand", "WandMod"),
];

/// Opens `install`, verifies `client_build`, and extracts the essence table for `game`.
///
/// # Errors
///
/// Returns an error if opening the install or reading required `.datc64` tables fails.
pub(crate) fn extract_essence(game: Game, install: &GameInstall) -> Result<EssenceTable, String> {
    let (files, schema) = open_game_install(game, install)?;
    extract_essence_from_files(&files, &schema, game)
}

/// Extracts the essence table from already-opened game files and schema.
///
/// # Errors
///
/// Returns an error if any required `.datc64` table or column cannot be read.
pub(crate) fn extract_essence_from_files(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
) -> Result<EssenceTable, String> {
    match game {
        Game::Poe1 => extract_poe1(files, schema),
        Game::Poe2 => extract_poe2(files, schema),
    }
}

fn extract_poe1(files: &GameFiles, schema: &SpecSchema) -> Result<EssenceTable, String> {
    let essences = read_table(files, schema, Game::Poe1, "Essences")?;
    let base_items = read_table(files, schema, Game::Poe1, "BaseItemTypes")?;
    let mods_table = read_table(files, schema, Game::Poe1, "Mods")?;

    let mut out = EssenceTable::new();
    for row in essences.rows() {
        if col_int(row, "Tier")? <= 0 {
            continue;
        }
        let Some((id, name)) = base_id_and_name(row, &base_items)? else {
            continue;
        };
        let mods = poe1_essence_mods(row, &mods_table)?;
        out.insert(id, EssenceEntry { name, mods });
    }
    Ok(out)
}

/// The modifier ID that the essence of the `Essences` row `row` guarantees on each item type.
pub(in crate::extract) fn poe1_essence_mods(
    row: DatRow<'_>,
    mods_table: &DatTable,
) -> Result<BTreeMap<String, String>, String> {
    let mut mods = BTreeMap::new();
    for &(item_type, col_name) in POE1_COL_MAP {
        if let Some(mod_row) = col_key(row, col_name)?.and_then(|k| mods_table.row(k)) {
            mods.insert(item_type.to_owned(), col_str(mod_row, "Id")?);
        }
    }
    Ok(mods)
}

struct Poe2EssenceTables {
    essences: DatTable,
    base_items: DatTable,
    essence_mods: DatTable,
    categories: DatTable,
    item_classes: DatTable,
    mods_table: DatTable,
}

impl Poe2EssenceTables {
    fn load(files: &GameFiles, schema: &SpecSchema) -> Result<Self, String> {
        let t = |name| read_table(files, schema, Game::Poe2, name);
        Ok(Self {
            essences: t("Essences")?,
            base_items: t("BaseItemTypes")?,
            essence_mods: t("EssenceMods")?,
            categories: t("EssenceTargetItemCategories")?,
            item_classes: t("ItemClasses")?,
            mods_table: t("Mods")?,
        })
    }

    fn collect_mods(&self, row_indices: &[usize]) -> Result<BTreeMap<String, String>, String> {
        let mut mods = BTreeMap::new();
        for &em_idx in row_indices {
            let Some(em) = self.essence_mods.row(em_idx) else {
                continue;
            };
            let mod_key = col_key(em, "Mod1")?.or(col_key(em, "Mod2")?);
            let Some(mod_row) = mod_key.and_then(|k| self.mods_table.row(k)) else {
                continue;
            };
            let Some(cat) = col_key(em, "TargetItemCategory")?.and_then(|k| self.categories.row(k))
            else {
                continue;
            };
            let mod_id = col_str(mod_row, "Id")?;
            for class_key in col_key_list(cat, "ItemClasses")? {
                if let Some(class_row) = self.item_classes.row(class_key) {
                    mods.insert(col_str(class_row, "Id")?, mod_id.clone());
                }
            }
        }
        Ok(mods)
    }
}

fn extract_poe2(files: &GameFiles, schema: &SpecSchema) -> Result<EssenceTable, String> {
    let tables = Poe2EssenceTables::load(files, schema)?;
    let mut mods_by_essence: HashMap<usize, Vec<usize>> = HashMap::new();
    for row in tables.essence_mods.rows() {
        if let Some(essence_key) = col_key(row, "Essence")? {
            mods_by_essence
                .entry(essence_key)
                .or_default()
                .push(row.index());
        }
    }

    let mut out = EssenceTable::new();
    for row in tables.essences.rows() {
        let Some((id, name)) = base_id_and_name(row, &tables.base_items)? else {
            continue;
        };
        if !has_essence_suffix(&id) {
            continue;
        }
        let indices = mods_by_essence
            .get(&row.index())
            .map_or(&[][..], Vec::as_slice);
        let mods = tables.collect_mods(indices)?;
        out.insert(id, EssenceEntry { name, mods });
    }
    Ok(out)
}

/// Matches upstream Lua `id:match("Essence(.+)")`.
fn has_essence_suffix(id: &str) -> bool {
    id.find("Essence")
        .is_some_and(|pos| pos + "Essence".len() < id.len())
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_game_files::testing::datc64;
    use pob_game_files::{ColumnType, DatColumn, Value};

    use super::{EssenceTable, POE1_COL_MAP, extract_essence_from_files};
    use crate::extract::tables::{test_dat_col as col, with_synthetic_tables};

    fn text(value: &str) -> Value {
        Value::String(value.to_owned())
    }

    fn run_essence_tables(
        game: Game,
        tag: &str,
        tables: &[(&str, &[DatColumn], Vec<u8>)],
    ) -> Result<EssenceTable, String> {
        with_synthetic_tables(game, tag, tables, |files, schema| {
            extract_essence_from_files(files, schema, game)
        })
    }

    #[test]
    fn extracts_poe1_essences_with_tier_filter() -> Result<(), String> {
        let base_cols = [
            col("Id", ColumnType::String, false),
            col("Name", ColumnType::String, false),
        ];
        let mod_cols = [col("Id", ColumnType::String, false)];
        let mut ess_cols = vec![
            col("BaseItemType", ColumnType::Key, false),
            col("Tier", ColumnType::Int, false),
        ];
        for &(_, col_name) in POE1_COL_MAP {
            ess_cols.push(col(col_name, ColumnType::Key, false));
        }
        let mut row0 = vec![Value::Key(Some(0)), Value::Int(1)];
        let mut row1 = vec![Value::Key(Some(1)), Value::Int(0)];
        for &(_, col_name) in POE1_COL_MAP {
            row0.push(Value::Key((col_name == "AmuletMod").then_some(0)));
            row1.push(Value::Key(None));
        }
        let table = run_essence_tables(
            Game::Poe1,
            "essence-poe1",
            &[
                (
                    "BaseItemTypes",
                    &base_cols,
                    datc64(
                        &base_cols,
                        &[
                            vec![
                                Value::String(
                                    "Metadata/Items/Currency/CurrencyEssenceHatred1".to_owned(),
                                ),
                                Value::String("Whispering Essence of Hatred".to_owned()),
                            ],
                            vec![
                                Value::String("Metadata/Items/Currency/Remnant".to_owned()),
                                Value::String("Remnant of Corruption".to_owned()),
                            ],
                        ],
                    )?,
                ),
                (
                    "Mods",
                    &mod_cols,
                    datc64(&mod_cols, &[vec![Value::String("ColdDmg1".to_owned())]])?,
                ),
                ("Essences", &ess_cols, datc64(&ess_cols, &[row0, row1])?),
            ],
        )?;
        assert_eq!(table.len(), 1);
        let entry = &table["Metadata/Items/Currency/CurrencyEssenceHatred1"];
        assert_eq!(entry.name, "Whispering Essence of Hatred");
        assert_eq!(
            entry.mods.get("Amulet").map(String::as_str),
            Some("ColdDmg1")
        );
        Ok(())
    }

    #[test]
    fn extracts_poe2_essences_via_essence_mods_and_categories() -> Result<(), String> {
        let base_cols = [
            col("Id", ColumnType::String, false),
            col("Name", ColumnType::String, false),
        ];
        let id_col = [col("Id", ColumnType::String, false)];
        let cat_cols = [col("ItemClasses", ColumnType::Key, true)];
        let ess_cols = [col("BaseItemType", ColumnType::Key, false)];
        let em_cols = [
            col("Essence", ColumnType::Key, false),
            col("TargetItemCategory", ColumnType::Key, false),
            col("Mod1", ColumnType::Key, false),
            col("Mod2", ColumnType::Key, false),
        ];
        let k = |idx| Value::Key(Some(idx));
        let table = run_essence_tables(
            Game::Poe2,
            "essence-poe2",
            &[
                (
                    "BaseItemTypes",
                    &base_cols,
                    datc64(
                        &base_cols,
                        &[
                            vec![
                                text("Metadata/Items/Currency/CurrencyEssenceLife"),
                                text("Essence of the Body"),
                            ],
                            vec![text("Metadata/Items/Currency/BareEssence"), text("Ignored")],
                        ],
                    )?,
                ),
                (
                    "Mods",
                    &id_col,
                    datc64(
                        &id_col,
                        &[vec![text("IncreasedLife7")], vec![text("IncreasedLife6")]],
                    )?,
                ),
                (
                    "ItemClasses",
                    &id_col,
                    datc64(&id_col, &[vec![text("Helmet")], vec![text("Ring")]])?,
                ),
                (
                    "EssenceTargetItemCategories",
                    &cat_cols,
                    datc64(
                        &cat_cols,
                        &[vec![Value::List(vec![k(0)])], vec![Value::List(vec![k(1)])]],
                    )?,
                ),
                (
                    "Essences",
                    &ess_cols,
                    datc64(&ess_cols, &[vec![k(0)], vec![k(1)]])?,
                ),
                (
                    "EssenceMods",
                    &em_cols,
                    datc64(
                        &em_cols,
                        &[
                            vec![k(0), k(0), k(0), Value::Key(None)],
                            vec![k(0), k(1), Value::Key(None), k(1)],
                        ],
                    )?,
                ),
            ],
        )?;
        assert_eq!(table.len(), 1);
        let entry = &table["Metadata/Items/Currency/CurrencyEssenceLife"];
        assert_eq!(
            entry.mods.get("Helmet").map(String::as_str),
            Some("IncreasedLife7")
        );
        assert_eq!(
            entry.mods.get("Ring").map(String::as_str),
            Some("IncreasedLife6")
        );
        Ok(())
    }
}
