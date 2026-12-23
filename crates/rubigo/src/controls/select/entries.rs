use std::sync::Arc;

use gpui::{RenderImage, SharedString};

/// The icon of a [`SelectOption`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionIcon {
    /// An image asset by path, which loads on first use.
    Asset(SharedString),
    /// A decoded image.
    Image(Arc<RenderImage>),
}

/// A selectable option inside a [`super::Select`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct SelectOption {
    /// Text shown in the option list and in the closed field when selected.
    pub label: SharedString,
    /// Text that the filter can match in addition to the label.
    pub search_text: Option<SharedString>,
    /// Whether the option is non-selectable and skipped during keyboard navigation.
    pub disabled: bool,
    /// Optional plain-text tooltip shown beside the popover when the option is pointed at.
    pub tooltip: Option<SharedString>,
    /// Image shown next to the option in the popover and in the closed field when selected.
    pub icon: Option<OptionIcon>,
    /// Muted detail shown next to the label in the popover.
    pub detail: Option<SharedString>,
}

impl SelectOption {
    /// Create an enabled option with `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            search_text: None,
            disabled: false,
            tooltip: None,
            icon: None,
            detail: None,
        }
    }

    /// Set whether this option is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Attach a plain-text tooltip shown when this option is pointed at.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }
}

/// One row inside a [`super::Select`] drop-down list.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub enum SelectEntry {
    /// A selectable (or disabled) option.
    Option(SelectOption),
    /// A non-selectable section heading.
    Heading(SharedString),
    /// A horizontal hairline separator.
    Separator,
}

impl SelectEntry {
    /// Shorthand for an enabled [`SelectEntry::Option`].
    pub fn option(label: impl Into<SharedString>) -> Self {
        Self::Option(SelectOption::new(label))
    }

    /// Shorthand for a disabled [`SelectEntry::Option`].
    pub fn disabled_option(label: impl Into<SharedString>) -> Self {
        Self::Option(SelectOption::new(label).disabled(true))
    }

    /// Create a non-selectable section heading.
    pub fn heading(label: impl Into<SharedString>) -> Self {
        Self::Heading(label.into())
    }

    /// Create a horizontal separator row.
    pub fn separator() -> Self {
        Self::Separator
    }

    pub(super) fn is_selectable(&self) -> bool {
        matches!(self, Self::Option(option) if !option.disabled)
    }

    pub(super) fn option_label(&self) -> Option<&str> {
        match self {
            Self::Option(option) => Some(option.label.as_ref()),
            Self::Heading(_) | Self::Separator => None,
        }
    }

    pub(super) const fn option_icon(&self) -> Option<&OptionIcon> {
        match self {
            Self::Option(option) => option.icon.as_ref(),
            Self::Heading(_) | Self::Separator => None,
        }
    }
}

/// Preferred direction in which a [`super::Select`] popover opens.
///
/// If the popover would overflow the window on the preferred side, GPUI flips it to the opposite
/// side automatically.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectPlacement {
    /// Open below the trigger field.
    #[default]
    Below,
    /// Open above the trigger field.
    Above,
}

/// A user action on a [`super::Select`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectEvent {
    /// The user chose the option at this index in the entries slice.
    Change(usize),
    /// The pointed option while open changed, or `None` when the popover closed.
    Point(Option<usize>),
}
