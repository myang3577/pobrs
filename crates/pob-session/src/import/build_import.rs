//! The import box: "Import to this build" and "Import to a new build" of
//! upstream `ImportTab.lua`. "Import as comparison" adds a build to the Compare tab.

use crate::SessionError;

use pob_build::{BuildInputKind, ImportTarget, OldVersion};

use super::BuildImportSummary;
use crate::BuildSession;

impl BuildSession {
    /// Imports a build to `target`. `import_link` is the build site link of the input. `old`
    /// tells what a build for another game version does.
    ///
    /// # Errors
    ///
    /// Returns an error if the build cannot be imported into the selected target.
    pub fn import_build_to(
        &self,
        input: &str,
        target: ImportTarget,
        import_link: Option<&str>,
        old: OldVersion,
    ) -> Result<BuildImportSummary, SessionError> {
        let mut state = self.lock()?;
        let import = state.import_build_to(input, target, import_link, old)?;
        self.remember_last_build(&state);
        Ok(import.into())
    }

    /// Tells what the text of an import box is, as the box shows while the user types.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn check_build_input(&self, input: &str) -> Result<BuildInputKind, SessionError> {
        let game = self.lock()?.active_game();
        Ok(pob_build::check_build_input(input, game))
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::{POE1_XML, test_state};
    use pob_build::{BuildInputKind, ImportTarget, OldVersion};

    #[test]
    fn an_import_to_this_build_needs_a_saved_file() {
        let state = test_state();
        assert!(
            state
                .import_build_to(POE1_XML, ImportTarget::Active, None, OldVersion::Convert)
                .is_err()
        );
        assert!(
            state
                .import_build_to(
                    POE1_XML,
                    ImportTarget::New,
                    Some("https://pobb.in/a"),
                    OldVersion::Convert,
                )
                .is_ok()
        );
    }

    #[test]
    fn the_import_box_check_reads_the_site_of_a_link() -> Result<(), Box<dyn std::error::Error>> {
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
