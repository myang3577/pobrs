//! Monster row hover tooltip rendering for the Monster Library modal.

use gpui::{App, Div, FontWeight, ParentElement, Styled, div, px};
use pob_build::MonsterOption;
use pob_core::Game;
use pob_workbench::views::skill_views::monsters::{MonsterTooltipLine, monster_tooltip_lines};
use rubigo::Theme;

use crate::widgets::colors;

/// Renders the hover tooltip card for `monster` in `game`.
#[must_use]
pub(super) fn render_monster_tooltip(monster: &MonsterOption, game: Game, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let lines = monster_tooltip_lines(monster, game);
    let mut card = div()
        .min_w(px(256.))
        .max_w(px(360.))
        .px(px(9.))
        .py(px(6.))
        .bg(theme.colors.background)
        .border_1()
        .border_color(theme.colors.border_strong)
        .flex()
        .flex_col()
        .gap(px(1.5))
        .text_size(theme.text.small)
        .line_height(gpui::relative(1.3))
        .text_color(theme.colors.text);

    for line in lines {
        card = match line {
            MonsterTooltipLine::Title(title) => card.child(
                div()
                    .w_full()
                    .text_center()
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            ),
            MonsterTooltipLine::Separator => {
                card.child(div().my(px(2.)).h(px(1.)).w_full().bg(colors::border()))
            }
            MonsterTooltipLine::Text(text) => card.child(div().child(text)),
            MonsterTooltipLine::Indent(text) => card.child(div().pl(px(42.)).child(text)),
        };
    }
    card
}
