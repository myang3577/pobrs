//! Queued serialization of the active build for sharing.

use std::sync::mpsc;

use gpui::{App, Context};
use pob_session::edit::ExportedBuild;

use super::SessionController;
use super::queue::{OpOutput, PendingOp};

/// How an export changes the banners of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExportFeedback {
    /// The export clears the error banner, and a failure shows in it. The user asked for it.
    Banners,
    /// The export keeps the banners. A view refreshes its code without a request of the user.
    Quiet,
}

impl SessionController {
    /// Exports the build after earlier edits. `complete` gets the build revision that the export
    /// belongs to, and the export, or `None` when it failed.
    pub(crate) fn export_for_sharing(
        &mut self,
        feedback: ExportFeedback,
        complete: impl FnOnce(u64, Option<ExportedBuild>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let (send, receive) = mpsc::sync_channel(1);
        let banners = feedback == ExportFeedback::Banners;
        self.enqueue(
            PendingOp {
                work: Box::new(move |session| {
                    let exported = session.export_build()?;
                    let _ = send.try_send(exported);
                    Ok(OpOutput::Unchanged)
                }),
                on_complete: Some(Box::new(move |status, _, cx| {
                    let exported = receive.try_recv().ok();
                    cx.defer(move |cx| complete(status.revision, exported, cx));
                })),
                clear_error: banners,
                error_banner: banners,
                expected_generation: None,
                build_edit: false,
            },
            cx,
        );
    }
}
