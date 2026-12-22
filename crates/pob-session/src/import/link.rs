//! Download a build from a link to a build site.

use crate::SessionError;

use pob_build::{BuildLink, BuildLinkSource};
use pob_core::Game;

use super::download::download_text;
use super::mobalytics::{PageBuild, download_page};
use super::transport::https_request;
use crate::BuildSession;

/// A link to a build on a build site and the address of its build code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildLinkView {
    /// Name of the build site.
    pub site: &'static str,
    /// Where the app will get the build.
    pub source: BuildLinkSource,
    /// The link of the build page, which a save writes as `importLink`.
    pub link: String,
}

impl From<BuildLink> for BuildLinkView {
    fn from(link: BuildLink) -> Self {
        Self {
            site: link.site,
            source: link.source,
            link: link.link,
        }
    }
}

impl BuildSession {
    /// The game whose build sites apply first.
    fn link_game(&self) -> Result<Game, SessionError> {
        Ok(self.lock()?.active_game())
    }

    /// Returns the build link in pasted text, or `None` when the text is not a link. It does not
    /// use the network.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the link cannot be parsed.
    pub fn find_build_link(&self, input: &str) -> Result<Option<BuildLinkView>, SessionError> {
        pob_build::find_build_link(input, self.link_game()?)
            .map(|link| link.map(BuildLinkView::from))
            .map_err(SessionError::from)
    }

    /// Downloads the build of a link: a build code, or build planner files. It changes nothing: the
    /// UI imports the text like a pasted one.
    ///
    /// # Errors
    ///
    /// Returns an error if the link is invalid or the download fails.
    pub fn download_build_link(&self, input: &str) -> Result<String, SessionError> {
        let link = self
            .find_build_link(input)?
            .ok_or(SessionError::NotBuildLink)?;
        let error = |site| move |source| SessionError::Download { site, source };
        let code_at = |site, url: &str| download_text(url, https_request).map_err(error(site));
        match &link.source {
            BuildLinkSource::Code(url) => code_at(link.site, url),
            BuildLinkSource::Mobalytics(page) => {
                match download_page(page, &link.link, https_request).map_err(error(link.site))? {
                    PageBuild::Code(text) | PageBuild::PlannerFiles(text) => Ok(text),
                    PageBuild::CodeAt { site, url } => code_at(site, &url),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_build::BuildLinkSource;

    use crate::tests::test_state;

    #[test]
    fn a_link_shows_its_site_and_address_before_a_download()
    -> Result<(), Box<dyn std::error::Error>> {
        let state = test_state();
        let found = state
            .find_build_link("https://pobb.in/abc")?
            .ok_or("expected a link")?;
        assert_eq!(found.site, "pobb.in");
        assert_eq!(
            found.source,
            BuildLinkSource::Code("https://pobb.in/pob/abc".to_owned())
        );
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
