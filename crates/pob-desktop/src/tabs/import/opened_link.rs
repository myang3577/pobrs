//! Imports the build of a `pob:` or `pob2:` link that a build site sent to the app. As upstream
//! `Main.lua` does at start, the build opens at once with no prompt; an error shows as a toast.

use std::sync::Arc;

use gpui::{App, Context, Entity, EventEmitter, Global, Subscription, Task, Window, WindowId};
use pob_build::ImportTarget;
use pob_session::import::OpenedLinks;
use pob_session::{BuildSession, SessionError};
use rubigo::{ToastId, Toasts};

use super::ImportRequest;
use crate::session::SessionController;

/// Downloads the build code of a build site link: [`BuildSession::download_build_link`] in the
/// app.
pub type DownloadBuildLink =
    Arc<dyn Fn(&BuildSession, &str) -> Result<String, SessionError> + Send + Sync>;

/// The protocol links that the operating system sent to the app, and the download of their builds.
pub struct OpenedLinkQueue {
    /// The links that wait for a window.
    pub links: OpenedLinks,
    /// Downloads the build of a link.
    pub download: DownloadBuildLink,
}

impl Global for OpenedLinkQueue {}

impl OpenedLinkQueue {
    /// Notifies windows that the operating system delivered links.
    pub fn notify(cx: &mut App) {
        let _ = cx.global_mut::<Self>();
    }
}

/// Events of [`OpenedLinkImport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenedLinkEvent {
    /// Import the downloaded build to a new build.
    Import(ImportRequest),
}

/// Downloads and imports the newest protocol link received at startup or while active.
pub struct OpenedLinkImport {
    session: Entity<SessionController>,
    window: WindowId,
    /// The toast of the running download.
    progress: Option<ToastId>,
    task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<OpenedLinkEvent> for OpenedLinkImport {}

impl OpenedLinkImport {
    /// Creates the importer and reads a link that opened the app.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.take(cx);
            }
        });
        let received = cx.observe_global_in::<OpenedLinkQueue>(window, |this, window, cx| {
            if window.is_window_active() {
                this.take(cx);
            }
        });
        let mut importer = Self {
            session,
            window: window.window_handle().window_id(),
            progress: None,
            task: None,
            _subscriptions: [activation, received],
        };
        importer.take(cx);
        importer
    }

    /// Whether a download runs.
    #[must_use]
    pub const fn is_downloading(&self) -> bool {
        self.progress.is_some()
    }

    /// Reads the waiting links and opens the build of the newest, as upstream, which reads one link
    /// at start. A newer link replaces a running download.
    pub fn take(&mut self, cx: &mut Context<Self>) {
        let Some((uri, download)) = cx.try_global::<OpenedLinkQueue>().and_then(|queue| {
            let uri = queue.links.take().pop()?;
            Some((uri, Arc::clone(&queue.download)))
        }) else {
            return;
        };
        self.end_progress(cx);
        let found = {
            let uri = uri.clone();
            self.session
                .read(cx)
                .query(move |session| session.find_build_link(&uri), cx)
        };
        self.task = Some(cx.spawn(async move |this, cx| {
            let link = match found.await {
                Ok(Some(link)) => link,
                Ok(None) => return,
                Err(err) => {
                    let _ = this.update(cx, |this, cx| this.fail(&err, cx));
                    return;
                }
            };
            let Ok(downloaded) = this.update(cx, |this, cx| {
                let message = format!("Downloading the build from {}…", link.site);
                this.progress = Some(Toasts::add(this.window, message, cx));
                this.session
                    .read(cx)
                    .query(move |session| download(session, &uri), cx)
            }) else {
                return;
            };
            let downloaded = downloaded.await;
            let _ = this.update(cx, |this, cx| {
                this.end_progress(cx);
                match downloaded {
                    Ok(code) => cx.emit(OpenedLinkEvent::Import(ImportRequest {
                        code,
                        target: ImportTarget::New,
                        import_link: Some(link.link),
                    })),
                    Err(err) => this.fail(&err, cx),
                }
            });
        }));
    }

    fn end_progress(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.progress.take() {
            Toasts::remove(id, cx);
        }
    }

    fn fail(&self, error: &SessionError, cx: &mut App) {
        Toasts::add(
            self.window,
            format!("The build link did not open\n{error}"),
            cx,
        );
    }
}
