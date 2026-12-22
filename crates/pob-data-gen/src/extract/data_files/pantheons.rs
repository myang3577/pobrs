//! `PoE` 1 pantheon gods and their souls, with the rules of upstream
//! `Export/Scripts/pantheons.lua` that write `Data/Pantheons.lua`.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::DatRow;

use super::load_stat_descriptions;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::descriptions::csd_format::{StatRange, describe_stats};
use crate::extract::tables::{col_bool, col_int_list, col_key_list, col_str};
use crate::game_data::{PantheonDef, PantheonSoulDef};

/// Each god has up to four souls: the god itself and three that upgrade it.
const SOULS: [usize; 4] = [1, 2, 3, 4];

/// The gods that are not disabled, in client order.
pub(super) fn extract(install: &OpenInstall) -> Result<Vec<PantheonDef>, String> {
    if install.game != Game::Poe1 {
        return Err(format!("{} has no pantheon", install.game));
    }
    let layout = read_table(install, "PantheonPanelLayout")?;
    let stats = read_table(install, "Stats")?;
    let (descriptors, lookups) = load_stat_descriptions(install)?;
    let describe = |id: String, value: i32| {
        let value = f64::from(value);
        let stat = HashMap::from([(
            id,
            StatRange {
                min: value,
                max: value,
            },
        )]);
        describe_stats(&descriptors, &stat, &lookups)
            .lines
            .join(" ")
    };
    let mut gods = Vec::new();
    for row in layout.rows() {
        if col_bool(row, "IsDisabled")? {
            continue;
        }
        let mut souls = Vec::new();
        for soul in SOULS {
            let stat_ids = col_key_list(row, &format!("Effect{soul}StatsKey"))?
                .into_iter()
                .map(|key| {
                    stats
                        .row(key)
                        .ok_or_else(|| format!("missing Stats row {key}"))
                        .and_then(|stat| col_str(stat, "Id"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            if stat_ids.is_empty() {
                continue;
            }
            let values = col_int_list(row, &format!("Effect{soul}Values"))?;
            let lines = stat_ids
                .into_iter()
                .zip(values)
                .map(|(id, value)| describe(id, value))
                .collect();
            souls.push(PantheonSoulDef {
                name: col_str(row, &format!("GodName{soul}"))?,
                lines,
            });
        }
        gods.push(god(row, souls)?);
    }
    Ok(gods)
}

fn god(row: DatRow<'_>, souls: Vec<PantheonSoulDef>) -> Result<PantheonDef, String> {
    let id = col_str(row, "Id")?;
    if souls.is_empty() {
        return Err(format!("pantheon god {id} has no soul"));
    }
    Ok(PantheonDef {
        id,
        major: col_bool(row, "IsMajorGod")?,
        souls,
    })
}
