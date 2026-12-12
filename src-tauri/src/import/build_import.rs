//! Tauri commands of the import box: "Import to this build", "Import to a new build", and
//! "Import as comparison" of upstream `ImportTab.lua`.

use pob_app::{ImportTarget, import_build_input};
use tauri::State;

use super::BuildImportSummary;
use crate::persist::saved_builds::evaluated_view;
use crate::{BuildView, DesktopState, run_blocking};

/// Name of an imported comparison build in errors, as upstream names it.
const COMPARISON_NAME: &str = "The imported comparison";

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

    /// Calculates a build to compare with the active build. It does not change the active build.
    pub(crate) fn evaluate_build_input(&self, input: &str) -> Result<BuildView, String> {
        let doc = import_build_input(input).map_err(|err| err.to_string())?;
        let bundle = self.compare_bundle(&doc, COMPARISON_NAME)?;
        evaluated_view(&doc, &bundle)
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

#[tauri::command]
pub(crate) async fn evaluate_build_input(
    input: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.evaluate_build_input(&input)).await
}

#[cfg(test)]
mod tests {
    use crate::tests::{POE1_XML, loaded_state, test_state};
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

    #[test]
    fn a_comparison_import_is_calculated_without_a_change_of_the_active_build()
    -> Result<(), Box<dyn std::error::Error>> {
        let state = loaded_state()?;
        let before = state.build_view()?;
        let compared = state.evaluate_build_input(POE1_XML)?;
        assert!(!compared.stats.is_empty());
        assert_eq!(state.build_view()?, before);
        Ok(())
    }
}
