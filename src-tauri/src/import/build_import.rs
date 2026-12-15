//! Tauri commands of the import box: "Import to this build" and "Import to a new build" of
//! upstream `ImportTab.lua`. "Import as comparison" adds a build to the Compare tab.

use pob_app::{BuildInputKind, ImportTarget};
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

    /// Tells what the text of an import box is, as the box shows while the user types.
    pub(crate) fn check_build_input(&self, input: &str) -> Result<BuildInputKind, String> {
        let game = self.lock()?.active_game();
        Ok(pob_app::check_build_input(input, game))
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
pub(crate) async fn check_build_input(
    input: String,
    state: State<'_, DesktopState>,
) -> Result<BuildInputKind, String> {
    run_blocking(state, move |desktop| desktop.check_build_input(&input)).await
}

#[cfg(test)]
mod tests {
    use crate::tests::{POE1_XML, test_state};
    use pob_app::{BuildInputKind, ImportTarget};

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
    fn the_import_box_check_reads_the_site_of_a_link() -> Result<(), String> {
        let state = test_state();
        assert_eq!(
            state.check_build_input("https://pobb.in/abc")?,
            BuildInputKind::Link {
                site: "pobb.in",
                link: "https://pobb.in/abc".to_owned(),
            }
        );
        assert_eq!(
            state.check_build_input("not a build!")?,
            BuildInputKind::Invalid
        );
        Ok(())
    }
}
