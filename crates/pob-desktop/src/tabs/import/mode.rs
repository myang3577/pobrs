//! The import modes of the import box (upstream `ImportTab.lua`).

use pob_build::ImportTarget;
use rubigo::{SelectEntry, SelectOption};

/// Where the import box sends a build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMode {
    /// "Import to this build": replaces the data of the build, which keeps its saved file.
    Active,
    /// "Import to a new build".
    New,
    /// "Import as comparison": adds the build to the Compare tab.
    Comparison,
}

impl ImportMode {
    /// The modes in list order.
    pub const ALL: [Self; 3] = [Self::Active, Self::New, Self::Comparison];

    /// The label of the mode in the list.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Import to this build",
            Self::New => "Import to a new build",
            Self::Comparison => "Import as comparison",
        }
    }

    /// The import target of the mode. `None` for a comparison.
    #[must_use]
    pub const fn target(self) -> Option<ImportTarget> {
        match self {
            Self::Active => Some(ImportTarget::Active),
            Self::New => Some(ImportTarget::New),
            Self::Comparison => None,
        }
    }

    /// The mode in effect. As upstream, a build with a saved file imports to itself unless the
    /// user chose another mode, and a build without one cannot.
    #[must_use]
    pub fn effective(chosen: Option<Self>, has_saved_file: bool) -> Self {
        match chosen {
            None | Some(Self::Active) if !has_saved_file => Self::New,
            None => Self::Active,
            Some(mode) => mode,
        }
    }

    /// The index of the mode in [`Self::ALL`].
    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&mode| mode == self).unwrap_or(0)
    }

    /// The entries of the mode list. "Import to this build" needs a saved file.
    #[must_use]
    pub fn entries(has_saved_file: bool) -> Vec<SelectEntry> {
        Self::ALL
            .iter()
            .map(|&mode| {
                SelectEntry::Option(
                    SelectOption::new(mode.label())
                        .disabled(mode == Self::Active && !has_saved_file),
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rubigo::SelectEntry;

    use super::ImportMode;

    #[test]
    fn a_build_without_a_saved_file_imports_to_a_new_build() {
        assert_eq!(ImportMode::effective(None, false), ImportMode::New);
        assert_eq!(
            ImportMode::effective(Some(ImportMode::Active), false),
            ImportMode::New
        );
        assert_eq!(
            ImportMode::effective(Some(ImportMode::Comparison), false),
            ImportMode::Comparison
        );
        let disabled: Vec<_> = ImportMode::entries(false)
            .into_iter()
            .map(|entry| matches!(entry, SelectEntry::Option(option) if option.disabled))
            .collect();
        assert_eq!(disabled, [true, false, false]);
    }

    #[test]
    fn a_saved_build_imports_to_itself_until_the_user_chooses() {
        assert_eq!(ImportMode::effective(None, true), ImportMode::Active);
        assert_eq!(
            ImportMode::effective(Some(ImportMode::New), true),
            ImportMode::New
        );
    }
}
