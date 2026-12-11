//! The game data that ships with the app.

use std::fmt::Display;
use std::path::{Path, PathBuf};

/// The game data directory that ships with the app. A `release` has the data in its resource
/// directory. Any other build uses the exported data of the source checkout.
pub(crate) fn dir<E: Display>(
    release: bool,
    resource_dir: impl FnOnce() -> Result<PathBuf, E>,
) -> Result<PathBuf, String> {
    if !release {
        return Ok(Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/data"));
    }
    resource_dir()
        .map(|dir| dir.join("data"))
        .map_err(|err| format!("the app cannot find its resource directory: {err}"))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    #[test]
    fn a_release_uses_its_resource_directory() {
        let dir = super::dir(true, || Ok::<_, String>(PathBuf::from("resources")));
        assert_eq!(dir, Ok(Path::new("resources").join("data")));

        let missing = super::dir(true, || Err("unknown path"));
        assert_eq!(
            missing,
            Err("the app cannot find its resource directory: unknown path".to_owned())
        );
    }

    #[test]
    fn a_development_build_uses_the_source_checkout_without_the_resource_directory() {
        let mut asked = false;
        let dir = super::dir(false, || {
            asked = true;
            Err("unknown path")
        });
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/data");
        assert_eq!(dir, Ok(checkout));
        assert!(!asked);
    }

    /// `bundle.active` in a Tauri configuration file.
    fn bundle_active(config: &str) -> Result<Option<bool>, serde_json::Error> {
        let config: serde_json::Value = serde_json::from_str(config)?;
        Ok(config["bundle"]["active"].as_bool())
    }

    #[test]
    fn only_the_release_configuration_makes_the_bundle_active() -> Result<(), serde_json::Error> {
        let development = include_str!("../../tauri.conf.json");
        let release = include_str!("../../tauri.release.conf.json");
        assert_eq!(bundle_active(development)?, Some(false));
        assert_eq!(bundle_active(release)?, Some(true));
        Ok(())
    }
}
