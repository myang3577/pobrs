//! The state of the keyword inspection: the glossary of each window, the window where Alt is held,
//! the open popups, and the keywords of each text.

use std::cell::RefCell;
use std::rc::{self, Rc};
use std::sync::{Arc, Weak};

use gpui::{
    App, Bounds, Global, ModifiersChangedEvent, MouseMoveEvent, Pixels, SharedString, Window,
    WindowId,
};
use pob_core::Game;
use pob_core::keywords::{KeywordGlossary, KeywordSpan};
use rustc_hash::FxHashMap;

use super::lock::LockedCard;
use crate::actions::in_text_control;

/// The most texts whose keywords the cache keeps for one game. A full cache starts again.
const SPAN_CACHE_LIMIT: usize = 4096;

/// An open keyword popup.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct KeywordPopup {
    /// The id of the keyword.
    pub(super) id: String,
    /// The bounds of the hovered keyword text, which the popup shows below.
    pub(super) anchor: Bounds<Pixels>,
}

/// The keyword inspection of the app.
#[derive(Default)]
struct KeywordInspect {
    /// The glossary of the game of each window.
    glossaries: FxHashMap<WindowId, Arc<KeywordGlossary>>,
    /// The active window while Alt is held there outside a text control.
    held: Option<WindowId>,
    /// Counts each Alt hold that starts keyword inspection; a floating tooltip lock binds to one
    /// hold.
    lock_epoch: u64,
    /// Whether floating tooltips may lock during the current Alt hold. Escape clears it until Alt
    /// is released and pressed again.
    lock_open: bool,
    /// Weak handles to currently locked floating tooltips in `held`. A lock drops its strong
    /// handle on clear, unlock, or drop, so the global lock state cannot outlive it.
    locked_cards: RefCell<Vec<rc::Weak<LockedCard>>>,
    /// The open popups of `held`, in the order they opened.
    popups: Vec<KeywordPopup>,
    /// The keywords of each text, for each game. Matching a long text again on each frame costs
    /// microseconds per line.
    spans: RefCell<FxHashMap<Game, SpanCache>>,
}

/// The keywords of the texts of one glossary.
#[derive(Default)]
struct SpanCache {
    glossary: Weak<KeywordGlossary>,
    texts: FxHashMap<SharedString, Arc<[KeywordSpan]>>,
}

impl Global for KeywordInspect {}

impl KeywordInspect {
    fn has_live_lock(&self) -> bool {
        let mut cards = self.locked_cards.borrow_mut();
        cards.retain(|card| card.strong_count() > 0);
        !cards.is_empty()
    }

    fn clear_live_locks(&self) -> bool {
        let mut cards = self.locked_cards.borrow_mut();
        let had_live = cards.iter().any(|card| card.strong_count() > 0);
        cards.clear();
        had_live
    }
}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

/// Sets the glossary of the keywords in the text of `window`. `None` shows no keywords.
pub(crate) fn set_glossary(window: &Window, glossary: Option<Arc<KeywordGlossary>>, cx: &mut App) {
    let id = window_id(window);
    let current = cx
        .try_global::<KeywordInspect>()
        .and_then(|inspect| inspect.glossaries.get(&id));
    let unchanged = match (current, &glossary) {
        (Some(current), Some(glossary)) => Arc::ptr_eq(current, glossary),
        (None, None) => true,
        _ => false,
    };
    if unchanged {
        return;
    }
    let open: Vec<WindowId> = cx
        .windows()
        .iter()
        .map(gpui::AnyWindowHandle::window_id)
        .collect();
    super::pin::forget(id, &open, cx);
    let inspect = cx.default_global::<KeywordInspect>();
    inspect.glossaries.retain(|window, _| open.contains(window));
    match glossary {
        Some(glossary) => {
            inspect.glossaries.insert(id, glossary);
        }
        None => {
            inspect.glossaries.remove(&id);
        }
    }
    if inspect.held == Some(id) {
        close(&mut inspect.popups);
        inspect.lock_open = false;
        inspect.locked_cards.borrow_mut().clear();
    }
}

fn close(popups: &mut Vec<KeywordPopup>) -> bool {
    let open = !popups.is_empty();
    popups.clear();
    open
}

