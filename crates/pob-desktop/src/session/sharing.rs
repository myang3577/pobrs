//! Queued serialization of the active build for sharing.

use std::sync::mpsc;

use gpui::{App, Context};
use pob_session::edit::ExportedBuild;

use super::SessionController;
use super::queue::{OpOutput, PendingOp};

impl SessionController {
    /// Exports the build after earlier edits and returns the revision used for serialization.
    pub(crate) fn export_for_sharing(
        &mut self,
        complete: impl FnOnce(u64, ExportedBuild, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        let (send, receive) = mpsc::sync_channel(1);
        self.enqueue(
            PendingOp {
                work: Box::new(move |workbench| {
                    let exported = workbench.export_build()?;
                    let _ = send.try_send(exported);
                    Ok(OpOutput::Unchanged)
                }),
                on_complete: Some(Box::new(move |status, _, cx| {
                    if let Ok(exported) = receive.try_recv() {
                        cx.defer(move |cx| complete(status.revision, exported, cx));
                    }
                })),
                clear_error: true,
                error_banner: true,
                expected_generation: None,
                build_edit: false,
            },
            cx,
        );
    }
}
