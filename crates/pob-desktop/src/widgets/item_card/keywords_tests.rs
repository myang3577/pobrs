//! With Alt held, a keyword in a modifier line of a card opens its popup.

use std::sync::Arc;

use gpui::{Context, FocusHandle, IntoElement, Render, TestAppContext, Window, px};
use pob_core::Game;

use super::{CARD_TEXT, ItemCardView};
use crate::widgets::keywords::set_glossary;
use crate::widgets::keywords::test_support::{
    char_point, hold_alt, hover_with_alt, inspect_root, settle,
};

/// A ring whose explicit modifier ends with the keyword `Ignite`, at characters 14 to 20.
const RING: &str = "Rarity: RARE\nDoom Bite\nIron Ring\n10% chance to Ignite";
const IGNITE_AT: usize = 15;

struct Card {
    focus: FocusHandle,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        inspect_root(
            &self.focus,
            [ItemCardView::new(RING, None).id("card").into_any_element()],
        )
    }
}

#[gpui::test]
fn alt_and_a_keyword_of_a_modifier_line_open_its_popup(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let glossary = pob_fixtures::keywords(Game::Poe2);
    assert!(glossary.is_ok(), "{glossary:?}");
    let Ok(glossary) = glossary else {
        return;
    };
    let glossary = Arc::new(glossary);
    let (_, cx) = cx.add_window_view(|window, cx| {
        set_glossary(window, Some(glossary), cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Card { focus }
    });
    settle(cx);
    hold_alt(cx);
    let at = char_point("card-explicit-0-text", IGNITE_AT, px(CARD_TEXT), cx);
    hover_with_alt(at, cx);
    assert!(cx.debug_bounds("keyword-popup-0").is_some());
}
