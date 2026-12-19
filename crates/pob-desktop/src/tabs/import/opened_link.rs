//! Imports the build of a `pob:` or `pob2:` link that a build site sent to the app, as upstream
//! `Main.lua` does at start. Like a pasted link, the download waits for the confirmation.

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Global, Subscription, Task, WeakEntity, Window,
    div, prelude::*, px,
};
use pob_build::ImportTarget;
use pob_session::import::OpenedLinks;
use pob_session::import::link::BuildLinkView;
use rubigo::{Button, Modal, Theme};

use super::ImportRequest;
use crate::session::SessionController;
use crate::widgets::form::error_banner;

/// The protocol links that the operating system sent to the app.
pub struct OpenedLinkQueue(pub OpenedLinks);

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

/// The dialog of an opened link.
enum LinkDialog {
    /// The link is not a link of a build site.
    Failed(String),
    /// The link and the state of its download.
    Found {
        uri: String,
        link: BuildLinkView,
        busy: bool,
        error: Option<String>,
    },
}

/// Asks before downloading the newest protocol link received at startup or while active.
pub struct OpenedLinkImport {
    session: Entity<SessionController>,
    dialog: Option<LinkDialog>,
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
            dialog: None,
            task: None,
            _subscriptions: [activation, received],
        };
        importer.take(cx);
        importer
    }

    /// Whether the dialog is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.dialog.is_some()
    }

    /// Reads the waiting links. As upstream, which reads one link at start, the newest link wins.
    pub fn take(&mut self, cx: &mut Context<Self>) {
        let Some(uri) = cx
            .try_global::<OpenedLinkQueue>()
            .and_then(|queue| queue.0.take().pop())
        else {
            return;
        };
        let query = {
            let uri = uri.clone();
            self.session
                .read(cx)
                .query(move |workbench| workbench.find_build_link(&uri), cx)
        };
        self.task = Some(cx.spawn(async move |this, cx| {
            let found = query.await;
            let _ = this.update(cx, |this, cx| {
                this.dialog = match found {
                    Ok(Some(link)) => Some(LinkDialog::Found {
                        uri,
                        link,
                        busy: false,
                        error: None,
                    }),
                    Ok(None) => return,
                    Err(err) => Some(LinkDialog::Failed(err.to_string())),
                };
                cx.notify();
            });
        }));
    }

    fn download(&mut self, cx: &mut Context<Self>) {
        let Some(LinkDialog::Found {
            uri, busy, error, ..
        }) = self.dialog.as_mut()
        else {
            return;
        };
        *busy = true;
        *error = None;
        let query = {
            let uri = uri.clone();
            self.session
                .read(cx)
                .query(move |workbench| workbench.download_build_link(&uri), cx)
        };
        // Closing the dialog drops the task, so that a later download does not import a build.
        self.task = Some(cx.spawn(async move |this, cx| {
            let downloaded = query.await;
            let _ = this.update(cx, |this, cx| {
                let Some(LinkDialog::Found {
                    link, busy, error, ..
                }) = this.dialog.as_mut()
                else {
                    return;
                };
                *busy = false;
                match downloaded {
                    Ok(code) => {
                        let import_link = Some(link.link.clone());
                        this.dialog = None;
                        cx.emit(OpenedLinkEvent::Import(ImportRequest {
                            code,
                            target: ImportTarget::New,
                            import_link,
                        }));
                    }
                    Err(err) => *error = Some(err.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        self.task = None;
        cx.notify();
    }

    /// The dialog of `this`, which the shell draws over the whole window.
    pub fn dialog(&self, this: &WeakEntity<Self>, cx: &App) -> Option<AnyElement> {
        let close = this.clone();
        let on_close = move |_: &mut Window, cx: &mut App| {
            let _ = close.update(cx, Self::close);
        };
        let modal = match self.dialog.as_ref()? {
            LinkDialog::Failed(message) => Modal::new("opened-link-error", "Open build link")
                .w(px(460.))
                .on_close(on_close)
                .child(error_banner(message.clone())),
            LinkDialog::Found {
                link, busy, error, ..
            } => {
                let download = this.clone();
                let cancel = on_close.clone();
                let label = if *busy { "Downloading…" } else { "Download" };
                Modal::new("opened-link", format!("Import from {}", link.site))
                    .w(px(520.))
                    .on_close(on_close)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .child("Download the build from\u{a0}")
                            .child(
                                div()
                                    .font_family(Theme::get(cx).text.mono_family.clone())
                                    .child(link.url.clone()),
                            )
                            .child("?"),
                    )
                    .when_some(error.clone(), |el, error| el.child(error_banner(error)))
                    .footer(
                        Button::new("opened-link-download", label)
                            .disabled(*busy)
                            .on_click(move |_, _, cx| {
                                let _ = download.update(cx, Self::download);
                            }),
                    )
                    .footer(
                        Button::new("opened-link-cancel", "Cancel")
                            .on_click(move |_, window, cx| cancel(window, cx)),
                    )
            }
        };
        Some(modal.into_any_element())
    }
}
