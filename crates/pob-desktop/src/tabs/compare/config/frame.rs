//! The sections and rows that a frame of the Config view draws, copied out of both builds.

use pob_build::ConfigSectionView;
use pob_workbench::BuildView;
use pob_workbench::views::compare::config::compare_config_sections;
use pob_workbench::views::config_tab::OptionRow;

use crate::tabs::config::row::OptionModel;

/// A build of the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Side {
    /// The active build.
    Primary,
    /// The compared build.
    Compared,
}

impl Side {
    /// Both sides, in the order of the columns.
    pub(super) const BOTH: [Self; 2] = [Self::Primary, Self::Compared];

    /// The accessible name of the control of the side.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Primary => "Your build",
            Self::Compared => "Compared build",
        }
    }

    /// The side in element ids.
    pub(super) const fn slug(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Compared => "compared",
        }
    }
}

/// An option with the model of its control in each build.
pub(super) struct RowFrame {
    pub(super) primary: OptionModel,
    pub(super) compared: OptionModel,
    /// Whether the builds set the option to values that differ.
    pub(super) differs: bool,
}

impl RowFrame {
    /// The model of the control of `side`.
    pub(super) const fn side(&self, side: Side) -> &OptionModel {
        match side {
            Side::Primary => &self.primary,
            Side::Compared => &self.compared,
        }
    }

    /// The id of the option.
    pub(super) fn id(&self) -> &str {
        &self.primary.option.id
    }
}

/// A section box of the comparison.
pub(super) struct SectionFrame {
    pub(super) name: String,
    /// The name with the count of the rows that differ.
    pub(super) title: String,
    /// Preferred column, numbered from one.
    pub(super) column: Option<u8>,
    pub(super) rows: Vec<RowFrame>,
}

/// The sections of the comparison of `primary` and `compared` for the search and Show All.
pub(super) fn section_frames(
    sections: &[ConfigSectionView],
    primary: &BuildView,
    compared: &BuildView,
    query: &str,
    show_all: bool,
) -> Vec<SectionFrame> {
    compare_config_sections(sections, primary, compared, query, show_all)
        .into_iter()
        .map(|section| SectionFrame {
            name: section.name.to_owned(),
            title: section.title(),
            column: section.column,
            rows: section
                .rows
                .into_iter()
                .map(|row| RowFrame {
                    primary: OptionModel::plain(
                        OptionRow {
                            option: row.option,
                            value: row.primary,
                        },
                        primary,
                    ),
                    compared: OptionModel::plain(
                        OptionRow {
                            option: row.option,
                            value: row.compared,
                        },
                        compared,
                    ),
                    differs: row.differs,
                })
                .collect(),
        })
        .collect()
}

/// The row of option `id` in `sections`.
pub(super) fn find_row<'a>(sections: &'a [SectionFrame], id: &str) -> Option<&'a RowFrame> {
    sections
        .iter()
        .flat_map(|section| &section.rows)
        .find(|row| row.id() == id)
}