/// Sets whether Alt is held in `window`, and redraws it when that changes. A change closes the
/// popups: those of the window when Alt is released, and those of another window when Alt is
/// held here.
fn set_held(held: bool, window: &mut Window, cx: &mut App) {
    let id = window_id(window);
    let inspect = cx.default_global::<KeywordInspect>();
    if held == (inspect.held == Some(id)) {
        return;
    }
    inspect.held = held.then_some(id);
    inspect.lock_open = held;
    inspect.locked_cards.borrow_mut().clear();
    if held {
        inspect.lock_epoch = inspect.lock_epoch.wrapping_add(1).max(1);
    }
    close(&mut inspect.popups);
    window.refresh();
}

/// Whether a press of Alt starts the inspection of the keywords in `window`. Not while a text
/// control has the focus, where Alt moves by words, and not during a drag.
fn starts_inspection(alt: bool, window: &Window, cx: &App) -> bool {
    alt && !in_text_control(window) && !cx.has_active_drag()
}

/// Follows the Alt key from a modifier change in `window`.
pub(super) fn track_modifiers(event: &ModifiersChangedEvent, window: &mut Window, cx: &mut App) {
    super::pin::track_tap(event.modifiers.alt, window, cx);
    let held = starts_inspection(event.modifiers.alt, window, cx);
    set_held(held, window, cx);
}

/// Takes the state of the Alt key when `window` becomes active, and closes the popups when it
/// becomes inactive: an inactive window gets no modifier changes.
pub(crate) fn track_activation(window: &mut Window, cx: &mut App) {
    // Alt can come with the switch to or from the window, so its hold is not a tap.
    super::pin::cancel_tap(cx);
    let held = window.is_window_active() && starts_inspection(window.modifiers().alt, window, cx);
    set_held(held, window, cx);
}

/// Closes the popups of `window` and unlocks any locked floating tooltip. Returns whether anything
/// closed or unlocked.
pub(super) fn close_popups(window: &mut Window, cx: &mut App) -> bool {
    let id = window_id(window);
    let inspect = cx.default_global::<KeywordInspect>();
    if inspect.held != Some(id) {
        return false;
    }
    let closed_popups = close(&mut inspect.popups);
    let unlocked = inspect.lock_open && inspect.clear_live_locks();
    if closed_popups || unlocked {
        inspect.lock_open = false;
        window.refresh();
        true
    } else {
        false
    }
}

/// The active tooltip-lock epoch of `window`, or `None` when floating tooltips must not lock
/// (Alt is not held, Escape unlocked them, a text control has focus, or no glossary is loaded).
pub(super) fn lock_token(window: &Window, cx: &App) -> Option<u64> {
    let inspect = cx.try_global::<KeywordInspect>()?;
    let id = window_id(window);
    if inspect.held != Some(id)
        || !inspect.lock_open
        || in_text_control(window)
        || !inspect.glossaries.contains_key(&id)
    {
        return None;
    }
    Some(inspect.lock_epoch)
}

/// Records that a floating tooltip locked as `card` during the current Alt hold. The drop of
/// `card` releases the global lock state.
pub(super) fn acquire_tooltip_lock(card: &Rc<LockedCard>, cx: &App) {
    if let Some(inspect) = cx.try_global::<KeywordInspect>() {
        let mut cards = inspect.locked_cards.borrow_mut();
        cards.retain(|existing| existing.strong_count() > 0);
        cards.push(Rc::downgrade(card));
    }
}

/// The floating tooltips of `window` that are Alt-locked now.
pub(super) fn locked_cards(window: &Window, cx: &App) -> Vec<Rc<LockedCard>> {
    if lock_token(window, cx).is_none() {
        return Vec::new();
    }
    cx.try_global::<KeywordInspect>().map_or_default(|inspect| {
        let cards = inspect.locked_cards.borrow();
        cards.iter().filter_map(rc::Weak::upgrade).collect()
    })
}

/// Whether any floating tooltip in `window` is currently Alt-locked.
pub(super) fn has_locked_tooltip(window: &Window, cx: &App) -> bool {
    lock_token(window, cx).is_some()
        && cx
            .try_global::<KeywordInspect>()
            .is_some_and(KeywordInspect::has_live_lock)
}

/// The glossary of `window` while the user inspects its keywords: Alt is held there and no text
/// control has the focus.
pub(super) fn inspected_glossary(window: &Window, cx: &App) -> Option<Arc<KeywordGlossary>> {
    let inspect = cx.try_global::<KeywordInspect>()?;
    let id = window_id(window);
    if inspect.held != Some(id) || in_text_control(window) {
        return None;
    }
    inspect.glossaries.get(&id).cloned()
}

