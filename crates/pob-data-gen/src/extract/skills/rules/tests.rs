//! The skill rules of the committed `data-src/` read, and the stat map builds the key of the
//! committed `data/`. The skill templates and the flag tables build the skills key only with the
//! game installs (`task data:parity`).

use std::path::{Path, PathBuf};

use pob_core::Game;
use serde_json::Value;

use super::stat_map::StatMap;
use super::{GlobalTables, read_text};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_stat_map_of_data_src_is_the_committed_key() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let path = repo().join(format!("data/constants-{game}.json"));
        let constants: Value =
            serde_json::from_str(&read_text(&path)?).map_err(|err| err.to_string())?;
        let map = StatMap::read(&repo().join("data-src"), game)?.value()?;
        assert_eq!(map, constants["skill_stat_map"], "{game}");
    }
    Ok(())
}

#[test]
fn the_flag_tables_of_data_src_have_the_values_of_upstream() -> Result<(), String> {
    for game in [Game::Poe1, Game::Poe2] {
        let lua = GlobalTables::read(&repo().join("data-src"), game)?.lua();
        assert!(lua.contains("\tSpell = 2,\n"), "{game}");
        assert!(lua.contains("\tMatchAll = 1073741824,\n"), "{game}");
    }
    let lua = GlobalTables::read(&repo().join("data-src"), Game::Poe2)?.lua();
    // `PoE` 2 flags use more than 32 bits.
    assert!(lua.contains("\tWeapon1H = 17179869184,\n"));
    Ok(())
}
