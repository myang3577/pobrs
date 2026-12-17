//! Resolve the data location from the application configuration.

use std::fmt::Display;
use std::path::PathBuf;

use pob_workbench::WorkbenchError;
use pob_workbench::bundled_data::{development_data_dir, resource_data_dir};
use tauri::Manager;

pub(crate) fn dir(app: &tauri::App) -> Result<PathBuf, WorkbenchError> {
    resolve(app.config().bundle.active, || app.path().resource_dir())
}

fn resolve<E: Display>(
    release: bool,
    resource_dir: impl FnOnce() -> Result<PathBuf, E>,
) -> Result<PathBuf, WorkbenchError> {
    if !release {
        return Ok(development_data_dir());
    }
    let resources =
        resource_dir().map_err(|err| WorkbenchError::ResourceDirectory(err.to_string()))?;
    Ok(resource_data_dir(&resources))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn development_skips_resource_directory_lookup() -> Result<(), WorkbenchError> {
        let mut asked = false;
        let dir = resolve(false, || {
            asked = true;
            Err("unknown path")
        })?;
        assert_eq!(dir, development_data_dir());
        assert!(!asked);
        Ok(())
    }

    #[test]
    fn release_reports_resource_directory_lookup_failure() {
        let result = resolve(true, || Err("unknown path"));
        assert!(matches!(
            result,
            Err(WorkbenchError::ResourceDirectory(ref reason)) if reason == "unknown path"
        ));
        assert_eq!(
            result.err().map(|err| err.to_string()).as_deref(),
            Some("the app cannot find its resource directory: unknown path")
        );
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
