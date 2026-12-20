//! A card that is taller than the window shows its blocks in columns, as upstream tooltips do.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext,
    Window, div, px, size,
};

use super::ItemCardView;

struct Card(String);

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_start().child(
            div()
                .debug_selector(|| "card-view".to_owned())
                .child(ItemCardView::new(self.0.clone(), None).id("card")),
        )
    }
}

/// A rare ring with `count` implicit and `count` explicit modifiers.
fn ring(count: usize) -> String {
    let lines = |stat: &str| {
        (1..=count)
            .map(|value| format!("+{value} to {stat}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "Rarity: RARE\nDoom Bite\nSteel Ring\nImplicits: {count}\n{}\n{}",
        lines("Strength"),
        lines("maximum Life")
    )
}

fn open(raw: String, height: f32, cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, visual) = cx.add_window_view(|_, _| Card(raw));
    visual.simulate_resize(size(px(1200.), px(height)));
    visual.run_until_parked();
    visual
}

#[gpui::test]
fn a_card_taller_than_the_window_shows_its_blocks_in_columns(cx: &mut TestAppContext) {
    let visual = open(ring(24), 500., cx);
    let first = visual.debug_bounds("card-column-0");
    let second = visual.debug_bounds("card-column-1");
    assert!(first.is_some() && second.is_some(), "{first:?} {second:?}");
    if let (Some(first), Some(second)) = (first, second) {
        assert_eq!(
            first.top(),
            second.top(),
            "the columns start at the same height"
        );
        assert!(
            second.left() >= first.right() - px(1.),
            "{first:?} {second:?}"
        );
        assert!(first.size.height <= px(500.), "{first:?}");
    }
}

#[gpui::test]
fn a_card_that_fits_the_window_has_one_column(cx: &mut TestAppContext) {
    let visual = open(ring(3), 500., cx);
    let card = visual.debug_bounds("card-view");
    assert!(
        card.is_some_and(|card| card.size.width <= px(362.)),
        "{card:?}"
    );
    assert!(visual.debug_bounds("card-column-0").is_none());
}
