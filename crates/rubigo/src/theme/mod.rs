//! Theme tokens and application setup.

mod fonts;
mod hairline;
mod tokens;

use gpui::{App, Global};

pub use fonts::{FontRegistrationError, GEIST_SEMIBOLD, init};
pub use tokens::{Border, Colors, ControlColors, Controls, Space, StateColors, Text};

/// Application-wide appearance for Rubigo controls.
#[derive(Clone, Debug)]
pub struct Theme {
    /// Shared palette.
    pub colors: Colors,
    /// Colors for interactive states.
    pub controls: Controls,
    /// Border and focus dimensions.
    pub border: Border,
    /// Font families and sizes.
    pub text: Text,
    /// Spacing and control dimensions.
    pub space: Space,
}

impl Global for Theme {}

impl Theme {
    /// Read the application theme. Call [`crate::init`] before opening a window.
    ///
    /// # Panics
    ///
    /// Panics if the application has no Rubigo theme.
    #[must_use]
    pub fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }
}
