//! The hand-written skill rules of `data-src/<game>/`, which pobrs owns: the skill templates
//! (`skills/*.txt`), the flag and skill type tables (`global.toml`), and the global stat map
//! (`skill_stat_map.json`). The files derive from upstream Path of Building files (MIT, see
//! `data-src/README.md`). A sync ports the upstream changes into them by hand.

mod directives;
mod global;
mod references;
mod stat_entries;
mod stat_map;
mod stat_tags;
#[cfg(test)]
mod tests;
mod unique_json;

use std::path::{Path, PathBuf};

use pob_core::Game;

use crate::rule_tables::{game_dir, read_text};

pub(super) use self::directives::validate_directives;
pub(super) use self::global::GlobalTables;
pub(super) use self::references::validate_references;
pub(in crate::extract) use self::stat_map::StatMap;
pub(super) use self::stat_map::merge as merge_stat_map;

/// The folder of the skill templates of `game` in `data_src`. The skill export runs their
/// directives on the game tables.
pub(super) fn templates_dir(data_src: &Path, game: Game) -> PathBuf {
    game_dir(data_src, game).join("skills")
}

/// Reads the rule file `name` of `game` with `parse`.
fn read_rule_file<T>(
    data_src: &Path,
    game: Game,
    name: &str,
    parse: impl FnOnce(&str) -> Result<T, String>,
) -> Result<T, String> {
    let path = game_dir(data_src, game).join(name);
    parse(&read_text(&path)?).map_err(|err| format!("invalid {}: {err}", path.display()))
}
