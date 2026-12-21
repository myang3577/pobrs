//! The Atlas Masters (`AtlasClassPassiveClasses`) and their keystones (`AtlasClassPassives`).

use super::super::super::atlas::{AtlasMaster, AtlasMasterKeystone};
use super::tables::{StatHolder, Tables, clean_text};
use crate::assets::game_files::{OpenInstall, key, keys, read_table, text};
use crate::extract::tables::{col_int, col_int_list};

pub(super) fn build(install: &OpenInstall, tables: &Tables) -> Result<Vec<AtlasMaster>, String> {
    let keystone_rows = read_table(install, "AtlasClassPassives")?;
    let mut masters = Vec::new();
    for row in read_table(install, "AtlasClassPassiveClasses")?.rows() {
        let id = text(row, "Id")?;
        let mut keystones = Vec::new();
        for keystone in keystone_rows.rows() {
            if key(keystone, "Class")? == Some(row.index()) {
                keystones.push(
                    master_keystone(tables, keystone)
                        .map_err(|err| format!("atlas master {id}: {err}"))?,
                );
            }
        }
        // The `None` row is the choice of no Master.
        if keystones.is_empty() {
            continue;
        }
        keystones.sort_by_key(|keystone| keystone.row);
        let points = u32::try_from(col_int(row, "MaxPoints")?)
            .map_err(|err| format!("atlas master {id} has invalid points: {err}"))?;
        masters.push(AtlasMaster {
            name: id.clone(),
            description: clean_text(&text(row, "Description")?),
            id,
            points,
            keystones,
        });
    }
    Ok(masters)
}

fn master_keystone(
    tables: &Tables,
    row: pob_game_files::DatRow<'_>,
) -> Result<AtlasMasterKeystone, String> {
    let id = text(row, "Id")?;
    let row_number = u32::try_from(col_int(row, "Row")?)
        .map_err(|err| format!("keystone {id} has an invalid row: {err}"))?;
    let stats = tables
        .stat_lines(
            StatHolder::Passive,
            &keys(row, "Stats")?,
            &col_int_list(row, "StatValues")?,
        )
        .map_err(|err| format!("keystone {id}: {err}"))?;
    Ok(AtlasMasterKeystone {
        name: clean_text(&text(row, "Name")?),
        row: row_number,
        stats,
        flavor_text: clean_text(&text(row, "FlavourText")?),
        icon: text(row, "KeystoneArt")?,
        icon_active: text(row, "KeystoneArtActive")?,
        id,
    })
}
