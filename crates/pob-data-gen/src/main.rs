//! Command-line entry point for `pob-data-gen`.

use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde_json::json;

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
    let text = serde_json::to_string_pretty(&summary)
        .map_err(|err| format!("failed to serialize summary: {err}"))?;
    writeln!(out, "{text}").map_err(|err| format!("failed to write output: {err}"))
}

fn run_cli(args: &[String], out: &mut impl Write) -> Result<(), String> {
    match args {
        [cmd, path] if cmd == "inspect-tree" => inspect_tree(Path::new(path), out),
        _ => Err("usage: pob-data-gen inspect-tree <tree.json>".to_owned()),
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
