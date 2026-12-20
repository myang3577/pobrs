//! Fixed `PoE 2` passive tree connector prefixes and static orbit images from
//! `data-src/poe2/tree/connectors.toml` and `data-src/poe2/tree/orbits/` (ported from upstream
//! `src/Export/Scripts/passivetree_ggg.lua`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::assets::export::copy_file;

/// Orbit connector images and `connectionArt` prefixes of one `PoE 2` tree version.
pub(super) struct TreeConnectors {
    pub(super) images: BTreeMap<String, String>,
    pub(super) connection_art: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectorsFile {
    connection_art: BTreeMap<String, String>,
    orbits: BTreeMap<String, String>,
}

/// Loaded `PoE 2` connector table and orbit image directory.
pub(super) struct Poe2Connectors {
    orbits_dir: PathBuf,
    connection_art: BTreeMap<String, String>,
    orbits: BTreeMap<String, String>,
}

fn check_file_name(key: &str, file_name: &str) -> Result<(), String> {
    let mut components = Path::new(file_name).components();
    let is_single_name = matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    );
    if !is_single_name {
        return Err(format!(
            "invalid PoE 2 orbit file name '{file_name}' for '{key}'"
        ));
    }
    Ok(())
}

impl Poe2Connectors {
    /// Reads and validates `<data_src>/poe2/tree/connectors.toml`.
    pub(super) fn load(data_src: &Path) -> Result<Self, String> {
        let tree_dir = data_src.join("poe2/tree");
        let path = tree_dir.join("connectors.toml");
        let text = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let parsed: ConnectorsFile = toml::from_str(&text)
            .map_err(|err| format!("failed to parse {}: {err}", path.display()))?;
        for required in ["default", "ascendancy"] {
            if parsed
                .connection_art
                .get(required)
                .is_none_or(String::is_empty)
            {
                return Err(format!(
                    "{}: [connection_art] must define non-empty '{required}'",
                    path.display()
                ));
            }
        }
        if parsed.orbits.is_empty() {
            return Err(format!("{}: [orbits] must not be empty", path.display()));
        }
        for (key, file_name) in &parsed.orbits {
            check_file_name(key, file_name)?;
        }
        Ok(Self {
            orbits_dir: tree_dir.join("orbits"),
            connection_art: parsed.connection_art,
            orbits: parsed.orbits,
        })
    }

    /// Copies the static orbit `PNG` files into `out_dir/tree/<version>/orbits/` and builds the
    /// manifest connector entry for `version`.
    pub(super) fn export_version(
        &self,
        version: &str,
        out_dir: &Path,
    ) -> Result<TreeConnectors, String> {
        let mut images = BTreeMap::new();
        for (key, file_name) in &self.orbits {
            let src = self.orbits_dir.join(file_name);
            if !src.is_file() {
                return Err(format!("missing PoE 2 orbit image {}", src.display()));
            }
            let rel_path = format!("tree/{version}/orbits/{file_name}");
            copy_file(&src, &out_dir.join(&rel_path))?;
            images.insert(key.clone(), rel_path);
        }
        Ok(TreeConnectors {
            images,
            connection_art: self.connection_art.clone(),
        })
    }
}
