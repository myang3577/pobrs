//! The file and folder prompts of the system, `Ok(None)` when the user cancels one, and the
//! prompts of a quit ([`quit`]).

pub(crate) mod quit;

use std::future::Future;
use std::path::{Path, PathBuf};

use gpui::{App, PathPromptOptions};
use pob_session::library::upstream::UpstreamFolder;

type Picked = Result<Option<PathBuf>, String>;

fn prompt_for_path(
    prompt: &'static str,
    directories: bool,
    cx: &App,
) -> impl Future<Output = Picked> + 'static {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: !directories,
        directories,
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

/// Asks the user for a file to open.
pub(crate) fn prompt_for_file(
    prompt: &'static str,
    cx: &App,
) -> impl Future<Output = Picked> + 'static {
    prompt_for_path(prompt, false, cx)
}

/// Asks the user for a folder.
pub(crate) fn prompt_for_folder(
    prompt: &'static str,
    cx: &App,
) -> impl Future<Output = Picked> + 'static {
    prompt_for_path(prompt, true, cx)
}

/// Asks the user where to save a file. The prompt starts in `dir` with the name `suggested`.
pub(crate) fn prompt_for_new_file(
    dir: &Path,
    suggested: Option<&str>,
    cx: &App,
) -> impl Future<Output = Picked> + 'static {
    let receiver = cx.prompt_for_new_path(dir, suggested);
    async move {
        receiver
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())
    }
}

/// The upstream folders that an import copies: the upstream folders of both games in the
/// documents folder, or else the folder that the user picks.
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
