//! The text and the color of a change of damage in percent.

use gpui::Hsla;
use rubigo::Theme;

use crate::widgets::colors;

/// A change below 0.05% shows as `0%`.
fn is_zero(percent: f64) -> bool {
    percent.abs() < 0.05
}

pub(super) fn percent_text(percent: f64) -> String {
    if is_zero(percent) {
        "0%".to_owned()
    } else {
        format!("{percent:+.1}%")
    }
}

pub(super) fn percent_color(percent: f64, theme: &Theme) -> Hsla {
    if is_zero(percent) {
        theme.colors.text_muted
    } else if percent > 0.0 {
        colors::ok()
    } else {
        colors::stat_negative()
    }
}

#[cfg(test)]
mod tests {
    use super::percent_text;

    #[test]
    fn a_change_has_a_sign_and_one_decimal() {
        assert_eq!(percent_text(31.42), "+31.4%");
        assert_eq!(percent_text(-4.0), "-4.0%");
        assert_eq!(percent_text(0.01), "0%");
    }
}
