//! The save folder's planner files, with actions to import a tree or skill set.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use gpui::{Context, IntoElement, div, prelude::*, px};
use pob_build::PlannerImport;
use rubigo::{Button, SelectEntry};

use super::PlannerSection;
use super::messages::{PlannerMessage, directory};
use crate::session::EditOutcome;
use crate::widgets::form::{actions_row, with_tooltip};

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("build"))
        })
        .filter(|path| path.is_file())
        .collect();
    files.sort_by_cached_key(|path| {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    files
}

impl PlannerSection {
    pub(super) fn refresh_planner_files(&mut self, cx: &mut Context<Self>) {
        let dir = if directory(&self.path) == "." {
            Self::dir(cx).map_or_else(|| PathBuf::from("."), PathBuf::from)
        } else {
            PathBuf::from(directory(&self.path))
        };
        let load = cx
            .background_executor()
            .spawn(async move { files_in(&dir) });
        self.import_files_task = Some(cx.spawn(async move |this, cx| {
            let files = load.await;
            let _ = this.update(cx, |this, cx| this.set_import_files(files, cx));
        }));
    }

    pub(super) fn set_import_files(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let current = self.selected_import(cx);
        let selected = current
            .and_then(|path| files.iter().position(|file| file == path))
            .or_else(|| (!files.is_empty()).then_some(0));
        let entries = files
            .iter()
            .map(|path| {
                SelectEntry::option(
                    path.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .collect();
        self.import_files = files;
        self.import_select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(selected, cx);
        });
        cx.notify();
    }

    fn selected_import(&self, cx: &Context<Self>) -> Option<&PathBuf> {
        self.import_select
            .read(cx)
            .selected_index()
            .and_then(|index| self.import_files.get(index))
    }

    fn import_set(&mut self, kind: PlannerImport, cx: &mut Context<Self>) {
        let Some(path) = self.selected_import(cx).cloned() else {
            return;
        };
        let (send, receive) = mpsc::channel();
        let section = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            session.run_edit_then(
                move |session| {
                    let mut warnings = Vec::new();
                    let view = session.import_planner_file(&path, kind, &mut warnings)?;
                    let _ = send.send(warnings);
                    Ok(view)
                },
                move |outcome, _, cx| {
                    let message =
                        import_message(kind, outcome, &receive.try_recv().unwrap_or_default());
                    if let Some(message) = message {
                        let _ = section.update(cx, |this, cx| {
                            this.message = Some(message);
                            this.pending_export = None;
                            cx.notify();
                        });
                    }
                },
                cx,
            );
        });
    }

    pub(super) fn render_imports(&self, cx: &Context<Self>) -> impl IntoElement {
        let empty = self.import_files.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .mt(px(12.))
            .child("Import a passive tree or skills from a .build file in the save folder:")
            .child(
                actions_row()
                    .child(with_tooltip(
                        "planner-import-file-tip",
                        ".build files in the save folder",
                        div().w(px(360.)).child(self.import_select.clone()),
                    ))
                    .child(
                        Button::new("planner-import-refresh", "Refresh")
                            .on_click(cx.listener(|this, _, _, cx| this.refresh_planner_files(cx))),
                    )
                    .child(with_tooltip(
                        "planner-import-tree-tip",
                        "Adds the file's passive tree to this build as a new tree.",
                        Button::new("planner-import-tree", "Import Tree")
                            .disabled(empty)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.import_set(PlannerImport::Tree, cx);
                            })),
                    ))
                    .child(with_tooltip(
                        "planner-import-skills-tip",
                        "Adds the file's skills to this build as a new skill set.",
                        Button::new("planner-import-skills", "Import Skills")
                            .disabled(empty)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.import_set(PlannerImport::Skills, cx);
                            })),
                    )),
            )
    }
}

fn import_message(
    kind: PlannerImport,
    result: EditOutcome,
    warnings: &[String],
) -> Option<PlannerMessage> {
    match result {
        EditOutcome::Applied if !warnings.is_empty() => Some(PlannerMessage {
            title: match kind {
                PlannerImport::Tree => "Tree Import",
                PlannerImport::Skills => "Skill Import",
            },
            text: warnings.join("\n"),
            is_error: false,
        }),
        EditOutcome::Failed(text) => Some(PlannerMessage {
            title: "Import Error",
            text,
            is_error: true,
        }),
        EditOutcome::Applied | EditOutcome::Dropped => None,
    }
}
