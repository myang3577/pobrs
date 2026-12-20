//! Command-line entry point for `pob-data-gen`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pob_core::Game;
use pob_data_gen::assets::export::summarize_manifest;
use pob_data_gen::assets::game_files::GameInstall;
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, export_assets};
use pob_data_gen::constants::{GameConstants, SkillStatMapping};
use pob_data_gen::display::DisplayData;
use pob_data_gen::extract::cli::replace_json_table as replace_table;
use pob_data_gen::game_data::{
    FoulbornModDef, GameDataBundle, RareTemplateDef, UniqueItemDef, parse_mod_runes,
};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::Deserialize;
use serde_json::json;

fn write_json(mut summary: serde_json::Value, out: &mut impl Write) -> Result<(), String> {
    summary.sort_all_objects();
    let text = serde_json::to_string_pretty(&summary)
        .map_err(|err| format!("failed to serialize summary: {err}"))?;
    writeln!(out, "{text}").map_err(|err| format!("failed to write output: {err}"))
}

/// Counts the level rows that have interpolation types: skill levels and stat set levels.
fn count_stat_interpolation_rows(data: &GameDataBundle) -> (usize, usize) {
    let skill_rows = data.skills.iter().flat_map(|s| &s.levels);
    let stat_rows = data
        .skills
        .iter()
        .flat_map(|s| &s.stat_sets)
        .flat_map(|set| &set.levels);
    (
        skill_rows
            .filter(|row| !row.stat_interpolation.is_empty())
            .count(),
        stat_rows
            .filter(|row| !row.stat_interpolation.is_empty())
            .count(),
    )
}

fn inspect_game_data(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let data = GameDataBundle::from_path(path)?;
    let (skill_interpolation_rows, stat_interpolation_rows) = count_stat_interpolation_rows(&data);
    let summary = json!({
        "game": data.game,
        "upstream_commit": data.upstream_commit,
        "base_count": data.bases.len(),
        "weapon_base_count": data.bases.iter().filter(|b| b.weapon.is_some()).count(),
        "armour_base_count": data.bases.iter().filter(|b| b.armor.is_some()).count(),
        "gem_count": data.gems.len(),
        "support_gem_count": data.gems.iter().filter(|g| g.is_support).count(),
        "skill_count": data.skills.len(),
        "support_skill_count": data.skills.iter().filter(|s| s.is_support).count(),
        "skill_level_stat_interpolation_rows": skill_interpolation_rows,
        "stat_level_stat_interpolation_rows": stat_interpolation_rows,
        "mana_multiplier_rows": data
            .skills
            .iter()
            .flat_map(|s| &s.levels)
            .filter(|row| row.mana_multiplier.is_some())
            .count(),
        "gems_with_additional_granted_effects": data
            .gems
            .iter()
            .filter(|g| !g.additional_granted_effect_ids.is_empty())
            .count(),
        "skills_with_stat_map": data
            .skills
            .iter()
            .filter(|s| s.stat_sets.iter().any(|set| !set.stat_map.is_empty()))
            .count(),
        "stat_sets_with_damage_incremental_effectiveness": data
            .skills
            .iter()
            .flat_map(|s| &s.stat_sets)
            .filter(|set| set.damage_incremental_effectiveness.is_some())
            .count(),
        "stat_sets_with_base_flags": data
            .skills
            .iter()
            .flat_map(|s| &s.stat_sets)
            .filter(|set| !set.base_flags.is_empty())
            .count(),
        "stat_map_entries": data
            .skills
            .iter()
            .flat_map(|s| &s.stat_sets)
            .map(|set| set.stat_map.len())
            .sum::<usize>(),
        "skills_with_base_mods": data
            .skills
            .iter()
            .filter(|s| {
                !s.base_mods.is_empty() || s.stat_sets.iter().any(|set| !set.base_mods.is_empty())
            })
            .count(),
        "skills_with_quality_stats": data
            .skills
            .iter()
            .filter(|s| !s.quality_stats.is_empty())
            .count(),
        "skills_with_alt_quality_stats": data
            .skills
            .iter()
            .filter(|s| !s.alt_quality_stats.is_empty())
            .count(),
        "bases_with_spirit": data.bases.iter().filter(|b| b.spirit.is_some()).count(),
        "bases_with_charm_limit": data.bases.iter().filter(|b| b.charm_limit.is_some()).count(),
        "bases_with_quality": data.bases.iter().filter(|b| b.quality.is_some()).count(),
        "rune_count": data.runes.len(),
        "unique_count": data.uniques.len(),
        "bases_with_implicit_mod_types": data
            .bases
            .iter()
            .filter(|b| !b.implicit_mod_types.is_empty())
            .count(),
    });
    write_json(summary, out)
}

