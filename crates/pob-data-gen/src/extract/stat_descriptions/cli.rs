//! Command-line handlers of the stat description extraction and its data parity.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;

use super::extract_stat_descriptions;
use crate::assets::game_files::GameInstall;
use crate::extract::cli::replace_json_table;
use crate::extract::data_parity::DataParityReport;
use crate::extract::data_parity::stat_descriptions::check_stat_descriptions_parity;
use crate::extract::pins::ExtractedTable;
use crate::stat_descriptions::StatDescriptions;

/// The output of `export_upstream_stat_descriptions.lua`: the scopes of the upstream skills, and
/// the table that upstream's export gives for them.
#[derive(Deserialize)]
struct UpstreamStatDescriptions {
    skill_scopes: BTreeSet<String>,
    stat_descriptions: StatDescriptions,
}

/// Extracts the scopes of the upstream skills from the game install and compares them with
/// upstream's export of the same scopes.
///
/// # Errors
///
/// Returns an error if the game install, the upstream file, or the ledger does not read.
pub(in crate::extract) fn run_stat_descriptions_parity(
    game: Game,
    install: &GameInstall,
    [upstream, ledger, repository]: [&str; 3],
) -> Result<DataParityReport, String> {
    let bytes = fs::read(upstream).map_err(|err| format!("failed to read {upstream}: {err}"))?;
    let upstream: UpstreamStatDescriptions = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid upstream stat descriptions in {upstream}: {err}"))?;
    let open = install.open(game)?;
    let extracted =
        extract_stat_descriptions(game, &open.files, &open.schema, &upstream.skill_scopes)?;
    check_stat_descriptions_parity(
        game,
        &extracted,
        &upstream.stat_descriptions,
        Path::new(ledger),
        Path::new(repository),
    )
}

/// The skills of a game data bundle, with only the fields that choose the scopes.
#[derive(Deserialize)]
struct BundleSkills {
    skills: Vec<SkillScopes>,
}

#[derive(Deserialize)]
struct SkillScopes {
    stat_sets: Vec<StatSetScope>,
}

#[derive(Deserialize)]
struct StatSetScope {
    stat_description_scope: Option<String>,
}

/// The scopes that the skills of a game data bundle use.
fn bundle_skill_scopes(bundle: &[u8]) -> Result<BTreeSet<String>, serde_json::Error> {
    let bundle: BundleSkills = serde_json::from_slice(bundle)?;
    Ok(bundle
        .skills
        .into_iter()
        .flat_map(|skill| skill.stat_sets)
        .filter_map(|set| set.stat_description_scope)
        .collect())
}

/// Replaces the `stat_descriptions` table of a game data bundle with the scopes that its skills
/// use, extracted from the game install. Returns the number of scopes.
///
/// # Errors
///
/// Returns an error if the bundle does not read or the extraction fails.
pub(in crate::extract) fn merge_stat_descriptions(
    game: Game,
    install: &GameInstall,
    data_path: &Path,
) -> Result<usize, String> {
    let bytes = fs::read(data_path)
        .map_err(|err| format!("failed to read {}: {err}", data_path.display()))?;
    let used = bundle_skill_scopes(&bytes)
        .map_err(|err| format!("invalid skills in {}: {err}", data_path.display()))?;
    let open = install.open(game)?;
    let table = extract_stat_descriptions(game, &open.files, &open.schema, &used)?;
    replace_json_table(data_path, ExtractedTable::StatDescriptions.as_str(), &table)?;
    Ok(table.scopes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_scopes_of_every_stat_set() -> Result<(), serde_json::Error> {
        let bundle = br#"{"game":"poe2","skills":[
            {"id":"A","stat_sets":[{"stat_description_scope":"arc"},{"stat_description_scope":null}]},
            {"id":"B","stat_sets":[{"stat_description_scope":"arc"},{"stat_description_scope":"skill_stat_descriptions"}]},
            {"id":"C","stat_sets":[]}
        ]}"#;
        let scopes = bundle_skill_scopes(bundle)?;
        assert_eq!(
            scopes.into_iter().collect::<Vec<_>>(),
            ["arc", "skill_stat_descriptions"]
        );
        Ok(())
    }
}
