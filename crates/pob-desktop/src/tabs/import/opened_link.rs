//! Imports the build of a `pob:` or `pob2:` link that a build site sent to the app. As upstream
//! `Main.lua` does at start, the build opens at once with no prompt or progress toast; an error
//! shows as an error toast.

use std::sync::Arc;

use gpui::{App, Context, Entity, EventEmitter, Global, Subscription, Task, Window, WindowId};
use pob_build::ImportTarget;
use pob_session::import::OpenedLinks;
use pob_session::{BuildSession, SessionError};
use rubigo::Toasts;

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
    /// Open the downloaded build in a new tab, or in this window if it still shows only the empty
    /// unmodified startup build.
    Import(ImportRequest),
}

/// Downloads and opens the newest protocol link received at startup or while active.
pub struct OpenedLinkImport {
    session: Entity<SessionController>,
    window: WindowId,
    downloading: bool,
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
            downloading: false,
            task: None,
            _subscriptions: [activation, received],
        };
        importer.take(cx);
        importer
    }

    /// Whether a download runs.
    #[must_use]
    pub const fn is_downloading(&self) -> bool {
        self.downloading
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
        let found = {
            let uri = uri.clone();
            self.session
                .read(cx)
                .query(move |session| session.find_build_link(&uri), cx)
        };
        self.downloading = true;
        self.task = Some(cx.spawn(async move |this, cx| {
            let link = match found.await {
                Ok(Some(link)) => link,
                Ok(None) => {
                    let _ = this.update(cx, |this, _| this.downloading = false);
                    return;
                }
                Err(err) => {
                    let _ = this.update(cx, |this, cx| this.finish_error(&err, cx));
                    return;
                }
            };
            let Ok(downloaded) = this.update(cx, |this, cx| {
                this.session
                    .read(cx)
                    .query(move |session| download(session, &uri), cx)
            }) else {
                return;
            };
            let code = match downloaded.await {
                Ok(code) => code,
                Err(err) => {
                    let _ = this.update(cx, |this, cx| this.finish_error(&err, cx));
                    return;
                }
            };
            let startup_wait = this
                .update(cx, |this, cx| this.wait_for_startup(cx))
                .ok()
                .flatten();
            if let Some((rx, _sub)) = startup_wait {
                let _ = rx.recv().await;
            }
            let _ = this.update(cx, |this, cx| {
                this.downloading = false;
                cx.emit(OpenedLinkEvent::Import(ImportRequest {
                    code,
                    target: ImportTarget::New,
                    import_link: Some(link.link),
                }));
            });
        }));
    }

    /// Waits until startup restores finish so the shell knows whether this window still holds
    /// only the empty startup build.
    fn wait_for_startup(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<(async_channel::Receiver<()>, Subscription)> {
        if !self.session.read(cx).is_loading_startup() {
            return None;
        }
        let (tx, rx) = async_channel::bounded(1);
        let mut tx = Some(tx);
        let sub = cx.observe(&self.session, move |_, session, cx| {
            if !session.read(cx).is_loading_startup()
                && let Some(tx) = tx.take()
            {
                let _ = tx.try_send(());
            }
        });
        Some((rx, sub))
    }

    fn finish_error(&mut self, error: &SessionError, cx: &mut App) {
        self.downloading = false;
        Toasts::add(
            self.window,
            format!("The build link did not open\n{error}"),
            cx,
        );
    }
}
