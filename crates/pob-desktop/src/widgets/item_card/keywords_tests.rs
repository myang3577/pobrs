//! With Alt held, a keyword in a modifier line or a note line of a card opens its popup under the
//! keyword, also on the centered second line of a wrapped modifier, and the toggle tooltip of a
//! line does not cover the popups.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Context, FocusHandle, IntoElement, Modifiers, Pixels, Point, Render, TestAppContext,
    VisualTestContext, Window, point, px,
};
use pob_core::Game;
use pob_core::item::card::{CardLine, CardLineKind, CardSection, ItemCard};
use pob_core::item::card_note::{CardNote, NoteStat};

use super::lines::EFFECTIVE_TEXT;
use super::{CARD_TEXT, ItemCardView};
use crate::widgets::keywords::set_glossary;
use crate::widgets::keywords::test_support::{
    bounds, char_point, char_width, hold_alt, hover_with_alt, inspect_root, settle,
};

/// A ring whose explicit modifier ends with the keyword `Ignite`, at characters 14 to 20.
const RING: &str = "Rarity: RARE\nDoom Bite\nIron Ring\n10% chance to Ignite";
const IGNITE_AT: usize = 15;

/// A modifier that wraps in the card: its second line holds only the keyword `Ignite`.
const WRAPPED: &str = "Attacks with this Weapon have a chance to Ignite";
const WRAPPED_SECOND_LINE: &str = "Ignite";
/// The note line below `WRAPPED`, with `Ignite` at characters 6 to 12.
const NOTE: &str = "Ruby: Ignite";
const NOTE_IGNITE_AT: usize = 7;

struct Card {
    focus: FocusHandle,
    card: Option<ItemCard>,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        inspect_root(
            &self.focus,
            [ItemCardView::new(RING, self.card.clone())
                .id("card")
                .on_toggle_line(Rc::new(|_, _, _| {}))
                .into_any_element()],
        )
    }
}

/// A card of `RING` whose computed explicit modifier is `WRAPPED`, with the note line `NOTE`.
fn wrapped_card() -> ItemCard {
    ItemCard {
        lines: vec![CardLine {
            section: CardSection::Explicit,
            kind: CardLineKind::Explicit,
            text: WRAPPED.to_owned(),
            range_text: WRAPPED.to_owned(),
            supported: true,
            disabled: false,
            source: Some(3),
            note: Some(CardNote::CharmEmpowerments(vec![(
                "Ruby".to_owned(),
                vec![NoteStat {
                    text: "Ignite".to_owned(),
                    supported: true,
                }],
            )])),
        }],
        ..ItemCard::default()
    }
}

/// A window with the card of `RING`, or of `card` when given, and the glossary of `PoE` 2.
pub(super) fn open(
    card: Option<ItemCard>,
    cx: &mut TestAppContext,
) -> Option<&mut VisualTestContext> {
    assert!(cx.update(rubigo::init).is_ok());
    let glossary = pob_fixtures::keywords(Game::Poe2);
    assert!(glossary.is_ok(), "{glossary:?}");
    let glossary = Arc::new(glossary.ok()?);
    let (_, cx) = cx.add_window_view(|window, cx| {
        set_glossary(window, Some(glossary), cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Card { focus, card }
    });
    settle(cx);
    Some(cx)
}

/// The x of the left of a centered line of `chars` characters of `width` in `bounds`.
#[expect(
    clippy::cast_precision_loss,
    reason = "the character count of a short test text"
)]
fn centered_left(bounds: gpui::Bounds<Pixels>, chars: usize, width: Pixels) -> Pixels {
    bounds.left() + (bounds.size.width - width * chars as f32) / 2.
}

/// The middle of the character `at` of a line whose left is `left`, with its middle at `y`.
#[expect(
    clippy::cast_precision_loss,
    reason = "a character index of a short test text"
)]
fn char_at(left: Pixels, at: usize, width: Pixels, y: Pixels) -> Point<Pixels> {
    point(left + width * (at as f32 + 0.5), y)
}

#[gpui::test]
fn alt_and_a_keyword_of_a_modifier_line_open_its_popup(cx: &mut TestAppContext) {
    let Some(cx) = open(None, cx) else {
        return;
    };
    hold_alt(cx);
    let at = char_point("card-explicit-0-text", IGNITE_AT, px(CARD_TEXT), cx);
    hover_with_alt(at, cx);
    assert!(cx.debug_bounds("keyword-popup-0").is_some());
}

#[gpui::test]
fn a_keyword_on_the_centered_second_line_of_a_modifier_opens_below_it(cx: &mut TestAppContext) {
    let Some(cx) = open(Some(wrapped_card()), cx) else {
        return;
    };
    hold_alt(cx);
    let text = bounds("card-explicit-0-text", cx);
    let width = char_width(px(CARD_TEXT), cx);
    #[expect(
        clippy::cast_precision_loss,
        reason = "the length of a short test text"
    )]
    let unwrapped = width * WRAPPED.len() as f32;
    assert!(text.size.width < unwrapped, "{text:?} wraps the modifier");
    let line_height = text.size.height / 2.;
    let second_line = text.top() + line_height * 1.5;
    let keyword_left = centered_left(text, WRAPPED_SECOND_LINE.len(), width);

    // Left of the centered keyword, where a left-aligned line would have it.
    hover_with_alt(char_at(text.left(), 1, width, second_line), cx);
    assert!(cx.debug_bounds("keyword-popup-0").is_none());

    hover_with_alt(char_at(keyword_left, 1, width, second_line), cx);
    let popup = bounds("keyword-popup-0", cx);
    let anchor = point(keyword_left, text.bottom());
    // The window snaps the popup to whole pixels.
    assert!(
        (popup.left() - anchor.x).abs() <= px(1.) && (popup.top() - anchor.y).abs() <= px(1.),
        "{popup:?} opens under the keyword at {anchor:?}"
    );
}

#[gpui::test]
fn a_keyword_of_a_centered_note_line_opens_its_popup(cx: &mut TestAppContext) {
    let Some(cx) = open(Some(wrapped_card()), cx) else {
        return;
    };
    hold_alt(cx);
    let note = bounds("card-explicit-0-note-1", cx);
    let width = char_width(px(EFFECTIVE_TEXT), cx);
    let left = centered_left(note, NOTE.len(), width);
    hover_with_alt(char_at(left, NOTE_IGNITE_AT, width, note.center().y), cx);
    assert!(cx.debug_bounds("keyword-popup-0").is_some());
}

#[gpui::test]
fn alt_hides_the_toggle_tooltip_of_a_modifier_line(cx: &mut TestAppContext) {
    let Some(cx) = open(None, cx) else {
        return;
    };
    let tooltip = "tooltip-Click to turn this line off";
    let line = bounds("card-explicit-0-text", cx).center();
    cx.simulate_mouse_move(line, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_secs(1));
    settle(cx);
    assert!(cx.debug_bounds(tooltip).is_some());

    hold_alt(cx);
    assert!(cx.debug_bounds(tooltip).is_none());
    hover_with_alt(line + point(px(1.), px(0.)), cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    settle(cx);
    assert!(cx.debug_bounds(tooltip).is_none());
}
