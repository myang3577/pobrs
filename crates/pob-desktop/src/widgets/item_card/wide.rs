//! The card of an item as a part of a page: a header with the art, the name, and buttons, and the
//! blocks of the in-game tooltip in 2 columns below it.

use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, Styled, Window, div,
    prelude::*, px,
};
use rubigo::Theme;

use super::sections::{self, CardBlock, ModLineControls};
use super::{ItemCardView, rarity_color};
use crate::assets::item_art::render_item_art_thumb;
use crate::widgets::keywords;

/// Side of the box with the item art.
const ART_BOX: f32 = 46.;
/// Gap between the blocks of a column.
const BLOCK_GAP: f32 = 8.;

/// An [`ItemCardView`] that fills the width of its container.
#[derive(IntoElement)]
#[must_use]
pub(crate) struct WideItemCard {
    card: ItemCardView,
    actions: Vec<AnyElement>,
}

impl WideItemCard {
    /// `card` across its container.
    pub(crate) const fn new(card: ItemCardView) -> Self {
        Self {
            card,
            actions: Vec::new(),
        }
    }

    /// Adds a button at the end of the header.
    pub(crate) fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

/// `blocks` in 2 columns of about the same height, in reading order.
fn split(blocks: Vec<CardBlock>) -> [Vec<CardBlock>; 2] {
    let total: usize = blocks.iter().map(|block| block.lines).sum();
    let mut left = 0;
    let mut columns = [Vec::new(), Vec::new()];
    for block in blocks {
        // A block goes left while more than half of it is in the first half.
        let first = left == 0 || (columns[1].is_empty() && 2 * left + block.lines <= total);
        if first {
            left += block.lines;
        }
        columns[usize::from(!first)].push(block);
    }
    columns
}

impl RenderOnce for WideItemCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { card, actions } = self;
        let display = card.display();
        let icons = card.line_icons(&display, window, cx);
        let art = card
            .item_art
            .as_ref()
            .and_then(|art| render_item_art_thumb(&art.path, ART_BOX - 8., window, cx));
        let theme = Theme::get(cx);
        let color = rarity_color(display.rarity, display.art_rarity);
        let controls = ModLineControls {
            card: &card.id,
            toggle: card.toggle.as_ref(),
            inspecting: keywords::is_inspecting(window, cx),
            reminders: card.reminders,
            centered: false,
        };
        let blocks = sections::blocks(&display, controls, card.extras, icons, theme);
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(8.))
            .bg(color.opacity(0.13))
            .border_b_1()
            .border_color(color.opacity(0.45))
            .children(art.map(|art| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(ART_BOX))
                    .border_1()
                    .border_color(color.opacity(0.38))
                    .child(art)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w(px(140.))
                    .text_color(color)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().child(display.name.clone()))
                    .children(
                        display
                            .base_type
                            .clone()
                            .map(|base| div().font_weight(FontWeight::NORMAL).child(base)),
                    ),
            )
            .child(div().flex().flex_none().gap(px(6.)).children(actions));
        let column = |blocks: Vec<CardBlock>| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(BLOCK_GAP))
                .children(blocks.into_iter().map(|block| block.content))
        };
        let body = div().flex().gap(px(18.)).px(px(12.)).py(px(10.));
        let [left, right] = split(blocks);
        let body = body.child(column(left)).child(column(right));
        let selector = card.id.clone();
        div()
            .id(card.id.clone())
            .debug_selector(move || selector.to_string())
            .w_full()
            .flex()
            .flex_col()
            .border_1()
            .border_color(color.opacity(0.6))
            .bg(theme.colors.background)
            .font_family(theme.text.game_family.clone())
            .text_color(theme.colors.text)
            .child(header)
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{IntoElement, div};

    use super::{CardBlock, split};

    fn lines(blocks: &[usize]) -> [Vec<usize>; 2] {
        let blocks = blocks.iter().map(|&lines| CardBlock {
            lines,
            content: div().into_any_element(),
        });
        split(blocks.collect()).map(|column| column.iter().map(|block| block.lines).collect())
    }

    #[test]
    fn the_blocks_fill_2_columns_in_reading_order() {
        assert_eq!(lines(&[]), [Vec::<usize>::new(), Vec::new()]);
        assert_eq!(lines(&[5]), [vec![5], vec![]]);
        assert_eq!(lines(&[3, 1, 6]), [vec![3, 1], vec![6]]);
        assert_eq!(lines(&[8, 1, 1]), [vec![8], vec![1, 1]]);
        assert_eq!(lines(&[2, 2, 2, 2]), [vec![2, 2], vec![2, 2]]);
    }
}
