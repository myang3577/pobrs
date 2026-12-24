//! Writes the build planner files to the folder of the game, and what became of them.

use std::path::Path;

use gpui::{App, Context};
use pob_build::BuildPlannerText;
use pob_session::SessionError;
use pob_session::library::build_planner::{BuildPlannerWrite, PlannerExport, PlannerExportKind};

use super::{AUTHOR_PLACEHOLDER, BuildPlannerDir, PlannerSection, folder};
use crate::windows::prompts::prompt_for_folder;

/// The result of the last action of the section.
pub(super) enum Status {
    Sending,
    /// The game has the files now.
    Sent {
        count: usize,
        /// The name of the folder, when it is not the default one.
        folder: Option<String>,
    },
    /// Files with the same names exist, and the user must answer.
    Existing(PendingExport),
    /// There is no folder at the path. A folder that the user chooses gets the files of `retry`.
    NoFolder {
        folder: Option<String>,
        retry: Option<PlannerExportKind>,
    },
    /// The game does not get the build. Another folder can help when it has a `retry`.
    Failed {
        message: String,
        retry: Option<PlannerExportKind>,
    },
}

/// An export that waits for the answer to the overwrite question.
pub(super) struct PendingExport {
    export: PlannerExport,
    kind: PlannerExportKind,
    /// The name of the folder, when it is not the default one.
    folder: Option<String>,
    /// The files that the question names, and the files of earlier questions.
    approved: Vec<String>,
    existing: Vec<String>,
}

/// The last part of a path.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl Status {
    /// What the section tells the user.
    pub(super) fn text(&self) -> String {
        match self {
            Self::Sending => "Sending\u{2026}".to_owned(),
            Self::Sent { count, folder } => {
                let builds = match count {
                    1 => String::new(),
                    count => format!(" {count} builds"),
                };
                let place = folder
                    .as_ref()
                    .map_or_else(String::new, |name| format!(" to \u{201c}{name}\u{201d}"));
                format!("Sent{builds}{place}. Now open the Build Planner in the game.")
            }
            Self::Existing(pending) => match pending.existing.as_slice() {
                [file] => format!(
                    "The game already has \u{201c}{}\u{201d}. Replace it?",
                    file_name(file)
                ),
                files => {
                    let names: Vec<_> = files.iter().map(|file| file_name(file)).collect();
                    format!(
                        "The game already has these files. Replace them?\n{}",
                        names.join("\n")
                    )
                }
            },
            Self::NoFolder {
                folder: Some(folder),
                ..
            } => format!("Couldn\u{2019}t find the planner folder of the game:\n{folder}"),
            Self::NoFolder { folder: None, .. } => {
                "Couldn\u{2019}t find the planner folder of the game.".to_owned()
            }
            Self::Failed { message, .. } => message.clone(),
        }
    }

    pub(super) const fn is_error(&self) -> bool {
        matches!(self, Self::NoFolder { .. } | Self::Failed { .. })
    }

    /// Whether another folder can help.
    pub(super) const fn wants_folder(&self) -> bool {
        matches!(
            self,
            Self::NoFolder { .. } | Self::Failed { retry: Some(_), .. }
        )
    }
}

impl PendingExport {
    /// Writes the files that the user approved.
    fn write(mut self) -> Status {
        match self.export.write(&self.approved) {
            BuildPlannerWrite::NoFolder => Status::NoFolder {
                folder: Some(self.export.folder().display().to_string()),
                retry: Some(self.kind),
            },
            BuildPlannerWrite::Existing(files) => {
                self.approved.extend(files.iter().cloned());
                self.existing = files;
                Status::Existing(self)
            }
            BuildPlannerWrite::Written { files, errors } if errors.is_empty() => Status::Sent {
                count: files.len(),
                folder: self.folder,
            },
            BuildPlannerWrite::Written { files, errors } => {
                let failed = errors.iter().map(|error| {
                    let path = error.path.to_string_lossy();
                    format!("{}: {}", file_name(&path), error.source)
                });
                let sent = (!files.is_empty()).then(|| format!("Sent {} builds.", files.len()));
                let head = "Couldn\u{2019}t write to the planner folder:".to_owned();
                let lines: Vec<_> = sent.into_iter().chain([head]).chain(failed).collect();
                Status::Failed {
                    message: lines.join("\n"),
                    retry: Some(self.kind),
                }
            }
        }
    }
}

impl PlannerSection {
    /// The folder of the build planner of the game. `None` when the home directory is unknown.
    pub(super) fn folder(&self, cx: &App) -> Option<String> {
        let chosen = self.session.read(cx).build_session().planner_folder();
        chosen.map_or_else(
            || cx.try_global::<BuildPlannerDir>().map(|dir| dir.0.clone()),
            |folder| Some(folder.to_string_lossy().into_owned()),
        )
    }

    /// The name of the folder that the user chose. `None` for the default folder.
    fn chosen_folder_name(&self, cx: &App) -> Option<String> {
        let chosen = self.session.read(cx).build_session().planner_folder()?;
        let default = cx.try_global::<BuildPlannerDir>();
        if default.is_some_and(|dir| chosen == Path::new(&dir.0)) {
            return None;
        }
        let name = chosen.file_name().unwrap_or(chosen.as_os_str());
        Some(name.to_string_lossy().into_owned())
    }

