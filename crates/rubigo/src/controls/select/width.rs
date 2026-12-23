use gpui::{App, Pixels, SharedString, TextRun, Window, font, px};

use super::Select;
use super::trigger::{CHEVRON_WIDTH, OPTION_ICON_PX};
use crate::Theme;

/// The minimum width of a select that fits its widest option.
#[derive(Clone, Copy)]
pub(super) struct FitWidth {
    max: Pixels,
    /// The measured width of the trigger with the widest option, until the options or the size
    /// change.
    widest: Option<Pixels>,
}

impl Select {
    /// Make the trigger at least as wide as its widest option, up to `max_width`, as a native
    /// drop-down is. A wider option shows with an ellipsis. The caller still sets the width the
    /// trigger can grow to.
    #[must_use]
    pub const fn fit_widest_option(mut self, max_width: Pixels) -> Self {
        self.fit_width = Some(FitWidth {
            max: max_width,
            widest: None,
        });
        self
    }

    /// Forgets the measured width after a change of the options or the size.
    pub(super) const fn reset_fit_width(&mut self) {
        if let Some(fit) = &mut self.fit_width {
            fit.widest = None;
        }
    }

    /// The minimum width of the trigger, if it fits its widest option.
    pub(super) fn fit_min_width(&mut self, window: &Window, cx: &App) -> Option<Pixels> {
        let fit = self.fit_width?;
        let widest = fit
            .widest
            .unwrap_or_else(|| self.measure_widest(window, cx));
        self.fit_width = Some(FitWidth {
            widest: Some(widest),
            ..fit
        });
        Some(widest.min(fit.max))
    }

    fn measure_widest(&self, window: &Window, cx: &App) -> Pixels {
        let theme = Theme::get(cx);
        let (pad_x, _, text_size) = self.size.field_metrics(theme);
        let label_font = font(theme.text.family.clone());
        let text_system = window.text_system();
        let text = self
            .entries
            .iter()
            .filter_map(|entry| entry.option_label())
            .chain(std::iter::once(self.placeholder.as_ref()))
            .filter(|label| !label.is_empty())
            .map(|label| {
                let run = TextRun {
                    len: label.len(),
                    font: label_font.clone(),
                    color: theme.colors.text,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                text_system
                    .shape_line(
                        SharedString::from(label.to_owned()),
                        text_size,
                        &[run],
                        None,
                    )
                    .width
            })
            .fold(Pixels::ZERO, Pixels::max);
        let has_icon = self
            .entries
            .iter()
            .any(|entry| entry.option_icon().is_some());
        let icon = if has_icon {
            px(OPTION_ICON_PX) + theme.space.sm
        } else {
            Pixels::ZERO
        };
        text + icon + pad_x * 2. + theme.space.sm + CHEVRON_WIDTH
    }
}
