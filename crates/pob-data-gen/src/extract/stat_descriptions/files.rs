//! The `.csd` files that upstream `Export/Scripts/statdesc.lua` exports, by scope name.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::GameFiles;

use crate::extract::descriptions::csd::csd_folder;

/// `statFileList` of `PoE` 1.
const POE1_FILES: [&str; 22] = [
    "active_skill_gem_stat_descriptions",
    "aura_skill_stat_descriptions",
    "banner_aura_skill_stat_descriptions",
    "beam_skill_stat_descriptions",
    "brand_skill_stat_descriptions",
    "curse_skill_stat_descriptions",
    "debuff_skill_stat_descriptions",
    "secondary_debuff_skill_stat_descriptions",
    "gem_stat_descriptions",
    "minion_attack_skill_stat_descriptions",
    "minion_skill_stat_descriptions",
    "minion_spell_skill_stat_descriptions",
    "minion_spell_damage_skill_stat_descriptions",
    "single_minion_spell_skill_stat_descriptions",
    "monster_stat_descriptions",
    "offering_skill_stat_descriptions",
    "skill_stat_descriptions",
    "stat_descriptions",
    "variable_duration_skill_stat_descriptions",
    "buff_skill_stat_descriptions",
    "tincture_stat_descriptions",
    "graft_stat_descriptions",
];

/// `statFileList` of `PoE` 2. `PoE` 2 also exports every file of
/// `Specific_Skill_Stat_Descriptions`.
const POE2_FILES: [&str; 10] = [
    "active_skill_gem_stat_descriptions",
    "advanced_mod_stat_descriptions",
    "gem_stat_descriptions",
    "meta_gem_stat_descriptions",
    "monster_stat_descriptions",
    "passive_skill_aura_stat_descriptions",
    "passive_skill_stat_descriptions",
    "skill_stat_descriptions",
    "stat_descriptions",
    "utility_flask_buff_stat_descriptions",
];

/// The folder of the `PoE` 2 skill files, in the lowercase of the bundle path list.
const POE2_SKILL_FOLDER: &str = "data/statdescriptions/specific_skill_stat_descriptions/";

/// The prefix that a `PoE` 2 parent in a skill folder has (`StatDescriber.lua`, `getScope`).
const POE2_SKILL_PREFIX: &str = "specific_skill_stat_descriptions/";

/// The scope name of an exported file or parent. `PoE` 2 drops the skill folder prefix.
pub(super) fn scope_name(game: Game, name: &str) -> &str {
    match game {
        Game::Poe1 => name,
        Game::Poe2 => name.strip_prefix(POE2_SKILL_PREFIX).unwrap_or(name),
    }
}

/// The path of the `.csd` file of each exported scope.
///
/// # Errors
///
/// Returns an error if the bundle path list does not read.
pub(super) fn scope_files(
    files: &GameFiles,
    game: Game,
) -> Result<BTreeMap<String, String>, String> {
    let folder = csd_folder(game);
    let listed = match game {
        Game::Poe1 => POE1_FILES.as_slice(),
        Game::Poe2 => POE2_FILES.as_slice(),
    };
    let mut scopes: BTreeMap<String, String> = listed
        .iter()
        .map(|name| ((*name).to_owned(), format!("{folder}{name}.csd")))
        .collect();
    if game == Game::Poe2 {
        let paths = files
            .paths()
            .map_err(|err| format!("failed to list the bundle paths: {err}"))?;
        scopes.extend(poe2_skill_scopes(&paths));
    }
    Ok(scopes)
}

/// The `PoE` 2 skill files: `<name>.csd` is the scope `<name>`, and `<folder>/<name>.csd` is the
/// scope `<folder>_<name>`. Upstream reads one folder level and writes the files of the folders
/// last, so they replace a file of the same name.
fn poe2_skill_scopes(paths: &[String]) -> Vec<(String, String)> {
    let mut top = Vec::new();
    let mut nested = Vec::new();
    for path in paths {
        let Some(name) = path
            .strip_prefix(POE2_SKILL_FOLDER)
            .and_then(|rest| rest.strip_suffix(".csd"))
        else {
            continue;
        };
        match name.split_once('/') {
            None => top.push((name.to_owned(), path.clone())),
            Some((dir, file)) if !file.contains('/') => {
                nested.push((format!("{dir}_{file}"), path.clone()));
            }
            Some(_) => {}
        }
    }
    top.into_iter().chain(nested).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_poe2_skill_files_like_upstream() {
        let paths = [
            "data/statdescriptions/specific_skill_stat_descriptions/arc.csd",
            "data/statdescriptions/specific_skill_stat_descriptions/arc/statset_0.csd",
            "data/statdescriptions/specific_skill_stat_descriptions/a/b/c.csd",
            "data/statdescriptions/specific_skill_stat_descriptions/arc.txt",
            "data/statdescriptions/stat_descriptions.csd",
        ]
        .map(str::to_owned);
        let names: Vec<_> = poe2_skill_scopes(&paths)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["arc", "arc_statset_0"]);
        assert_eq!(
            scope_name(Game::Poe2, "specific_skill_stat_descriptions/arc_statset_0"),
            "arc_statset_0"
        );
        assert_eq!(
            scope_name(Game::Poe1, "specific_skill_stat_descriptions/x"),
            "specific_skill_stat_descriptions/x"
        );
    }
}