    /// Whether the links offer another folder: the user chose the folder, and the status does not
    /// offer another one. A send that runs must end first.
    pub(super) fn can_change_folder(&self, cx: &App) -> bool {
        let is_busy = (self.status.as_ref())
            .is_some_and(|status| status.wants_folder() || matches!(status, Status::Sending));
        !is_busy && self.chosen_folder_name(cx).is_some()
    }

    /// What the section tells the user about the last action.
    #[must_use]
    pub fn status_text(&self) -> Option<String> {
        self.status.as_ref().map(Status::text)
    }

    /// Whether the section asks before it replaces files.
    #[must_use]
    pub const fn is_asking(&self) -> bool {
        matches!(self.status, Some(Status::Existing(_)))
    }

    /// Sends the build with the chosen sets to the game.
    pub fn send(&mut self, cx: &mut Context<Self>) {
        self.export(PlannerExportKind::Sets(self.chosen_sets()), cx);
    }

    /// Sends each loadout of the build to the game.
    pub fn send_loadouts(&mut self, cx: &mut Context<Self>) {
        self.export(PlannerExportKind::Loadouts, cx);
    }

    fn export(&mut self, kind: PlannerExportKind, cx: &mut Context<Self>) {
        let retry = Some(kind);
        let Some(folder) = self.folder(cx) else {
            self.set_status(
                Status::NoFolder {
                    folder: None,
                    retry,
                },
                cx,
            );
            return;
        };
        let text = self.planner_text(cx);
        let chosen = self.chosen_folder_name(cx);
        let written = self.session.read(cx).query(
            move |session| {
                let pending = PendingExport {
                    export: session.planner_export(&folder, &text, kind)?,
                    kind,
                    folder: chosen,
                    approved: Vec::new(),
                    existing: Vec::new(),
                };
                Ok(pending.write())
            },
            cx,
        );
        self.set_status(Status::Sending, cx);
        self.task = Some(cx.spawn(async move |this, cx| {
            let status = written.await.unwrap_or_else(|err| Status::Failed {
                message: err.to_string(),
                retry: None,
            });
            let _ = this.update(cx, |this, cx| this.set_status(status, cx));
        }));
    }

    fn planner_text(&self, cx: &App) -> BuildPlannerText {
        let author = self.author.read(cx).text().trim();
        BuildPlannerText {
            name: self.name(cx),
            author: if author.is_empty() {
                AUTHOR_PLACEHOLDER.to_owned()
            } else {
                author.to_owned()
            },
            description: self.description.read(cx).text().to_string(),
            generated_item_text: self.generates_item_notes(cx),
        }
    }

    /// Whether the files have notes for items without one, which the build remembers.
    pub(super) fn generates_item_notes(&self, cx: &App) -> bool {
        let build = self.session.read(cx).build();
        build.is_some_and(|build| build.build_planner.generated_item_text)
    }

    /// Replaces the files that the question names.
    pub fn replace(&mut self, cx: &mut Context<Self>) {
        let Some(Status::Existing(pending)) = self.status.take() else {
            return;
        };
        let written = cx
            .background_executor()
            .spawn(async move { pending.write() });
        self.set_status(Status::Sending, cx);
        self.task = Some(cx.spawn(async move |this, cx| {
            let status = written.await;
            let _ = this.update(cx, |this, cx| this.set_status(status, cx));
        }));
    }

    /// Forgets the last action. An action that still runs shows its result later.
    pub(in crate::header::share) fn clear_status(&mut self, cx: &mut Context<Self>) {
        self.status = None;
        cx.notify();
    }

    fn set_status(&mut self, status: Status, cx: &mut Context<Self>) {
        self.status = Some(status);
        cx.notify();
    }

    /// Asks for the folder of the build planner, remembers it, and sends the build that waits for
    /// it.
    pub fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let retry = match self.status {
            Some(Status::NoFolder { retry, .. } | Status::Failed { retry, .. }) => retry,
            _ => None,
        };
        let picked = prompt_for_folder("Choose the planner folder of the game", cx);
        self.task = Some(cx.spawn(async move |this, cx| {
            let folder = match picked.await {
                Ok(Some(folder)) => folder,
                Ok(None) => return,
                Err(err) => {
                    let message = format!("Couldn\u{2019}t open the folder picker: {err}");
                    let _ = this.update(cx, |this, cx| {
                        this.set_status(Status::Failed { message, retry }, cx);
                    });
                    return;
                }
            };
            let Ok(remembered) = this.update(cx, |this, cx| {
                this.session
                    .read(cx)
                    .query(move |session| session.remember_planner_folder(folder), cx)
            }) else {
                return;
            };
            let result: Result<(), SessionError> = remembered.await;
            let _ = this.update(cx, |this, cx| match (result, retry) {
                (Err(err), retry) => {
                    let message = err.to_string();
                    this.set_status(Status::Failed { message, retry }, cx);
                }
                (Ok(()), Some(kind)) => this.export(kind, cx),
                (Ok(()), None) => this.clear_status(cx),
            });
        }));
    }

    /// Opens the folder of the build planner in the file manager.
    pub fn open_folder(&mut self, cx: &mut Context<Self>) {
        let folder = self.folder(cx);
        let status = match folder.as_deref().filter(|dir| Path::new(dir).is_dir()) {
            None => Status::NoFolder {
                folder,
                retry: None,
            },
            Some(dir) => match folder::open(dir) {
                Ok(()) => return,
                Err(err) => Status::Failed {
                    message: format!("Couldn\u{2019}t open the folder:\n{dir}\n{err}"),
                    retry: None,
                },
            },
        };
        self.set_status(status, cx);
    }
}
