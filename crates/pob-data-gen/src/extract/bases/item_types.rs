//! The item class facts of each item type (`ItemClasses`).

use std::collections::{BTreeMap, BTreeSet};

use pob_game_files::DatTable;

use crate::extract::tables::{col_bool, col_str};
use crate::game_data::ItemTypeDef;

/// The `ItemClasses` rows of the extracted bases of each item type.
pub(super) type ClassesByType = BTreeMap<String, BTreeSet<usize>>;

/// Builds the facts of each item type from the item classes of its bases, without the
/// `HiddenItem` class. Returns an error when two classes of an item type have different flags.
pub(super) fn item_types(
    classes_by_type: &ClassesByType,
    item_classes: &DatTable,
) -> Result<BTreeMap<String, ItemTypeDef>, String> {
    let mut out = BTreeMap::new();
    for (item_type, rows) in classes_by_type {
        let mut names = BTreeSet::new();
        let mut flags = None;
        for &row_idx in rows {
            let row = item_classes
                .row(row_idx)
                .ok_or_else(|| format!("no ItemClasses row {row_idx} for {item_type}"))?;
            // Placeholder bases, such as the gamble base `Random One Hand Sword`, have this class.
            if col_str(row, "Id")? == "HiddenItem" {
                continue;
            }
            let row_flags = (
                col_bool(row, "CanBeCorrupted")?,
                col_bool(row, "CanHaveInfluence")?,
            );
            if *flags.get_or_insert(row_flags) != row_flags {
                return Err(format!(
                    "the item classes of {item_type} have different CanBeCorrupted or \
                     CanHaveInfluence flags ({})",
                    col_str(row, "Id")?
                ));
            }
            let name = col_str(row, "Name")?;
            if !name.is_empty() {
                names.insert(name);
            }
        }
        if let Some((can_be_corrupted, can_have_influence)) = flags {
            out.insert(
                item_type.clone(),
                ItemTypeDef {
                    class_names: names.into_iter().collect(),
                    can_be_corrupted,
                    can_have_influence,
                },
            );
        }
    }
    Ok(out)
}
