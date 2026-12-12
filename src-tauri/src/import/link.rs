//! Tauri commands that download a build from a link to a build site.

use pob_app::BuildLink;
use pob_core::Game;
use serde::Serialize;
use tauri::State;

use super::download::{download_text, https_get};
use crate::{DesktopState, run_blocking};

/// A link to a build that the user must confirm before the app downloads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BuildLinkView {
    /// Name of the build site.
    site: &'static str,
    /// Address that the app will download.
    url: String,
    /// The link of the build page, which a save writes as `importLink`.
    link: String,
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

impl DesktopState {
    /// The game whose build sites apply first.
    fn link_game(&self) -> Result<Game, String> {
        Ok(self.lock()?.active_game())
    }

    /// Returns the build link in pasted text, or `None` when the text is not a link. It does not
    /// use the network.
    pub(crate) fn find_build_link(&self, input: &str) -> Result<Option<BuildLinkView>, String> {
        pob_app::find_build_link(input, self.link_game()?)
            .map(|link| link.map(BuildLinkView::from))
            .map_err(|err| err.to_string())
    }

    /// Downloads the build code of a link. It changes nothing: the UI imports the code like a
    /// pasted one.
    pub(crate) fn download_build_link(&self, input: &str) -> Result<String, String> {
        let link = self
            .find_build_link(input)?
            .ok_or("the text is not a link to a build")?;
        download_text(&link.url, https_get).map_err(|err| format!("{}: {err}", link.site))
    }
}

#[tauri::command]
pub(crate) async fn find_build_link(
    input: String,
    state: State<'_, DesktopState>,
) -> Result<Option<BuildLinkView>, String> {
    run_blocking(state, move |desktop| desktop.find_build_link(&input)).await
}

#[tauri::command]
pub(crate) async fn download_build_link(
    input: String,
    state: State<'_, DesktopState>,
) -> Result<String, String> {
    run_blocking(state, move |desktop| desktop.download_build_link(&input)).await
}

#[cfg(test)]
mod tests {
    use crate::tests::test_state;

    #[test]
    fn a_link_shows_its_site_and_address_before_a_download() -> Result<(), String> {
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
