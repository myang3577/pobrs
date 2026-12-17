//! Download a build from a link to a build site.

use crate::WorkbenchError;

use pob_app::BuildLink;
use pob_core::Game;
use serde::Serialize;

use super::download::{download_text, https_get};
use crate::Workbench;

/// A link to a build that the user must confirm before the app downloads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildLinkView {
    /// Name of the build site.
    pub site: &'static str,
    /// Address that the app will download.
    pub url: String,
    /// The link of the build page, which a save writes as `importLink`.
    pub link: String,
}

impl From<BuildLink> for BuildLinkView {
    fn from(link: BuildLink) -> Self {
        Self {
            site: link.site,
            url: link.url,
            link: link.link,
        }
    }
}

impl Workbench {
    /// The game whose build sites apply first.
    fn link_game(&self) -> Result<Game, WorkbenchError> {
        Ok(self.lock()?.active_game())
    }

    /// Returns the build link in pasted text, or `None` when the text is not a link. It does not
    /// use the network.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the link cannot be parsed.
    pub fn find_build_link(&self, input: &str) -> Result<Option<BuildLinkView>, WorkbenchError> {
        pob_app::find_build_link(input, self.link_game()?)
            .map(|link| link.map(BuildLinkView::from))
            .map_err(WorkbenchError::from)
    }

    /// Downloads the build code of a link. It changes nothing: the UI imports the code like a
    /// pasted one.
    ///
    /// # Errors
    ///
    /// Returns an error if the link is invalid or the download fails.
    pub fn download_build_link(&self, input: &str) -> Result<String, WorkbenchError> {
        let link = self
            .find_build_link(input)?
            .ok_or(WorkbenchError::NotBuildLink)?;
        download_text(&link.url, https_get).map_err(|source| WorkbenchError::Download {
            site: link.site,
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::test_state;

    #[test]
    fn a_link_shows_its_site_and_address_before_a_download()
    -> Result<(), Box<dyn std::error::Error>> {
        let state = test_state();
        let found = state
            .find_build_link("https://pobb.in/abc")?
            .ok_or("expected a link")?;
        assert_eq!(found.site, "pobb.in");
        assert_eq!(found.url, "https://pobb.in/pob/abc");
        assert_eq!(found.link, "https://pobb.in/abc");
        assert_eq!(state.find_build_link("<PathOfBuilding/>")?, None);
        Ok(())
    }

    #[test]
    fn a_text_that_is_not_a_build_site_link_is_not_downloaded() {
        let state = test_state();
        for input in ["<PathOfBuilding/>", "https://example.com/abc"] {
            assert!(state.download_build_link(input).is_err(), "{input}");
        }
    }
}
