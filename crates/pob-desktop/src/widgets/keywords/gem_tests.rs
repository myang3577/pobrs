//! With Alt held, keywords in gem tooltip lines open their popups and styled gem text keeps its
//! span colors both with Alt off and when combined with keyword underlines.

use std::ops::Range;

use gpui::{
    Context, FocusHandle, HighlightStyle, IntoElement, Render, TestAppContext, VisualTestContext,
    Window,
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

fn resolved_for(
    line: &GemTooltipLine,
    cx: &mut VisualTestContext,
) -> Vec<(Range<usize>, HighlightStyle)> {
    cx.update(|window, cx| {
        let (kw, _) = gem_line_keyword_text(line, 1, "int", Theme::get(cx));
        kw.resolved_highlights(window, cx)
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
fn styled_gem_text_keeps_its_colors_with_and_without_alt(cx: &mut TestAppContext) {
    let Some(cx) = open(cx) else {
        return;
    };
    let line = sample_line();

    // Without Alt: exact span colors, no underline.
    let (label_color, magic_color, warning_color) = cx.update(|_, cx| {
        let theme = Theme::get(cx);
        (
            theme.colors.text_muted,
            colors::tone_color(Some("magic"), theme.colors.text),
            gpui::Hsla::from(gpui::rgb(0xff_99_22)),
        )
    });
    let off_highlights = resolved_for(&line, cx);
    assert_eq!(off_highlights.len(), 3);
    assert_eq!(off_highlights[0].0, 0..8);
    assert_eq!(off_highlights[0].1.color, Some(label_color));
    assert_eq!(off_highlights[0].1.underline, None);
    assert_eq!(off_highlights[1].0, 8..28);
    assert_eq!(off_highlights[1].1.color, Some(magic_color));
    assert_eq!(off_highlights[1].1.underline, None);
    assert_eq!(off_highlights[2].0, 28..35);
    assert_eq!(off_highlights[2].1.color, Some(warning_color));
    assert_eq!(off_highlights[2].1.underline, None);

    // With Alt: keyword ranges gain underlines while every span preserves its original color.
    hold_alt(cx);
    let on_highlights = resolved_for(&line, cx);
    let ignite_range = 22..28;
    let ignite = on_highlights
        .iter()
        .find(|(range, _)| *range == ignite_range)
        .map(|(_, style)| *style);
    assert!(
        ignite.is_some_and(|style| style.color == Some(magic_color) && style.underline.is_some()),
        "Ignite keeps magic color with underline: {on_highlights:?}"
    );
    let label = on_highlights
        .iter()
        .find(|(range, _)| range.start == 0)
        .map(|(_, style)| *style);
    assert_eq!(label.and_then(|s| s.color), Some(label_color));
    let hit = on_highlights
        .iter()
        .find(|(range, _)| range.end == 35)
        .map(|(_, style)| *style);
    assert!(
        hit.is_some_and(|style| style.color == Some(warning_color) && style.underline.is_some()),
        "Hit keeps warning color with underline: {on_highlights:?}"
    );

    release_alt(cx);
    assert_eq!(
        resolved_for(&line, cx),
        off_highlights,
        "Alt off renders identically to before"
    );
}
