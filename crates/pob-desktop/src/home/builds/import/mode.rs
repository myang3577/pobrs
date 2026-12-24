//! What an import does with the build.

use pob_build::ImportTarget;

/// What an import does with the build.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImportMode {
    /// Opens it as a new build.
    #[default]
    New,
    /// Replaces the data of the open build, which keeps its saved file.
    Replace,
    /// Adds it to the Compare page.
    Compare,
}

impl ImportMode {
    /// The modes in the order of their buttons.
    pub const ALL: [Self; 3] = [Self::New, Self::Replace, Self::Compare];

    /// The label of the button.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::New => "As a new build",
            Self::Replace => "Replace this build",
            Self::Compare => "To compare",
        }
    }

    /// The explanation of the button.
    #[must_use]
    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::New => "Opens the build in its own game",
            Self::Replace => {
                "Replaces the data of the open build, which keeps its file. A build of the other game \
                 opens as a new build."
            }
            Self::Compare => "Adds the build to the Compare page",
        }
    }

    /// The import target of the mode. `None` for a comparison.
    #[must_use]
    pub const fn target(self) -> Option<ImportTarget> {
        match self {
            Self::New => Some(ImportTarget::New),
            Self::Replace => Some(ImportTarget::Active),
            Self::Compare => None,
        }
    }

    /// Whether the mode is available. Only a build with a saved file can be replaced: the import
    /// of a new build already replaces a build without one.
    #[must_use]
    pub const fn is_available(self, has_saved_file: bool) -> bool {
        match self {
            Self::New | Self::Compare => true,
            Self::Replace => has_saved_file,
        }
    }
}
