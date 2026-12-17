//! Resolve the data location from the application configuration.

use std::path::PathBuf;

use pob_workbench::WorkbenchError;
use pob_workbench::bundled_data::{development_data_dir, resource_data_dir};
use tauri::Manager;

pub(crate) fn dir(app: &tauri::App) -> Result<PathBuf, WorkbenchError> {
    if app.config().bundle.active {
        let resources = app
            .path()
            .resource_dir()
            .map_err(|err| WorkbenchError::ResourceDirectory(err.to_string()))?;
        Ok(resource_data_dir(&resources))
    } else {
        Ok(development_data_dir())
    }
}

#[cfg(test)]
mod tests {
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
