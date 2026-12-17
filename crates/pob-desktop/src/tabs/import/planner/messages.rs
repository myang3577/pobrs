//! The popups of the build planner export and their texts (upstream `ImportTab.lua`).

use std::fmt::Write as _;

use pob_workbench::library::build_planner::{
    BuildPlannerExportError, BuildPlannerResponse, WrittenFile,
};

/// A build planner export, which an `Overwrite` button runs again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overwrite {
    /// One file with the selected sets.
    Selected,
    /// One file for each loadout.
    Loadouts,
}

/// A popup of upstream about the last action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PlannerMessage {
    pub(super) title: &'static str,
    pub(super) text: String,
    pub(super) is_error: bool,
    /// The export that `Overwrite` runs. `None` shows `Ok` alone.
    pub(super) overwrite: Option<Overwrite>,
}

/// How a message names a file: its full path, or its path with the game directory shortened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PathForm {
    Full,
    Short,
}

impl PathForm {
    pub(super) const fn of(show_full_path: bool) -> Self {
        if show_full_path {
            Self::Full
        } else {
            Self::Short
        }
    }

    pub(super) fn shown(self, file: &WrittenFile) -> &str {
        match self {
            Self::Full => &file.path,
            Self::Short => &file.display_path,
        }
    }
}

/// The last part of a path.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The directory of a path, with its separator. `.` without one.
pub(super) fn directory(path: &str) -> &str {
    path.rfind(['/', '\\']).map_or(".", |at| &path[..=at])
}

/// The message of the export of the selected sets to `target`.
pub(super) fn selected_message(
    result: Result<BuildPlannerResponse, BuildPlannerExportError>,
    target: &str,
) -> PlannerMessage {
    match result {
        Ok(BuildPlannerResponse::Existing { .. }) => PlannerMessage {
            title: "Overwrite?",
            text: format!("A file already exists at:\n{target}\n\nOverwrite it?"),
            is_error: false,
            overwrite: Some(Overwrite::Selected),
        },
        Ok(BuildPlannerResponse::Written { .. }) => PlannerMessage {
            title: "Success",
            text: format!("Build file exported successfully to:\n{target}"),
            is_error: false,
            overwrite: None,
        },
        Err(err) => PlannerMessage {
            title: "Error",
            text: format!(
                "Couldn't save the build file to:\n{target}\n\n{err}\nMake sure the save folder \
                 exists and is writable."
            ),
            is_error: true,
            overwrite: None,
        },
    }
}

/// The message of the export of every loadout.
pub(super) fn loadouts_message(
    result: Result<BuildPlannerResponse, BuildPlannerExportError>,
    form: PathForm,
) -> PlannerMessage {
    match result {
        Ok(BuildPlannerResponse::Existing { files }) => {
            let names: Vec<_> = files.iter().map(|file| file_name(&file.path)).collect();
            PlannerMessage {
                title: "Overwrite?",
                text: format!(
                    "{} file(s) already exist:\n{}\n\nOverwrite them?",
                    files.len(),
                    names.join("\n")
                ),
                is_error: false,
                overwrite: Some(Overwrite::Loadouts),
            }
        }
        Ok(BuildPlannerResponse::Written { files, errors }) => {
            let shown: Vec<_> = files.iter().map(|file| form.shown(file)).collect();
            let mut text = format!("Wrote {} file(s):\n{}", files.len(), shown.join("\n"));
            if !errors.is_empty() {
                let _ = write!(
                    text,
                    "

{} failed:
{}",
                    errors.len(),
                    errors.join(
                        "
"
                    )
                );
            }
            PlannerMessage {
                title: "Loadout export",
                text,
                is_error: !errors.is_empty(),
                overwrite: None,
            }
        }
        Err(err) => PlannerMessage {
            title: "Loadout export",
            text: err.to_string(),
            is_error: true,
            overwrite: None,
        },
    }
}

/// The message of a folder that the file manager could not open.
pub(super) fn folder_message(dir: &str, err: &str) -> PlannerMessage {
    PlannerMessage {
        title: "Error",
        text: format!("Couldn't open the folder:\n{dir}\n\n{err}"),
        is_error: true,
        overwrite: None,
    }
}

#[cfg(test)]
mod tests {
    use pob_workbench::library::build_planner::{BuildPlannerResponse, WrittenFile};

    use super::{
        Overwrite, PathForm, directory, folder_message, loadouts_message, selected_message,
    };

    fn file(path: &str, display_path: &str) -> WrittenFile {
        WrittenFile {
            path: path.to_owned(),
            display_path: display_path.to_owned(),
        }
    }

    #[test]
    fn asks_before_it_overwrites_the_selected_sets_and_reports_success() {
        let existing = selected_message(
            Ok(BuildPlannerResponse::Existing { files: Vec::new() }),
            ".../a.build",
        );
        assert_eq!(existing.title, "Overwrite?");
        assert_eq!(
            existing.text,
            "A file already exists at:\n.../a.build\n\nOverwrite it?"
        );
        assert_eq!(existing.overwrite, Some(Overwrite::Selected));
        let written = selected_message(
            Ok(BuildPlannerResponse::Written {
                files: Vec::new(),
                errors: Vec::new(),
            }),
            ".../a.build",
        );
        assert_eq!(written.title, "Success");
        assert!(
            written
                .text
                .starts_with("Build file exported successfully to:")
        );
    }

    #[test]
    fn lists_the_written_loadouts_and_the_failures() {
        let message = loadouts_message(
            Ok(BuildPlannerResponse::Written {
                files: vec![file(
                    "/x/A - Default [0.5].build",
                    ".../A - Default [0.5].build",
                )],
                errors: vec!["b.build: Couldn't open the file for writing.".to_owned()],
            }),
            PathForm::Short,
        );
        assert_eq!(
            message.text,
            "Wrote 1 file(s):\n.../A - Default [0.5].build\n\n1 failed:\nb.build: Couldn't open \
             the file for writing."
        );
        assert!(message.is_error);
        let existing = loadouts_message(
            Ok(BuildPlannerResponse::Existing {
                files: vec![file("/x/A.build", ".../A.build")],
            }),
            PathForm::Full,
        );
        assert_eq!(
            existing.text,
            "1 file(s) already exist:\nA.build\n\nOverwrite them?"
        );
    }

    #[test]
    fn names_the_folder_that_it_could_not_open() {
        assert_eq!(
            directory(".../Path of Exile 2/BuildPlanner/A.build"),
            ".../Path of Exile 2/BuildPlanner/"
        );
        assert_eq!(directory("A.build"), ".");
        assert_eq!(
            folder_message(".../Path of Exile 2/BuildPlanner/", "no opener").text,
            "Couldn't open the folder:\n.../Path of Exile 2/BuildPlanner/\n\nno opener"
        );
    }
}
