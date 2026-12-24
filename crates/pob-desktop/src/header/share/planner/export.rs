//! Planner file snapshots and overwrite confirmation.

use gpui::{App, Context, Task};
use pob_build::BuildPlannerText;
use pob_session::SessionError;
use pob_session::library::build_planner::{
    BuildPlannerWrite, PreparedPlannerExport, WrittenFile, loadout_outcome, single_file_outcome,
};

use super::messages::{self, PathForm};
use super::{AUTHOR_PLACEHOLDER, NAME_PLACEHOLDER, PlannerSection, or_placeholder};

/// Which planner files to export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// One file with the selected sets.
    Selected,
    /// One file for each loadout.
    Loadouts,
}

#[derive(Clone)]
struct ExportDestination {
    kind: ExportKind,
    target: String,
    form: PathForm,
}

pub(super) struct PendingExport {
    files: PreparedPlannerExport,
    destination: ExportDestination,
    approved: Vec<WrittenFile>,
}

impl PendingExport {
    fn write(mut self) -> ExportResult {
        let result = self.files.write_approved(
            &self.approved,
            self.destination.kind == ExportKind::Selected,
        );
        if let Ok(BuildPlannerWrite::Existing { files }) = &result {
            self.approved.extend(files.iter().cloned());
        }
        ExportResult {
            result,
            pending: Some(self),
        }
    }
}

struct ExportResult {
    result: Result<BuildPlannerWrite, SessionError>,
    pending: Option<PendingExport>,
}

impl PlannerSection {
    fn planner_text(&self, cx: &App) -> BuildPlannerText {
        let generated_item_text = self
            .session
            .read(cx)
            .build()
            .is_some_and(|b| b.build_planner.generated_item_text);
        BuildPlannerText {
            name: or_placeholder(self.name.read(cx).text(), NAME_PLACEHOLDER),
            author: or_placeholder(self.author.read(cx).text(), AUTHOR_PLACEHOLDER),
            description: self.description.read(cx).text().to_string(),
            generated_item_text,
        }
    }

    /// Exports the selected sets or every loadout. Existing files require confirmation.
    pub fn export(&mut self, kind: ExportKind, cx: &mut Context<Self>) {
        let Some(dir) = Self::dir(cx) else {
            return;
        };
        let text = self.planner_text(cx);
        let path = self.path.clone();
        let sets = self.sets;
        let destination = ExportDestination {
            kind,
            target: self.shown_path(cx),
            form: PathForm::of(self.show_full_path),
        };
        let query = {
            let destination = destination.clone();
            self.session.read(cx).query(
                move |session| {
                    let files = match kind {
                        ExportKind::Selected => {
                            session.prepare_planner_file(&dir, path, &text, sets)
                        }
                        ExportKind::Loadouts => {
                            session.prepare_planner_loadouts(&dir, &path, &text)
                        }
                    }?;
                    Ok(PendingExport {
                        files,
                        destination,
                        approved: Vec::new(),
                    }
                    .write())
                },
                cx,
            )
        };
        self.show_export(query, destination, cx);
    }

    /// Approves the listed conflicts and writes the files of the original request.
    pub fn overwrite(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_export.take() {
            self.message = None;
            let destination = pending.destination.clone();
            let write = cx
                .background_executor()
                .spawn(async move { Ok(pending.write()) });
            self.show_export(write, destination, cx);
            cx.notify();
        }
    }

    fn show_export(
        &mut self,
        work: Task<Result<ExportResult, SessionError>>,
        destination: ExportDestination,
        cx: &mut Context<Self>,
    ) {
        self.action_task = Some(cx.spawn(async move |this, cx| {
            let ExportResult { result, pending } = work.await.unwrap_or_else(|err| ExportResult {
                result: Err(err),
                pending: None,
            });
            let written = matches!(&result, Ok(BuildPlannerWrite::Written { .. }));
            let conflicts = matches!(&result, Ok(BuildPlannerWrite::Existing { .. }));
            let message = match destination.kind {
                ExportKind::Selected => {
                    messages::selected_message(single_file_outcome(result), &destination.target)
                }
                ExportKind::Loadouts => {
                    messages::loadouts_message(loadout_outcome(result), destination.form)
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.message = Some(message);
                this.pending_export = pending.filter(|_| conflicts);
                if written {
                    this.refresh_planner_files(cx);
                }
                cx.notify();
            });
        }));
    }
}
