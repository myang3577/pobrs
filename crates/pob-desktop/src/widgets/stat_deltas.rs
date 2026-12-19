//! Shared stat delta lists and gold formatting for tooltips and pickers.

use gpui::{AnyElement, Div, Hsla, IntoElement, ParentElement, Styled, div, px, rgb};
use pob_build::PreviewStatDelta;
use rubigo::Theme;

use super::colors;

/// Gold text color (`#ffd700`) used in refund and respec notices.
#[must_use]
pub fn gold() -> Hsla {
    rgb(0xff_d7_00).into()
}

/// Formats an unsigned integer with US-style comma separators (for example `12,345`).
#[must_use]
pub fn format_thousands(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (len - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Renders a vertical list of [`PreviewStatDelta`] lines in positive/negative colors.
#[must_use]
pub fn render_stat_deltas(deltas: &[PreviewStatDelta]) -> Vec<AnyElement> {
    deltas
        .iter()
        .map(|delta| {
            let color = if delta.improved {
                colors::ok()
            } else {
                colors::danger()
            };
            div()
                .text_color(color)
                .child(delta.line.clone())
                .into_any_element()
        })
        .collect()
}

/// Renders a hairline-separated diff section with a heading and its [`PreviewStatDelta`] lines.
/// Returns `None` when `deltas` is empty.
#[must_use]
pub fn render_stat_diff_section(
    heading: &str,
    deltas: &[PreviewStatDelta],
    theme: &Theme,
) -> Option<Div> {
    if deltas.is_empty() {
        return None;
    }
    Some(
        div()
            .mt(px(3.5))
            .pt(px(3.5))
            .border_t_1()
            .border_color(colors::border())
            .text_size(theme.text.small)
            .line_height(gpui::relative(1.25))
            .child(
                div()
                    .text_color(theme.colors.text)
                    .child(format!("{heading}:")),
            )
            .children(render_stat_deltas(deltas)),
    )
}

#[cfg(test)]
mod tests {
    use super::format_thousands;

    #[test]
    fn formats_thousands_with_commas() {
        assert_eq!(format_thousands(0), "0");
        assert_eq!(format_thousands(999), "999");
        assert_eq!(format_thousands(1_000), "1,000");
        assert_eq!(format_thousands(12_345), "12,345");
        assert_eq!(format_thousands(1_234_567), "1,234,567");
    }
}