/// The parts of a constants file that the summary counts.
#[derive(serde::Deserialize)]
struct ConstantsSummary {
    game: Game,
    upstream_commit: String,
    character_constants: BTreeMap<String, f64>,
    game_constants: BTreeMap<String, f64>,
    monster_constants: BTreeMap<String, f64>,
    monster_tables: BTreeMap<String, Vec<f64>>,
    skill_stat_map: BTreeMap<String, SkillStatMapping>,
}

/// Validates a constants file and writes its summary.
fn inspect_constants(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let data: ConstantsSummary = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid constants in {}: {err}", path.display()))?;
    GameConstants::from_path(data.game, path)?;
    let mods: usize = data.skill_stat_map.values().map(|m| m.mods.len()).sum();
    let group_mods: usize = data
        .skill_stat_map
        .values()
        .flat_map(|m| &m.groups)
        .map(|g| g.mods.len())
        .sum();
    let tables: BTreeMap<&String, usize> = data
        .monster_tables
        .iter()
        .map(|(name, values)| (name, values.len()))
        .collect();
    let summary = json!({
        "game": data.game,
        "upstream_commit": data.upstream_commit,
        "character_constant_count": data.character_constants.len(),
        "game_constant_count": data.game_constants.len(),
        "monster_constant_count": data.monster_constants.len(),
        "monster_table_count": data.monster_tables.len(),
        "monster_table_lengths": tables,
        "skill_stat_count": data.skill_stat_map.len(),
        "skill_stat_mod_count": mods + group_mods,
    });
    write_json(summary, out)
}

fn inspect_tree(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let tree = PassiveTreeData::from_path(path)?;
    let summary = json!({
        "game": tree.game,
        "tree_version": tree.tree_version,
        "class_count": tree.classes.len(),
        "group_count": tree.groups.len(),
        "node_count": tree.nodes.len(),
        "keystone_count": tree.count_kind(NodeKind::Keystone),
        "notable_count": tree.count_kind(NodeKind::Notable),
        "jewel_socket_count": tree.count_kind(NodeKind::JewelSocket),
        "mastery_node_count": tree.count_kind(NodeKind::Mastery),
        "mastery_effect_count": tree.mastery_effects.len(),
    });
    write_json(summary, out)
}

/// Replaces the `runes` table of a game data file with the runes of `ModRunes.lua`.
fn merge_runes(data_path: &Path, runes_path: &Path) -> Result<(), String> {
    let lua = fs::read_to_string(runes_path)
        .map_err(|err| format!("failed to read {}: {err}", runes_path.display()))?;
    replace_table(data_path, "runes", &parse_mod_runes(&lua)?)
}

/// Checks that the text of each unique has its name as the title and its base below it.
fn check_unique_texts(uniques: &[UniqueItemDef]) -> Result<(), String> {
    for unique in uniques {
        let mut header = unique.raw.lines().skip(1);
        let (title, base) = (header.next(), header.next());
        if title != Some(unique.name.as_str()) || base != Some(unique.base_name.as_str()) {
            return Err(format!(
                "the text of unique '{}' ({}) starts with title {title:?} and base {base:?}",
                unique.name, unique.base_name
            ));
        }
    }
    Ok(())
}

/// The output of `export_uniques.lua`.
#[derive(Deserialize)]
struct ItemTemplates {
    uniques: Vec<UniqueItemDef>,
    rares: Vec<RareTemplateDef>,
    #[serde(default)]
    viscera: Vec<RareTemplateDef>,
    foulborn: Vec<FoulbornModDef>,
}