/// The glossary of `window`, whose keywords its texts underline and its pinned popups show also
/// while Alt is up.
pub(super) fn glossary(window: &Window, cx: &App) -> Option<Arc<KeywordGlossary>> {
    cx.try_global::<KeywordInspect>()?
        .glossaries
        .get(&window_id(window))
        .cloned()
}

/// Whether the user inspects the keywords of `window`, where they show their popups.
pub(crate) fn is_inspecting(window: &Window, cx: &App) -> bool {
    inspected_glossary(window, cx).is_some()
}

/// The keywords of `glossary` in `text`, from the cache when it has them.
pub(super) fn spans(
    glossary: &Arc<KeywordGlossary>,
    text: &SharedString,
    cx: &App,
) -> Arc<[KeywordSpan]> {
    let Some(inspect) = cx.try_global::<KeywordInspect>() else {
        return glossary.spans(text).into();
    };
    let mut caches = inspect.spans.borrow_mut();
    let cache = caches.entry(glossary.game()).or_default();
    if !Weak::ptr_eq(&cache.glossary, &Arc::downgrade(glossary)) {
        *cache = SpanCache {
            glossary: Arc::downgrade(glossary),
            texts: FxHashMap::default(),
        };
    }
    if let Some(spans) = cache.texts.get(text) {
        return Arc::clone(spans);
    }
    if cache.texts.len() >= SPAN_CACHE_LIMIT {
        cache.texts.clear();
    }
    let spans: Arc<[KeywordSpan]> = glossary.spans(text).into();
    cache.texts.insert(text.clone(), Arc::clone(&spans));
    spans
}

/// Opens the popup of keyword `id`, hovered at `anchor` in the text at `level`: 0 for the text of
/// the window, `k` for the description of the popup `k - 1`. It closes the popups after `level`.
/// A popup does not open for a keyword that an earlier popup shows, so links in a circle end.
pub(super) fn open_popup(
    level: usize,
    id: &str,
    anchor: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let inspect = cx.default_global::<KeywordInspect>();
    let popups = &mut inspect.popups;
    if inspect.held != Some(window_id(window))
        || level > popups.len()
        || popups.get(level).is_some_and(|popup| popup.id == id)
    {
        return;
    }
    popups.truncate(level);
    if popups.iter().all(|popup| popup.id != id) {
        popups.push(KeywordPopup {
            id: id.to_owned(),
            anchor,
        });
    }
    window.refresh();
}

/// The open popup of `window` at `depth`.
pub(super) fn open_popup_at(depth: usize, window: &Window, cx: &App) -> Option<KeywordPopup> {
    let inspect = cx.try_global::<KeywordInspect>()?;
    if inspect.held != Some(window_id(window)) {
        return None;
    }
    inspect.popups.get(depth).cloned()
}

/// Closes the open popups of `window` from `level` on.
pub(super) fn close_from(level: usize, window: &mut Window, cx: &mut App) {
    let inspect = cx.default_global::<KeywordInspect>();
    if inspect.held == Some(window_id(window)) && inspect.popups.len() > level {
        inspect.popups.truncate(level);
        window.refresh();
    }
}

/// Whether a pointer move can open a popup: not during a drag or a press, such as a pan.
pub(super) fn hover_opens(event: &MouseMoveEvent, cx: &App) -> bool {
    event.pressed_button.is_none() && !cx.has_active_drag()
}

/// The open popups of `window`, with its glossary.
pub(super) fn open_popups(
    window: &Window,
    cx: &App,
) -> Option<(Arc<KeywordGlossary>, Vec<KeywordPopup>)> {
    let glossary = inspected_glossary(window, cx)?;
    let inspect = cx.try_global::<KeywordInspect>()?;
    (!inspect.popups.is_empty()).then(|| (glossary, inspect.popups.clone()))
}

/// The ids of the open popups of the app, in the order they opened.
#[cfg(test)]
pub(super) fn open_ids(cx: &App) -> Vec<String> {
    cx.try_global::<KeywordInspect>().map_or_default(|inspect| {
        inspect
            .popups
            .iter()
            .map(|popup| popup.id.clone())
            .collect()
    })
}
