//! Gem tooltip lines keep the colors of their spans, and with Alt held their keywords open their
//! popups and their underlines take those colors.

use std::ops::Range;

use gpui::{
    Context, FocusHandle, Hsla, IntoElement, Render, TestAppContext, VisualTestContext, Window,
};
use pob_build::{GemLineStyle, GemTextColor, GemTextSpan, GemTooltip, GemTooltipLine};
use rubigo::Theme;

use super::test_support::{
    char_point, hold_alt, hover_with_alt, inspect_root, open_with_poe2_glossary, release_alt,
};
use crate::widgets::colors;
use crate::widgets::gem_tooltip::{GemTooltipCard, GemTooltipState, gem_line_keyword_text};

struct GemHost {
    focus: FocusHandle,
    tooltip: GemTooltip,
}

impl Render for GemHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        inspect_root(
            &self.focus,
            [
                GemTooltipCard::new("Fireball", GemTooltipState::Ready(self.tooltip.clone()))
                    .framed()
                    .into_any_element(),
            ],
        )
    }
}

fn sample_line() -> GemTooltipLine {
    GemTooltipLine {
        style: GemLineStyle::Body,
        spans: vec![
            GemTextSpan {
                color: GemTextColor::Label,
                text: "Effect: ".to_owned(),
            },
            GemTextSpan {
                color: GemTextColor::Magic,
                text: "25% chance to Ignite".to_owned(),
            },
            GemTextSpan {
                color: GemTextColor::Warning,
                text: " on Hit".to_owned(),
            },
        ],
        reminders: vec!["(Freeze stops enemies)".to_owned()],
    }
}

fn open(cx: &mut TestAppContext) -> Option<&mut VisualTestContext> {
    let tooltip = GemTooltip {
        name: "Fireball".to_owned(),
        gem_id: None,
        skill_id: "Fireball".to_owned(),
        color: "int".to_owned(),
        lines: vec![
            GemTooltipLine {
                style: GemLineStyle::Title,
                spans: vec![GemTextSpan {
                    color: GemTextColor::Gem,
                    text: "Fireball".to_owned(),
                }],
                reminders: Vec::new(),
            },
            sample_line(),
        ],
        quality_lines: Vec::new(),
    };
    open_with_poe2_glossary(cx, |focus, _, _| GemHost { focus, tooltip })
}

fn underlines_for(
    line: &GemTooltipLine,
    cx: &mut VisualTestContext,
) -> Vec<(Range<usize>, Option<Hsla>)> {
    cx.update(|window, cx| {
        let (kw, _) = gem_line_keyword_text(line, 1, "int", Theme::get(cx));
        kw.resolved_underlines(window, cx)
    })
}

#[gpui::test]
fn keyword_in_gem_tooltip_opens_popup(cx: &mut TestAppContext) {
    let Some(cx) = open(cx) else {
        return;
    };
    let small_size = cx.update(|_, cx| Theme::get(cx).text.small);
    hold_alt(cx);

    // "Effect: 25% chance to Ignite on Hit" -> "Ignite" starts at character 22.
    let at = char_point("gem-tooltip-line-1", 23, small_size, cx);
    hover_with_alt(at, cx);
    assert!(
        cx.debug_bounds("keyword-popup-0").is_some(),
        "hovering Ignite in gem tooltip opens popup"
    );
}

#[gpui::test]
fn gem_text_spans_keep_their_colors(cx: &mut TestAppContext) {
    let Some(cx) = open(cx) else {
        return;
    };
    let line = sample_line();
    let (expected, highlights) = cx.update(|_, cx| {
        let theme = Theme::get(cx);
        let expected = [
            (0..8, theme.colors.text_muted),
            (8..28, colors::tone_color(Some("magic"), theme.colors.text)),
            (28..35, Hsla::from(gpui::rgb(0xff_99_22))),
        ];
        let (kw, _) = gem_line_keyword_text(&line, 1, "int", theme);
        let highlights: Vec<_> = kw
            .highlights()
            .iter()
            .map(|(range, style)| (range.clone(), style.color))
            .collect();
        (expected, highlights)
    });
    let expected: Vec<_> = expected
        .into_iter()
        .map(|(range, color)| (range, Some(color)))
        .collect();
    assert_eq!(highlights, expected);
}

#[gpui::test]
fn keyword_underlines_take_the_colors_of_the_gem_text(cx: &mut TestAppContext) {
    let Some(cx) = open(cx) else {
        return;
    };
    let line = sample_line();
    let (magic_color, warning_color) = cx.update(|_, cx| {
        let theme = Theme::get(cx);
        (
            colors::tone_color(Some("magic"), theme.colors.text),
            Hsla::from(gpui::rgb(0xff_99_22)),
        )
    });
    assert!(
        underlines_for(&line, cx).is_empty(),
        "no underline without Alt"
    );

    hold_alt(cx);
    let underlines = underlines_for(&line, cx);
    assert!(
        underlines.contains(&(22..28, Some(magic_color))),
        "Ignite is underlined in its magic color: {underlines:?}"
    );
    assert!(
        underlines
            .iter()
            .any(|(range, color)| range.end == 35 && *color == Some(warning_color)),
        "Hit is underlined in its warning color: {underlines:?}"
    );

    let title = GemTooltipLine {
        style: GemLineStyle::Title,
        spans: vec![GemTextSpan {
            color: GemTextColor::Gem,
            text: "Ignite".to_owned(),
        }],
        reminders: Vec::new(),
    };
    assert!(
        underlines_for(&title, cx).is_empty(),
        "a gem or skill name is not a client line"
    );

    release_alt(cx);
    assert!(
        underlines_for(&line, cx).is_empty(),
        "releasing Alt removes the underlines"
    );
}