/// Replaces the `uniques`, `rares`, `viscera`, and `foulborn` tables of a game data file with
/// those of `export_uniques.lua`.
/// This completes the file, so it then validates the whole file.
fn merge_uniques(data_path: &Path, uniques_path: &Path) -> Result<usize, String> {
    let bytes = fs::read(uniques_path)
        .map_err(|err| format!("failed to read {}: {err}", uniques_path.display()))?;
    let ItemTemplates {
        uniques,
        rares,
        viscera,
        foulborn,
    } = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid uniques in {}: {err}", uniques_path.display()))?;
    if uniques.is_empty() {
        return Err(format!("no unique in {}", uniques_path.display()));
    }
    check_unique_texts(&uniques)?;
    replace_table(data_path, "uniques", &uniques)?;
    replace_table(data_path, "rares", &rares)?;
    if !viscera.is_empty() {
        replace_table(data_path, "viscera", &viscera)?;
    }
    replace_table(data_path, "foulborn", &foulborn)?;
    GameDataBundle::from_path(data_path)?;
    Ok(uniques.len())
}

fn parse_game(value: &str) -> Result<Game, String> {
    match value {
        "poe1" => Ok(Game::Poe1),
        "poe2" => Ok(Game::Poe2),
        other => Err(format!("unknown game '{other}' (expected poe1 or poe2)")),
    }
}

fn inspect_display(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let data = DisplayData::from_path(path)?;
    let summary = json!({
        "game": data.game,
        "upstream_commit": data.upstream_commit,
        "sidebar_lines": data.sidebar.len(),
        "minion_sidebar_lines": data.minion_sidebar.len(),
        "calc_sections": data.calc_sections.len(),
    });
    write_json(summary, out)
}

fn inspect_assets(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let manifest = GameAssetManifest::from_path(path)?;
    let summary = serde_json::to_value(summarize_manifest(&manifest))
        .map_err(|err| format!("failed to encode summary: {err}"))?;
    write_json(summary, out)
}

/// Parses `<version>=<dir>` arguments: the GGG passive tree export of each tree version.
fn parse_tree_art(args: &[String]) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut tree_art = BTreeMap::new();
    for arg in args {
        let (version, dir) = arg
            .split_once('=')
            .filter(|(version, dir)| !version.is_empty() && !dir.is_empty())
            .ok_or_else(|| format!("invalid tree art '{arg}': expected <version>=<dir>"))?;
        if tree_art
            .insert(version.to_owned(), PathBuf::from(dir))
            .is_some()
        {
            return Err(format!("tree version {version} has more than one tree art"));
        }
    }
    Ok(tree_art)
}

/// Parses `<Content.ggpk or Steam folder> <client-build>`.
fn parse_game_install([install, client_build]: [&str; 2]) -> Result<GameInstall, String> {
    let client_build = client_build
        .parse()
        .map_err(|err| format!("invalid client build '{client_build}': {err}"))?;
    Ok(GameInstall::vendored(PathBuf::from(install), client_build))
}

/// Runs `export-assets`. The arguments after the game install are the tree art.
fn run_export_assets(
    [game_arg, pob_src, raw_json, out_dir, install, client_build]: [&str; 6],
    tree_art: &[String],
    out: &mut impl Write,
) -> Result<(), String> {
    let summary = export_assets(&ExportAssetsConfig {
        game: parse_game(game_arg)?,
        pob_src: PathBuf::from(pob_src),
        raw_json: PathBuf::from(raw_json),
        install: parse_game_install([install, client_build])?,
        tree_art: parse_tree_art(tree_art)?,
        out_dir: PathBuf::from(out_dir),
    })?;
    let val =
        serde_json::to_value(summary).map_err(|err| format!("failed to encode summary: {err}"))?;
    write_json(val, out)
}

fn run_export_item_art(
    [game, install, client_build, out_dir]: [&str; 4],
    out: &mut impl Write,
) -> Result<(), String> {
    use pob_data_gen::item_art::{ItemArtConfig, export_item_art};
    let summary = export_item_art(&ItemArtConfig {
        game: parse_game(game)?,
        install: parse_game_install([install, client_build])?,
        out_dir: PathBuf::from(out_dir),
    })?;
    let val =
        serde_json::to_value(summary).map_err(|err| format!("failed to encode summary: {err}"))?;
    write_json(val, out)
}

