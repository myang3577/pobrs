//! Command-line handler for the passive and Atlas tree exporters.

use std::path::Path;
use std::str::FromStr;

use super::super::atlas::AtlasVariant;
use super::{export_poe1_atlas_tree, export_poe1_tree, export_poe2_atlas_tree, export_poe2_tree};

/// Runs `export-tree` or `export-atlas-tree` when the command and argument count match.
#[must_use]
pub fn dispatch_tree_export_cli(args: &[String]) -> Option<Result<(), String>> {
    match args {
        [cmd, game, version, variant, pins, input, output]
            if cmd == "export-atlas-tree" && game == "poe1" =>
        {
            Some(AtlasVariant::from_str(variant).and_then(|variant| {
                export_poe1_atlas_tree(
                    version,
                    variant,
                    Path::new(pins),
                    Path::new(input),
                    Path::new(output),
                )
            }))
        }
        [cmd, game, version, pins, install, output]
            if cmd == "export-atlas-tree" && game == "poe2" =>
        {
            Some(export_poe2_atlas_tree(
                version,
                Path::new(pins),
                Path::new(install),
                Path::new(output),
            ))
        }
        [cmd, game, version, pins, data_src, input, output]
            if cmd == "export-tree" && game == "poe1" =>
        {
            Some(export_poe1_tree(
                version,
                Path::new(pins),
                Path::new(data_src),
                Path::new(input),
                Path::new(output),
            ))
        }
        [cmd, game, version, pins, install, output] if cmd == "export-tree" && game == "poe2" => {
            Some(export_poe2_tree(
                version,
                Path::new(pins),
                Path::new(install),
                Path::new(output),
            ))
        }
        _ => None,
    }
}
