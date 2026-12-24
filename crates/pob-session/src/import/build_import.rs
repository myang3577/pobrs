//! The import box: a new build, or parts of a build in the open build. "Import as comparison" adds
//! a build to the Compare tab.

use pob_build::{BuildInputKind, BuildPreview, BuildState, OldVersion, SetKind};

use super::BuildImportSummary;
use crate::{BuildSession, BuildView, SessionError};

impl BuildSession {
    /// Imports a new build. `import_link` is the build site link of the input. `old` tells what a
    /// build for another game version does.
    ///
    /// # Errors
    ///
    /// Returns an error if the build cannot be imported.
    pub fn import_new_build(
        &self,
        input: &str,
        import_link: Option<&str>,
        old: OldVersion,
    ) -> Result<BuildImportSummary, SessionError> {
        self.import_locked(&mut *self.lock()?, input, import_link, old)
    }

    /// Imports a new build to `state`, the locked session of `self`.
    pub(crate) fn import_locked(
        &self,
        state: &mut BuildState,
        input: &str,
        import_link: Option<&str>,
        old: OldVersion,
    ) -> Result<BuildImportSummary, SessionError> {
        let import = state.import_new_build(input, import_link, old)?;
        self.remember_last_build(state);
        Ok(import.into())
    }

    /// Adds `parts` of the build in `input` to the active build as new sets, in one undo step.
    /// Puts what the import could not take in `warnings`.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not a build of the game of the active build.
    pub fn import_build_parts(
        &self,
        input: &str,
        parts: &[SetKind],
        warnings: &mut Vec<String>,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| {
            *warnings = state.import_build_parts(input, parts)?;
            Ok(())
        })
    }

    /// Reads what the build in `input` has, without an import.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not a build.
    pub fn preview_build_input(&self, input: &str) -> Result<BuildPreview, SessionError> {
        Ok(self.lock()?.preview_build_input(input)?)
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
    use crate::SessionError;
    use crate::tests::{POE1_XML, test_state};
    use pob_build::BuildInputKind;

    #[test]
    fn an_import_at_a_version_keeps_a_newer_edit() -> Result<(), Box<dyn std::error::Error>> {
        let state = test_state();
        state.import_build(POE1_XML)?;
        let checked = state.revision()?;
        state.update_notes("newer".to_owned())?;
        let edited = state.revision()?;
        assert!(matches!(
            state.import_build_at(POE1_XML, checked),
            Err(SessionError::BuildChanged { current, .. }) if current == edited
        ));
        assert_eq!(state.revision()?, edited);
        state.import_build_at(POE1_XML, edited)?;
        assert!(state.revision()?.generation > edited.generation);
        Ok(())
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
