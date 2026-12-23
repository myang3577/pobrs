//! Alt underlines the keywords of a text, hovering one opens its popup, the links of a popup open
//! the next popups up to the depth limit and never a keyword that is already open, and releasing
//! Alt, Escape, or leaving the window closes them. A focused text control and a drag stop it.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, IntoElement, MouseButton, Render,
    Subscription, TestAppContext, VisualTestContext, Window, div, prelude::*, px,
};
use pob_core::keywords::KeywordGlossary;
use rubigo::{TextInput, Theme};

use super::state::{MAX_DEPTH, open_ids};
use super::test_support::{
    ALT, bounds, char_point, hold_alt, hover_with_alt, inspect_root, release_alt, settle,
};
use super::{ClosePopups, KeywordText, LockStep, TooltipLock, set_glossary, track_activation};

/// A chain of keywords, each linking to the next, and a pair that link to each other. Each
/// description starts with its link.
const GLOSSARY: &str = r#"{
  "game": "poe2",
  "client_build": 0,
  "keywords": {
    "One": { "name": "One", "description": "[Two] follows one." },
    "Two": { "name": "Two", "description": "[Three] follows two." },
    "Three": { "name": "Three", "description": "[Four] follows three." },
    "Four": { "name": "Four", "description": "[Five] follows four." },
    "Five": { "name": "Five", "description": "[One] starts over." },
    "Ping": { "name": "Ping", "description": "[Pong] answers." },
    "Pong": { "name": "Pong", "description": "[Ping] asks." }
  },
  "aliases": {
    "one": "One", "two": "Two", "three": "Three", "four": "Four", "five": "Five",
    "ping": "Ping", "pong": "Pong"
  }
}"#;

/// The text of the window: `one` at characters 0 to 3 and `ping` at 8 to 12.
pub(super) const TEXT: &str = "one and ping";
pub(super) const ONE_AT: usize = 1;
pub(super) const AND_AT: usize = 5;
const PING_AT: usize = 9;
/// The text size of the window.
pub(super) const TEXT_SIZE: f32 = 13.;

/// A window with a keyword text, a text input, and the keyword popups, wired as the shell.
pub(super) struct Inspect {
    focus: FocusHandle,
    input: Entity<TextInput>,
    escape_propagated: Rc<Cell<bool>>,
    /// The presses outside of a small element, as a popover counts them to close.
    pub(super) outside_presses: Rc<Cell<usize>>,
    _activation: Subscription,
}

impl Inspect {
    pub(super) fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.input.focus_handle(cx);
        window.focus(&input, cx);
    }
}

impl Render for Inspect {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let escape_propagated = Rc::clone(&self.escape_propagated);
        let outside_presses = Rc::clone(&self.outside_presses);
        div()
            .size_full()
            .on_action(move |_: &ClosePopups, _, _| escape_propagated.set(true))
            .child(inspect_root(
                &self.focus,
                [
                    div()
                        .debug_selector(|| "keyword-text".into())
                        .text_size(px(TEXT_SIZE))
                        .child(KeywordText::new("text", TEXT))
                        .into_any_element(),
                    div()
                        .w(px(200.))
                        .mt(px(200.))
                        .child(self.input.clone())
                        .into_any_element(),
                    div()
                        .size(px(20.))
                        .on_mouse_down_out(move |_, _, _| {
                            outside_presses.set(outside_presses.get() + 1);
                        })
                        .into_any_element(),
                ],
            ))
    }
}

