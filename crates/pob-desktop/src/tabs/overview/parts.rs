//! The parts that the panels share: a large number with its label, a bar with its value, and the
//! button to another page.

use gpui::{Context, Div, FontWeight, Hsla, Pixels, SharedString, div, prelude::*, px, relative};
use rubigo::{Button, Icon, IconName, Panel, Theme};

use super::{OverviewEvent, OverviewTab};

/// The height of a bar.
const BAR_HEIGHT: f32 = 13.;
/// The least width of a bar that has a value, so that a small part still shows.
const MIN_BAR: f32 = 0.004;

/// A panel of the page, which fills its place in the column.
pub(super) fn panel(title: impl Into<SharedString>, icon: IconName, hue: Hsla) -> Panel {
    Panel::new(title).icon(icon, hue).flex_1()
}

/// A number with its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Figure {
    pub(super) label: String,
    pub(super) text: String,
    /// Upstream color name of the stat.
    pub(super) tone: Option<&'static str>,
}

/// A number over its label. The main number of a panel is `large`.
pub(super) fn figure(text: &str, label: &str, color: Hsla, large: bool, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .font_family(theme.text.heading_family.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(if large { 30. } else { 19. }))
                .line_height(relative(1.2))
                .text_color(color)
                .child(text.to_owned()),
        )
        .child(
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(label.to_owned()),
        )
}

/// Figures in a row, which wraps.
pub(super) fn figure_row() -> Div {
    div().flex().flex_wrap().gap_x(px(16.)).gap_y(px(8.))
}

/// The width of the longest of `texts` in a bar.
pub(super) fn text_width<'a>(texts: impl IntoIterator<Item = &'a str>) -> Pixels {
    let longest = texts.into_iter().map(|text| text.chars().count()).max();
    px(9.) * longest.unwrap_or_default()
}

/// One bar with the label before it and the value after it.
pub(super) struct Bar<'a> {
    pub(super) icon: Option<IconName>,
    pub(super) label: &'a str,
    /// A muted line under the label.
    pub(super) detail: Option<&'a str>,
    pub(super) text: &'a str,
    /// The width of the values, the same for the bars of a panel so that the bars line up.
    pub(super) text_width: Pixels,
    /// The length, from 0 to 1.
    pub(super) share: f32,
    pub(super) color: Hsla,
    /// Whether the label has the color of the bar.
    pub(super) colored_label: bool,
}

impl Bar<'_> {
    pub(super) fn render(self, theme: &Theme) -> Div {
        let share = self.share.clamp(MIN_BAR, 1.);
        let label_color = if self.colored_label {
            self.color
        } else {
            theme.colors.text
        };
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(7.))
                    .w(relative(0.34))
                    .min_w_0()
                    .children(
                        self.icon
                            .map(|icon| Icon::new(icon).size(px(15.)).color(label_color)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().text_color(label_color).child(self.label.to_owned()))
                            .children(self.detail.map(|detail| {
                                div()
                                    .text_size(theme.text.small)
                                    .text_color(theme.colors.text_muted)
                                    .child(detail.to_owned())
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(BAR_HEIGHT))
                    .rounded(px(3.))
                    .overflow_hidden()
                    .bg(theme.colors.background)
                    .child(
                        div()
                            .h_full()
                            .w(relative(share))
                            .rounded(px(3.))
                            .bg(self.color),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w(self.text_width)
                    .text_right()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.text.to_owned()),
            )
    }
}

/// A line in the muted text color.
pub(super) fn note(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div().text_color(theme.colors.text_muted).child(text.into())
}

/// A button that sends `event` to the shell.
pub(super) fn go(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    icon: IconName,
    event: OverviewEvent,
    cx: &Context<OverviewTab>,
) -> Button {
    Button::new(id.into(), label.into())
        .icon(icon)
        .compact()
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
}
