//! The folder prompts of the user folder: the folder for all user data, and the upstream folders
//! that an import copies.

use std::future::Future;
use std::path::PathBuf;

use gpui::{App, PathPromptOptions};
use pob_session::library::upstream::UpstreamFolder;

/// Asks the user for a folder with the folder prompt of the system. `Ok(None)` when the user
/// cancels.
pub(crate) fn prompt_for_folder(
    prompt: &'static str,
    cx: &App,
) -> impl Future<Output = Result<Option<PathBuf>, String>> + 'static {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(prompt.into()),
    });
    async move {
        receiver
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())
            .map(|paths| paths.and_then(|paths| paths.into_iter().next()))
    }
}

/// The upstream folders that an import copies: the upstream folders of both games in the
/// documents folder, or else the folder that the user picks. `Ok(None)` when the user cancels.
pub(crate) fn upstream_sources(
    cx: &App,
) -> impl Future<Output = Result<Option<Vec<UpstreamFolder>>, String>> + 'static {
    let detected = std::env::home_dir().map_or_default(|home| UpstreamFolder::detect(&home));
    let prompt = detected.is_empty().then(|| {
        prompt_for_folder(
            "Choose your Path of Building folder (the one containing Builds)",
            cx,
        )
    });
    async move {
        let Some(prompt) = prompt else {
            return Ok(Some(detected));
        };
        Ok(prompt.await?.map(|dir| vec![UpstreamFolder::picked(&dir)]))
    }
}