fn run_cli(args: &[String], out: &mut impl Write) -> Result<(), String> {
    if let Some(result) = pob_data_gen::extract::cli::dispatch_extract_cli(args) {
        let (summary, failure) = result?;
        write_json(summary, out)?;
        return failure.map_or(Ok(()), Err);
    }
    match args {
        [cmd, path] if cmd == "inspect-tree" => inspect_tree(Path::new(path), out),
        [cmd, path] if cmd == "inspect-game-data" => inspect_game_data(Path::new(path), out),
        [cmd, path] if cmd == "inspect-constants" => inspect_constants(Path::new(path), out),
        [cmd, path] if cmd == "inspect-display" => inspect_display(Path::new(path), out),
        [cmd, path] if cmd == "inspect-assets" => inspect_assets(Path::new(path), out),
        [cmd, data, runes] if cmd == "merge-runes" => {
            merge_runes(Path::new(data), Path::new(runes))
        }
        [cmd, data, uniques] if cmd == "merge-uniques" => {
            let count = merge_uniques(Path::new(data), Path::new(uniques))?;
            write_json(json!({ "unique_count": count }), out)
        }
        [
            cmd,
            game,
            pob_src,
            raw_json,
            out_dir,
            install,
            client_build,
            tree_art @ ..,
        ] if cmd == "export-assets" => run_export_assets(
            [game, pob_src, raw_json, out_dir, install, client_build],
            tree_art,
            out,
        ),
        [cmd, game, install, client_build, out_dir] if cmd == "export-item-art" => {
            run_export_item_art([game, install, client_build, out_dir], out)
        }
        _ => Err(
            "usage: pob-data-gen inspect-tree <tree.json> | inspect-game-data \
                  <game-data.json> | inspect-constants <constants.json> | inspect-display \
                  <display.json> | inspect-assets <manifest.json> | convert-schema <spec.lua> \
                  <out.json> | merge-runes <game-data.json> <ModRunes.lua> | merge-bases \
                  <game-data.json> <bases.json> | merge-extracted-tables <poe1|poe2> <pins.toml> \
                  <install> <game-data.json> | merge-uniques <game-data.json> <uniques.json> | \
                  export-assets <poe1|poe2> <pob-src> <raw-assets.json> <out-assets-dir> \
                  <Content.ggpk or Steam folder> <client-build> \
                  [<tree-version>=<ggg-tree-export>...] | export-item-art <poe1|poe2> \
                  <Content.ggpk or Steam folder> <client-build> <out-items-dir> | export-bases \
                  <poe1|poe2> <install> <client-build> <out-bases.json> | data-parity \
                  <poe1|poe2> <install> <client-build> <upstream-bases.json> <ledger-dir> \
                  <repo-root> | export-mods <poe1|poe2> <install> <client-build> \
                  <out-mods.json> | prepare-extracted-mods <poe1|poe2> <pins.toml> <install> \
                  <out-mods.json> | data-parity-mods <poe1|poe2> <extracted.json> \
                  <upstream.json> <ledger-dir> <repo-root> | data-parity-costs <poe1|poe2> \
                  <install> <client-build> <upstream-costs.json> <ledger-dir> <repo-root> | \
                  data-parity-flavour-text <poe1|poe2> <install> <client-build> \
                  <upstream-flavour-text.json> <ledger-dir> <repo-root> | \
                  prepare-extracted-essence <poe1|poe2> <pins.toml> <install> <out.json> | \
                  data-parity-essence <poe1|poe2> <install> <client-build> \
                  <upstream-essence.json> <ledger-dir> <repo-root> | \
                  prepare-extracted-liquid-emotions <poe1|poe2> <pins.toml> <install> <out.json> | \
                  data-parity-liquid-emotions <poe1|poe2> <install> <client-build> \
                  <upstream-liquid-emotions.json> <ledger-dir> <repo-root>"
                .to_owned(),
        ),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Err(err) = run_cli(&args, &mut io::stdout().lock()) else {
        return ExitCode::SUCCESS;
    };
    let _ = writeln!(io::stderr().lock(), "pob-data-gen error: {err}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_table_replaces_read_only_file_atomically() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = env::temp_dir().join(format!("pob-data-gen-atomic-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let target = dir.join("game-data-poe1.json");
        fs::write(
            &target,
            serde_json::to_string(&json!({
                "game": "poe1"
            }))?,
        )?;
        let mut perms = fs::metadata(&target)?.permissions();
        perms.set_readonly(true);
        fs::set_permissions(&target, perms)?;

        replace_table(&target, "uniques", &Vec::<serde_json::Value>::new())?;

        let temp = target.with_file_name(format!("game-data-poe1.json.{}.tmp", std::process::id()));
        assert!(!temp.exists());
        assert!(fs::read_to_string(&target)?.contains("\"uniques\":[]"));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn unique_text_must_start_with_its_title_and_base() {
        let unique = |raw: &str| UniqueItemDef {
            name: "That Which Was Taken".to_owned(),
            base_name: "Crimson Jewel".to_owned(),
            item_type: "Jewel".to_owned(),
            raw: raw.to_owned(),
            league: None,
            source: None,
            req_level: 0,
            req_str: 0,
            req_dex: 0,
            req_int: 0,
        };
        let good = unique("Rarity: UNIQUE\nThat Which Was Taken\nCrimson Jewel\nLimited to: 1");
        let wrong_title =
            unique("Rarity: UNIQUE\nItem Class: Jewels\nCrimson Jewel\nThat Which Was Taken");
        let wrong_base = unique("Rarity: UNIQUE\nThat Which Was Taken\nLimited to: 1");
        assert_eq!(check_unique_texts(std::slice::from_ref(&good)), Ok(()));
        assert!(
            check_unique_texts(&[good.clone(), wrong_title])
                .is_err_and(|error| error.contains("Item Class: Jewels"))
        );
        assert!(check_unique_texts(&[good, wrong_base]).is_err());
    }

    #[test]
    fn write_json_sorts_object_keys_recursively() -> Result<(), Box<dyn std::error::Error>> {
        let mut out = Vec::new();
        write_json(
            json!({
                "game": "poe1",
                "upstream_commit": "abc",
                "character_constant_count": 3,
                "nested": { "zeta": 1, "alpha": 2 },
            }),
            &mut out,
        )?;
        let text = String::from_utf8(out)?;
        assert_eq!(
            text,
            "{\n  \"character_constant_count\": 3,\n  \"game\": \"poe1\",\n  \"nested\": {\n    \"alpha\": 2,\n    \"zeta\": 1\n  },\n  \"upstream_commit\": \"abc\"\n}\n"
        );
        Ok(())
    }

    #[test]
    fn replace_table_sorts_object_keys_recursively() -> Result<(), Box<dyn std::error::Error>> {
        let dir = env::temp_dir().join(format!("pob-data-gen-sorted-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let target = dir.join("game-data-poe1.json");
        fs::write(&target, r#"{"zeta":1,"game":"poe1"}"#)?;

        let uniques = vec![UniqueItemDef {
            name: "That Which Was Taken".to_owned(),
            base_name: "Crimson Jewel".to_owned(),
            item_type: "Jewel".to_owned(),
            raw: "Rarity: UNIQUE\nThat Which Was Taken\nCrimson Jewel".to_owned(),
            league: None,
            source: None,
            req_level: 0,
            req_str: 0,
            req_dex: 0,
            req_int: 0,
        }];
        replace_table(&target, "uniques", &uniques)?;

        let written = fs::read_to_string(&target)?;
        let _ = fs::remove_dir_all(&dir);
        let game_pos = written.find("\"game\"");
        let uniques_pos = written.find("\"uniques\"");
        let zeta_pos = written.find("\"zeta\"");
        assert!(game_pos < uniques_pos && uniques_pos < zeta_pos);
        let base_pos = written.find("\"base_name\"");
        let name_pos = written.find("\"name\"");
        assert!(base_pos.is_some() && base_pos < name_pos);
        Ok(())
    }
}
