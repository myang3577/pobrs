//! With Alt held, keywords in Calcs breakdown text open their popups while keeping span colors.

use gpui::{Context, FocusHandle, IntoElement, Render, TestAppContext, Window, px};
use pob_build::{BreakdownView, CellBreakdownPart, CellBreakdownView, TextSpan};
use rubigo::Theme;

use super::{BREAKDOWN_TEXT_SIZE, BreakdownOptions, render_breakdown_parts, render_keyword_spans};
use crate::widgets::colors;
use crate::widgets::keywords::test_support::{
    char_point, hold_alt, hover_with_alt, inspect_root, open_with_poe2_glossary,
};

struct BreakdownHost {
    focus: FocusHandle,
    breakdown: CellBreakdownView,
}

impl Render for BreakdownHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        inspect_root(
            &self.focus,
            [
                render_breakdown_parts(&self.breakdown, &BreakdownOptions::default(), cx)
                    .into_any_element(),
            ],
        )
    }
}

#[gpui::test]
fn keyword_in_breakdown_line_opens_popup_and_keeps_span_colors(cx: &mut TestAppContext) {
    let spans = vec![
        TextSpan {
            text: "Deals ".to_owned(),
            color: None,
        },
        TextSpan {
            text: "Ignite".to_owned(),
            color: Some("fire".to_owned()),
        },
        TextSpan {
            text: " damage".to_owned(),
            color: None,
        },
    ];
    let breakdown = CellBreakdownView {
        label: "Fire".to_owned(),
        parts: vec![CellBreakdownPart {
            label: None,
            breakdown: Some(BreakdownView {
                lines: vec![spans.clone()],
                tables: Vec::new(),
                radius: None,
            }),
            mods: Vec::new(),
            mod_table: None,
        }],
    };
    let Some(cx) = open_with_poe2_glossary(cx, |focus, _, _| BreakdownHost { focus, breakdown })
    else {
        return;
    };
    hold_alt(cx);

    let (fire_color, highlights) = cx.update(|window, cx| {
        let default_color = Theme::get(cx).colors.text;
        let fire = colors::tone_color(Some("fire"), default_color);
        let kw = render_keyword_spans("probe", &spans, default_color);
        (fire, kw.resolved_highlights(window, cx))
    });
    let ignite = highlights
        .iter()
        .find(|(range, _)| *range == (6..12))
        .map(|(_, style)| *style);
    assert!(
        ignite.is_some_and(|style| style.color == Some(fire_color) && style.underline.is_some()),
        "Ignite span keeps fire color and gains underline: {highlights:?}"
    );

    let at = char_point("breakdown-part-0-line-0", 8, px(BREAKDOWN_TEXT_SIZE), cx);
    hover_with_alt(at, cx);
    assert!(
        cx.debug_bounds("keyword-popup-0").is_some(),
        "hovering Ignite in breakdown line opens popup"
    );
}
