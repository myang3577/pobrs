//! Command-line handler for the tagged tree exporter.

use std::path::Path;

use super::export_tree;
use crate::extract::cli::parse_game;

/// Runs `export-tree` when the command and argument count match.
#[must_use]
pub fn dispatch_tree_export_cli(args: &[String]) -> Option<Result<(), String>> {
    let [
        cmd,
        game,
        version,
        pins,
        data_src,
        input,
        output,
        install @ ..,
    ] = args
    else {
        return None;
    };
    if cmd != "export-tree" || install.len() > 1 {
        return None;
    }
    Some(parse_game(game).and_then(|game| {
        export_tree(
            game,
            version,
            Path::new(pins),
            Path::new(data_src),
            Path::new(input),
            Path::new(output),
            install.first().map(Path::new),
        )
    }))
}
