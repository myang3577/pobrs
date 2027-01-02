//! Base classes, ascendancies, and attribute options built from the `PoE` 2 game tables,
//! matching upstream `Export/Scripts/passivetree.lua:590-727`.

use std::collections::BTreeMap;

use pob_game_files::{DatRow, PassiveGraph};

use super::super::super::{
    AscendancyBackground, AscendancyFlavour, AttributeOption, TreeAscendancy, TreeClass,
};
use super::tables::TreeTables;
use crate::extract::tables::{col_bool, col_int, col_key, col_key_list, col_str};

/// Hardcoded attribute option passives: Strength, Dexterity, Intelligence, and Pathfinder
/// Traveller's Wisdom options (Damage, Defences, Cost Efficiency) (`passivetree.lua:691-698`).
const BASE_ATTRIBUTES: &[(u32, &[u32])] = &[
    (26297, &[]),
    (14927, &[]),
    (57022, &[]),
    (46793, &[46454]),
    (44242, &[46454]),
    (5375, &[46454]),
];

pub(super) struct ClassData {
    pub(super) classes: Vec<TreeClass>,
    /// Replaced ascendancy name -> replacement ascendancy name (e.g. `Lich` -> `Abyssal Lich`).
    pub(super) replacements: BTreeMap<String, String>,
    /// Ascendancy internal `Id` -> `distanceTree` for placement.
    pub(super) distances: BTreeMap<String, i32>,
}

/// Builds the base classes and their enabled ascendancies in `psg.roots` order.
pub(super) fn build_classes(psg: &PassiveGraph, tables: &TreeTables) -> Result<ClassData, String> {
    let mut classes = Vec::new();
    let mut replacements = BTreeMap::new();
    let mut distances = BTreeMap::new();

    for &class_start_id in &psg.roots {
        let Some(passive_row) = tables.passive_row(class_start_id) else {
            continue;
        };
        if col_str(passive_row, "Name")?.starts_with("[DNT") {
            continue;
        }
        for char_key in col_key_list(passive_row, "ClassStart")? {
            let Some(character) = tables.characters.row(char_key) else {
                continue;
            };
            let char_name = col_str(character, "Name")?;
            if char_name.starts_with("[DNT") {
                continue;
            }
            let ascendancies =
                build_ascendancies(tables, char_key, &mut replacements, &mut distances)?;
            if ascendancies.is_empty() {
                continue;
            }
            classes.push(TreeClass {
                id: u32::try_from(col_int(character, "IntegerId")?)
                    .map_err(|err| format!("invalid IntegerId for {char_name}: {err}"))?,
                name: char_name.clone(),
                base_str: u32::try_from(col_int(character, "BaseStrength")?)
                    .map_err(|err| err.to_string())?,
                base_dex: u32::try_from(col_int(character, "BaseDexterity")?)
                    .map_err(|err| err.to_string())?,
                base_int: u32::try_from(col_int(character, "BaseIntelligence")?)
                    .map_err(|err| err.to_string())?,
                start_node: Some(class_start_id),
                ascendancies,
                background: Some(AscendancyBackground {
                    x: 0.0,
                    y: 0.0,
                    width: 1500.0,
                    height: 1500.0,
                    image: format!("Classes{char_name}"),
                }),
            });
        }
    }

    Ok(ClassData {
        classes,
        replacements,
        distances,
    })
}

fn build_ascendancies(
    tables: &TreeTables,
    char_key: usize,
    replacements: &mut BTreeMap<String, String>,
    distances: &mut BTreeMap<String, i32>,
) -> Result<Vec<TreeAscendancy>, String> {
    let Some(row_indices) = tables.ascendancies_by_class.get(&char_key) else {
        return Ok(Vec::new());
    };
    let mut ascendancies = Vec::new();
    for &asc_idx in row_indices {
        let Some(asc_row) = tables.ascendancy.row(asc_idx) else {
            continue;
        };
        let asc_name = col_str(asc_row, "Name")?;
        if asc_name.starts_with("[DNT") || col_bool(asc_row, "isDisabled")? {
            continue;
        }
        let internal_id = col_str(asc_row, "Id")?;
        let distance = col_int(asc_row, "distanceTree")?;
        distances.entry(internal_id.clone()).or_insert(distance);

        let replace_name = match col_key(asc_row, "Replace")? {
            Some(replace_key) => {
                let target = tables
                    .ascendancy
                    .row(replace_key)
                    .ok_or_else(|| format!("missing replaced ascendancy row {replace_key}"))?;
                let name = col_str(target, "Name")?;
                replacements.insert(name.clone(), asc_name.clone());
                Some(name)
            }
            None => None,
        };
        ascendancies.push(TreeAscendancy {
            id: asc_name.clone(),
            name: asc_name.clone(),
            internal_id: Some(internal_id),
            node_ascendancy: replace_name,
            background: Some(AscendancyBackground {
                x: 0.0,
                y: 0.0,
                width: 1500.0,
                height: 1500.0,
                image: format!("Classes{asc_name}"),
            }),
            flavour: flavour(asc_row).map_err(|err| format!("{asc_name}: {err}"))?,
        });
    }
    Ok(ascendancies)
}

/// The flavour text of an `Ascendancy` row (`passivetree.lua:597-612`). `None` without a text.
fn flavour(row: DatRow<'_>) -> Result<Option<AscendancyFlavour>, String> {
    let text = col_str(row, "Flavour")?.replace('\r', "");
    if text.trim().is_empty() {
        return Ok(None);
    }
    let (color, rect) = (col_str(row, "FlavourColour")?, col_str(row, "FlavourRect")?);
    let invalid = || format!("invalid flavour color '{color}' or place '{rect}'");
    let color = numbers(&color).ok_or_else(invalid)?;
    let place: Vec<i32> = numbers(&rect).ok_or_else(invalid)?;
    let (&[x, y, width, _], Ok(color)) = (place.as_slice(), color.try_into()) else {
        return Err(invalid());
    };
    Ok(Some(AscendancyFlavour {
        text,
        color,
        x,
        y,
        width: u32::try_from(width).map_err(|_| invalid())?,
    }))
}

/// The numbers of a list with commas or spaces.
fn numbers<T: std::str::FromStr>(text: &str) -> Option<Vec<T>> {
    text.split([',', ' '])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().ok())
        .collect()
}

/// Builds the 6 `PoE` 2 attribute options (`passivetree.lua:691-727`).
pub(super) fn build_attribute_options(tables: &TreeTables) -> Result<Vec<AttributeOption>, String> {
    let mut options = Vec::with_capacity(BASE_ATTRIBUTES.len());
    for &(id, unlocked_by) in BASE_ATTRIBUTES {
        let Some(row) = tables.passive_row(id) else {
            continue;
        };
        let name = col_str(row, "Name")?;
        if name.starts_with("[DNT") {
            continue;
        }
        let icon = tables.passive_icon(row)?;
        let stats = tables.describe_passive_stats(row)?;
        options.push(AttributeOption {
            name,
            stats,
            unlocked_by: unlocked_by.to_vec(),
            icon,
        });
    }
    Ok(options)
}
