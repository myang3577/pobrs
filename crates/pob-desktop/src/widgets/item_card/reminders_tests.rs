//! The reminder texts below the modifier lines of a card show only while Alt is held, as in the
//! game.

use gpui::{TestAppContext, VisualTestContext};
use pob_core::item::card::{CardLine, CardLineKind, CardSection, ItemCard};
use pob_core::item::card_note::CardNote;

use super::keywords_tests::open;
use crate::widgets::keywords::test_support::{bounds, hold_alt, release_alt};

/// A card whose explicit modifier has a reminder text of two lines.
fn card() -> ItemCard {
    ItemCard {
        lines: vec![CardLine {
            section: CardSection::Explicit,
            kind: CardLineKind::Explicit,
            text: "Melee Hits Fortify".to_owned(),
            range_text: "Melee Hits Fortify".to_owned(),
            supported: true,
            disabled: false,
            source: Some(3),
            note: Some(CardNote::Reminders(vec![
                "(Fortify grants less damage taken\nfrom Hits)".to_owned(),
            ])),
        }],
        ..ItemCard::default()
    }
}

#[gpui::test]
fn reminder_texts_show_below_their_line_only_while_alt_is_held(cx: &mut TestAppContext) {
    let Some(cx) = open(Some(card()), cx) else {
        return;
    };
    let reminder = ["card-explicit-0-note-0", "card-explicit-0-note-1"];
    let hidden =
        |cx: &mut VisualTestContext| reminder.iter().all(|id| cx.debug_bounds(id).is_none());
    assert!(hidden(cx), "no reminder without Alt");
    let top = bounds("card-explicit-0-text", cx).top();

    hold_alt(cx);
    let line = bounds("card-explicit-0-text", cx);
    assert_eq!(line.top(), top, "the card grows below its lines");
    let [first, second] = reminder.map(|id| bounds(id, cx));
    assert!(
        line.bottom() <= first.top() && first.bottom() <= second.top(),
        "each line of the reminder shows below the modifier line"
    );

    release_alt(cx);
    assert!(hidden(cx), "releasing Alt hides the reminder");
}
