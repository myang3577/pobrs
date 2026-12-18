//! Locate the game data that ships with the desktop app.

use std::path::{Path, PathBuf};

/// Returns the exported game data directory in the source checkout.
#[must_use]
pub fn development_data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// Returns the exported game data directory in the supplied bundle resources.
#[must_use]
pub fn resource_data_dir(resource_dir: &Path) -> PathBuf {
    resource_dir.join("data")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_uses_its_resource_directory() {
        assert_eq!(
            resource_data_dir(Path::new("resources")),
            Path::new("resources/data")
        );
    }

    #[test]
    fn development_uses_the_workspace_data_directory() -> Result<(), Box<dyn std::error::Error>> {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("workspace")?;
        assert_eq!(
            development_data_dir(),
            workspace.join("crates/pob-workbench/../../data")
        );
        assert!(workspace.join("Cargo.toml").is_file());
        Ok(())
    }
}
