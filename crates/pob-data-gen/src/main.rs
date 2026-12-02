//! Command-line entry point for `pob-data-gen`.

use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde_json::json;

fn write_json(summary: &serde_json::Value, out: &mut impl Write) -> Result<(), String> {
    let text = serde_json::to_string_pretty(summary)
        .map_err(|err| format!("failed to serialize summary: {err}"))?;
    writeln!(out, "{text}").map_err(|err| format!("failed to write output: {err}"))
}

fn inspect_game_data(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let data = GameDataBundle::from_path(path)?;
    let summary = json!({
        "game": data.game,
        "upstream_commit": data.upstream_commit,
        "base_count": data.bases.len(),
        "weapon_base_count": data.bases.iter().filter(|b| b.weapon.is_some()).count(),
        "armour_base_count": data.bases.iter().filter(|b| b.armour.is_some()).count(),
        "gem_count": data.gems.len(),
        "support_gem_count": data.gems.iter().filter(|g| g.is_support).count(),
        "skill_count": data.skills.len(),
        "support_skill_count": data.skills.iter().filter(|s| s.is_support).count(),
    });
    write_json(&summary, out)
}

fn inspect_constants(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let data = GameConstantsBundle::from_path(path)?;
    let mods: usize = data.skill_stat_map.values().map(|m| m.mods.len()).sum();
    let group_mods: usize = data
        .skill_stat_map
        .values()
        .flat_map(|m| &m.groups)
        .map(|g| g.mods.len())
        .sum();
    let tables: serde_json::Map<String, serde_json::Value> = data
        .monster_tables
        .iter()
        .map(|(name, values)| (name.clone(), json!(values.len())))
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
    write_json(&summary, out)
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
    });
    write_json(&summary, out)
}

fn run_cli(args: &[String], out: &mut impl Write) -> Result<(), String> {
    match args {
        [cmd, path] if cmd == "inspect-tree" => inspect_tree(Path::new(path), out),
        [cmd, path] if cmd == "inspect-game-data" => inspect_game_data(Path::new(path), out),
        [cmd, path] if cmd == "inspect-constants" => inspect_constants(Path::new(path), out),
        _ => Err(
            "usage: pob-data-gen inspect-tree <tree.json> | inspect-game-data \
                  <game-data.json> | inspect-constants <constants.json>"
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
