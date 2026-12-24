//! A build that the Compare tab could compare with the active build, calculated without an
//! entry in the "Compare with" list.

use pob_build::{BuildError, BuildState};

use crate::library::saved_builds::evaluated_view;
use crate::{BuildSession, BuildView, SessionError};

impl BuildSession {
    /// Calculates build XML or a build code as the Compare tab calculates a compared build. The
    /// compared builds of the session do not change, and the calculation runs outside the state
    /// lock.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not a build, the build belongs to another game than the
    /// active build, the game data is not loaded, or the calculation fails.
    pub fn compared_build_view(&self, input: &str) -> Result<BuildView, SessionError> {
        let (doc, game_data) = {
            let state = self.lock()?;
            let doc = state.read_build_input(input)?.doc;
            let game_data = state.comparison_data(&doc)?;
            (doc, game_data)
        };
        let compared = BuildState::compared_session(doc, game_data.clone())?;
        let doc = compared.active_build().ok_or(BuildError::NoActiveBuild)?;
        evaluated_view(doc, &game_data)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::compared_xml;
    use crate::tests::{POE1_XML, loaded_state, test_state};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn a_compared_build_view_matches_the_compare_tab_and_adds_no_compared_build() -> TestResult {
        let state = loaded_state()?;
        let view = state.compared_build_view(&compared_xml())?;
        assert!(view.evaluated);
        assert_eq!(
            state.compare_view()?.rows,
            [] as [pob_build::ComparedBuildRow; 0]
        );
        let listed = state.add_compared_build(&compared_xml(), "Other")?;
        assert_eq!(listed.build, Some(view));
        Ok(())
    }

    #[test]
    fn a_compared_build_needs_the_game_of_the_active_build_and_its_data() -> TestResult {
        let state = loaded_state()?;
        let poe2 =
            "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\"/></PathOfBuilding2>";
        let error = state.compared_build_view(poe2).err().ok_or("no error")?;
        assert!(error.to_string().contains("cannot compare"), "{error}");
        let unloaded = test_state();
        unloaded.import_build(POE1_XML)?;
        assert!(unloaded.compared_build_view(POE1_XML).is_err());
        Ok(())
    }
}
