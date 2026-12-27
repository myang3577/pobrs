//! Progress bar of a running task.

use gpui::{App, ElementId, IntoElement, Role, SharedString, Window, div, prelude::*, relative};

use crate::Theme;

/// A horizontal bar that fills with the progress of a running task. It takes the width of its
/// parent.
#[derive(IntoElement)]
#[must_use]
pub struct ProgressBar {
    id: ElementId,
    label: SharedString,
    percent: u8,
}

impl ProgressBar {
    /// Creates a bar with `percent` of its width filled, at most 100. `label` is its accessible
    /// name.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, percent: u8) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            percent: percent.min(100),
        }
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let track = self.id.to_string();
        let fill = format!("{track}-fill");
        div()
            .id(self.id)
            .debug_selector(move || track)
            .role(Role::ProgressIndicator)
            .aria_label(self.label)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .aria_numeric_value(f64::from(self.percent))
            .w_full()
            .h(theme.space.slider_track)
            .rounded_full()
            .bg(theme.colors.raised)
            .child(
                div()
                    .debug_selector(move || fill)
                    .h_full()
                    .w(relative(f32::from(self.percent) / 100.))
                    .rounded_full()
                    .bg(theme.colors.accent),
            )
    }
}