pub(super) fn open(cx: &mut TestAppContext) -> Option<(Entity<Inspect>, &mut VisualTestContext)> {
    assert!(cx.update(rubigo::init).is_ok());
    cx.update(super::bind_keys);
    let glossary = KeywordGlossary::from_json(GLOSSARY);
    assert!(glossary.is_ok(), "{glossary:?}");
    let glossary = Arc::new(glossary.ok()?);
    let (view, cx) = cx.add_window_view(|window, cx| {
        set_glossary(window, Some(glossary), cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Inspect {
            focus,
            input: cx.new(|cx| TextInput::new(window, cx)),
            escape_propagated: Rc::new(Cell::new(false)),
            outside_presses: Rc::new(Cell::new(0)),
            _activation: cx.observe_window_activation(window, |_, window, cx| {
                track_activation(window, cx);
            }),
        }
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    Some((view, cx))
}

/// Hovers the character `at` of the window text.
pub(super) fn hover_text(at: usize, cx: &mut VisualTestContext) {
    let at = char_point("keyword-text", at, px(TEXT_SIZE), cx);
    hover_with_alt(at, cx);
}

/// Hovers the first link of the popup at `depth`, at the start of its description.
fn hover_first_link(depth: usize, cx: &mut VisualTestContext) {
    let size = cx.update(|_, cx| Theme::get(cx).text.small);
    let selector = match depth {
        0 => "keyword-popup-0-description",
        1 => "keyword-popup-1-description",
        2 => "keyword-popup-2-description",
        _ => "keyword-popup-3-description",
    };
    let at = char_point(selector, 0, size, cx);
    hover_with_alt(at, cx);
}

pub(super) fn popups(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| open_ids(cx))
}

/// The keywords that the window text underlines now.
fn underlined(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| {
        let (_, spans) = KeywordText::new("probe", TEXT).shown_keywords(window, cx);
        spans
            .iter()
            .map(|span| TEXT[span.range.clone()].to_owned())
            .collect()
    })
}

#[gpui::test]
fn alt_underlines_the_keywords_of_a_text(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    assert!(underlined(cx).is_empty(), "no underline without Alt");
    hold_alt(cx);
    assert_eq!(underlined(cx), ["one", "ping"]);
    release_alt(cx);
    assert!(
        underlined(cx).is_empty(),
        "releasing Alt removes the underline"
    );
}

#[gpui::test]
fn hovering_a_keyword_with_alt_opens_its_popup_below_it(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    hover_text(ONE_AT, cx);
    assert!(popups(cx).is_empty(), "no popup without Alt");

    hold_alt(cx);
    hover_text(AND_AT, cx);
    assert!(
        popups(cx).is_empty(),
        "a word that is not a keyword opens no popup"
    );
    hover_text(ONE_AT, cx);
    assert_eq!(popups(cx), ["One"]);
    let text = bounds("keyword-text", cx);
    let popup = bounds("keyword-popup-0", cx);
    assert!(popup.top() >= text.bottom(), "{popup:?} is below {text:?}");

    hover_text(AND_AT, cx);
    assert_eq!(popups(cx), ["One"], "the popup stays on the way to it");
    hover_text(PING_AT, cx);
    assert_eq!(popups(cx), ["Ping"], "another keyword replaces it");
}

#[gpui::test]
fn the_links_of_a_popup_open_nested_popups_up_to_the_depth_limit(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    hold_alt(cx);
    hover_text(ONE_AT, cx);
    hover_first_link(0, cx);
    assert_eq!(popups(cx), ["One", "Two"]);
    hover_first_link(1, cx);
    hover_first_link(2, cx);
    assert_eq!(popups(cx), ["One", "Two", "Three", "Four"]);
    assert_eq!(popups(cx).len(), MAX_DEPTH);
    hover_first_link(3, cx);
    assert_eq!(
        popups(cx),
        ["One", "Two", "Three", "Four"],
        "the link to Five opens no popup past the limit"
    );

    hover_first_link(0, cx);
    assert_eq!(
        popups(cx),
        ["One", "Two", "Three", "Four"],
        "the open link stays"
    );
    hover_text(ONE_AT, cx);
    assert_eq!(
        popups(cx).len(),
        MAX_DEPTH,
        "the open keyword keeps its popups"
    );
}

#[gpui::test]
fn a_link_to_an_open_keyword_opens_no_popup(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    hold_alt(cx);
    hover_text(PING_AT, cx);
    hover_first_link(0, cx);
    assert_eq!(popups(cx), ["Ping", "Pong"]);
    hover_first_link(1, cx);
    assert_eq!(popups(cx), ["Ping", "Pong"], "Pong links back to Ping");
}

#[gpui::test]
fn releasing_alt_escape_or_leaving_the_window_closes_the_popups(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    let open_chain = |cx: &mut VisualTestContext| {
        hold_alt(cx);
        hover_text(ONE_AT, cx);
        hover_first_link(0, cx);
        assert_eq!(popups(cx), ["One", "Two"]);
    };

    open_chain(cx);
    release_alt(cx);
    assert!(popups(cx).is_empty(), "releasing Alt closes them");
    assert!(cx.debug_bounds("keyword-popup-0").is_none());

    open_chain(cx);
    cx.simulate_keystrokes("alt-escape");
    settle(cx);
    assert!(popups(cx).is_empty(), "Escape closes them");
    assert_eq!(underlined(cx), ["one", "ping"], "Alt is still held");
    release_alt(cx);

    open_chain(cx);
    cx.deactivate_window();
    settle(cx);
    assert!(popups(cx).is_empty(), "leaving the window closes them");
    assert!(underlined(cx).is_empty(), "and ends the inspection");
}

#[gpui::test]
fn a_focused_text_control_or_a_drag_opens_no_popup(cx: &mut TestAppContext) {
    let Some((view, cx)) = open(cx) else {
        return;
    };
    let input = view.read_with(cx, |view, cx| view.input.focus_handle(cx));
    cx.update(|window, cx| window.focus(&input, cx));
    settle(cx);
    hold_alt(cx);
    assert!(
        underlined(cx).is_empty(),
        "Alt moves by words in a text control"
    );
    hover_text(ONE_AT, cx);
    assert!(
        popups(cx).is_empty(),
        "no popup while a text control has the focus"
    );
    release_alt(cx);

    let root = view.read_with(cx, |view, _| view.focus.clone());
    cx.update(|window, cx| window.focus(&root, cx));
    settle(cx);
    hold_alt(cx);
    let at = char_point("keyword-text", ONE_AT, px(TEXT_SIZE), cx);
    cx.simulate_mouse_move(at, MouseButton::Left, ALT);
    settle(cx);
    assert!(
        popups(cx).is_empty(),
        "a move with a pressed button opens no popup"
    );
}

#[gpui::test]
fn clearing_or_dropping_a_tooltip_lock_releases_blocking_and_escape(cx: &mut TestAppContext) {
    let Some((view, cx)) = open(cx) else {
        return;
    };
    let propagated = view.read_with(cx, |view, _| Rc::clone(&view.escape_propagated));
    let mut first = TooltipLock::<()>::default();
    let other = TooltipLock::<()>::default();

    // Lock, then clear while Alt stays held: other tooltips unblock and Escape propagates.
    hold_alt(cx);
    cx.update(|window, cx| {
        assert!(first.sync(window, cx, || Some(())).locked);
        assert!(other.blocked_by_other(window, cx));
        first.clear();
        assert!(!first.is_locked());
        assert!(
            !other.blocked_by_other(window, cx),
            "clearing the lock lets another tooltip open during the same Alt hold"
        );
    });
    propagated.set(false);
    cx.simulate_keystrokes("alt-escape");
    settle(cx);
    assert!(
        propagated.get(),
        "Escape is not consumed after the lock was cleared"
    );
    release_alt(cx);

    // Drop a locked TooltipLock while Alt stays held: other tooltips unblock and Escape propagates.
    hold_alt(cx);
    cx.update(|window, cx| {
        let mut transient = TooltipLock::<()>::default();
        assert!(transient.sync(window, cx, || Some(())).locked);
        assert!(other.blocked_by_other(window, cx));
        drop(transient);
        assert!(
            !other.blocked_by_other(window, cx),
            "dropping the lock lets another tooltip open during the same Alt hold"
        );
    });
    propagated.set(false);
    cx.simulate_keystrokes("alt-escape");
    settle(cx);
    assert!(
        propagated.get(),
        "Escape is not consumed after the lock was dropped"
    );
    release_alt(cx);

    // While a lock is still active, Escape is consumed and unlocks it.
    hold_alt(cx);
    cx.update(|window, cx| {
        assert!(first.sync(window, cx, || Some(())).locked);
    });
    propagated.set(false);
    cx.simulate_keystrokes("alt-escape");
    settle(cx);
    assert!(
        !propagated.get(),
        "Escape is consumed while a tooltip is actively locked"
    );
    cx.update(|window, cx| {
        assert_eq!(first.step(window, cx), LockStep::Unlocked);
    });
    release_alt(cx);
}
