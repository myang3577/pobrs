//! Helpers of the tests of keyword popups: holding Alt and pointing at a character of a text.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, Bounds, Context, Div, FocusHandle, InteractiveElement, Modifiers, ParentElement,
    Pixels, Point, Render, Stateful, Styled, TestAppContext, VisualTestContext, Window, div, point,
    px,
};
use pob_core::Game;

use super::{KeywordOverlay, route_events, set_glossary};
use crate::actions::SHELL_CONTEXT;

/// A hold of Alt that is too long for a tap.
pub(crate) const NOT_A_TAP: Duration = Duration::from_millis(400);

/// The modifiers with only Alt held.
pub(crate) const ALT: Modifiers = Modifiers {
    alt: true,
    control: false,
    shift: false,
    platform: false,
    function: false,
};

/// The root of a test window, wired as the shell root: a column with `content` and the keyword
/// popups, focused at `focus`.
pub(crate) fn inspect_root(
    focus: &FocusHandle,
    content: impl IntoIterator<Item = AnyElement>,
) -> Stateful<Div> {
    route_events(
        div()
            .id("root")
            .key_context(SHELL_CONTEXT)
            .track_focus(focus)
            .size_full()
            .flex()
            .flex_col()
            .items_start(),
    )
    .children(content)
    .child(KeywordOverlay)
}

/// Runs the pending work and draws the window again.
pub(crate) fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// Presses Alt.
pub(crate) fn hold_alt(cx: &mut VisualTestContext) {
    cx.simulate_modifiers_change(ALT);
    settle(cx);
}

/// Lets go of Alt.
pub(crate) fn release_alt(cx: &mut VisualTestContext) {
    cx.simulate_modifiers_change(Modifiers::default());
    settle(cx);
}

/// The bounds of the element `selector`, which must be drawn.
pub(crate) fn bounds(selector: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let bounds = cx.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} is drawn");
    bounds.unwrap_or_default()
}

/// The width of a character of text drawn at `size`. The test text system gives all characters
/// one width.
pub(crate) fn char_width(size: Pixels, cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| {
        let run = window.text_style().to_run(1);
        window
            .text_system()
            .shape_line("m".into(), size, &[run], None)
            .width
    })
}

/// The middle of the character `at` on the first line of the left-aligned text `selector`,
/// drawn at `size`.
pub(crate) fn char_point(
    selector: &'static str,
    at: usize,
    size: Pixels,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    let bounds = bounds(selector, cx);
    let width = char_width(size, cx);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a character index of a short test text"
    )]
    let x = bounds.left() + width * (at as f32 + 0.5);
    point(x, bounds.top() + px(5.))
}

/// Moves the pointer to `at` with Alt held.
pub(crate) fn hover_with_alt(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(at, None, ALT);
    settle(cx);
}

/// Opens a test window wired with the `PoE` 2 fixture glossary and active window focus.
pub(crate) fn open_with_poe2_glossary<V: Render + 'static>(
    cx: &mut TestAppContext,
    build: impl FnOnce(FocusHandle, &mut Window, &mut Context<V>) -> V + 'static,
) -> Option<&mut VisualTestContext> {
    assert!(cx.update(rubigo::init).is_ok());
    let glossary = pob_fixtures::keywords(Game::Poe2);
    assert!(glossary.is_ok(), "{glossary:?}");
    let glossary = Arc::new(glossary.ok()?);
    let (_, visual) = cx.add_window_view(|window, cx| {
        set_glossary(window, Some(glossary), cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        build(focus, window, cx)
    });
    visual.update(|window, _| window.activate_window());
    settle(visual);
    Some(visual)
}
