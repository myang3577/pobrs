//! Tauri commands of the import box: "Import to this build" and "Import to a new build" of
//! upstream `ImportTab.lua`. "Import as comparison" adds a build to the Compare tab.

use pob_app::ImportTarget;
use tauri::State;

use super::BuildImportSummary;
use crate::{DesktopState, run_blocking};

impl DesktopState {
    /// Imports a build to `target`. `import_link` is the build site link of the input.
    pub(crate) fn import_build_to(
        &self,
        input: &str,
        target: ImportTarget,
        import_link: Option<&str>,
    ) -> Result<BuildImportSummary, String> {
        let mut state = self.lock()?;
        let import = state
            .import_build_to(input, target, import_link)
            .map_err(|err| err.to_string())?;
        self.remember_last_build(&state);
        Ok(import.into())
    }
}

#[tauri::command]
pub(crate) async fn import_build(
    input: String,
    target: ImportTarget,
    import_link: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildImportSummary, String> {
    run_blocking(state, move |desktop| {
        desktop.import_build_to(&input, target, import_link.as_deref())
    })
    .await
}

#[cfg(test)]
mod tests {
    use crate::tests::{POE1_XML, test_state};
    use pob_app::ImportTarget;

    #[test]
    fn an_import_to_this_build_needs_a_saved_file() {
        let state = test_state();
        assert!(
            state
                .import_build_to(POE1_XML, ImportTarget::Active, None)
                .is_err()
        );
        assert!(
            state
                .import_build_to(POE1_XML, ImportTarget::New, Some("https://pobb.in/a"))
                .is_ok()
        );
    }
}
