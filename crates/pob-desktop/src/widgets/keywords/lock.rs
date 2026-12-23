//! Alt-lock for floating tooltips: freezes a tooltip's payload and anchor when Alt goes down while
//! it is visible, and unlocks on Alt release, Escape, or window deactivation. A tap of Alt pins the
//! locked tooltip.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, InteractiveElement, IntoElement, ParentElement, Pixels, Styled,
    Window, canvas, div,
};

use super::{pin, state};

/// Renders the card of a pinned tooltip.
pub(super) type CardRender = Rc<dyn Fn(&mut Window, &mut App) -> Option<AnyElement>>;

/// The frozen payload of a floating tooltip, which a tap of Alt pins.
pub(crate) trait TooltipCard: Clone + 'static {
    /// Names what the tooltip shows. A second tap on a tooltip with the id of a pinned one closes
    /// the pinned popups.
    fn id(&self) -> String;

    /// The card without its position. `None` while it has nothing to show, such as before its
    /// text loads: it then cannot be pinned.
    fn card(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement>;
}

#[cfg(test)]
impl TooltipCard for () {
    fn id(&self) -> String {
        String::new()
    }

    fn card(&self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        None
    }
}

/// A locked tooltip, as a tap of Alt pins it.
pub(super) struct LockedCard {
    pub(super) id: String,
    render: RefCell<CardRender>,
    /// Where the locked tooltip drew last.
    drawn: Cell<Option<Bounds<Pixels>>>,
    /// Whether a tap pinned the tooltip.
    pinned: Cell<bool>,
}

impl LockedCard {
    fn new<T: TooltipCard>(value: &T) -> Self {
        Self {
            id: pin_id(value),
            render: RefCell::new(render_of(value)),
            drawn: Cell::new(None),
            pinned: Cell::new(false),
        }
    }

    pub(super) fn render(&self) -> CardRender {
        Rc::clone(&self.render.borrow())
    }

    pub(super) fn set_pinned(&self) {
        self.pinned.set(true);
    }

    pub(super) const fn drawn(&self) -> Option<Bounds<Pixels>> {
        self.drawn.get()
    }
}

/// The id of `card` when it is pinned, apart from the ids of the keywords.
pub(super) fn pin_id(card: &impl TooltipCard) -> String {
    format!("tooltip-{}", card.id())
}

fn render_of<T: TooltipCard>(value: &T) -> CardRender {
    let value = value.clone();
    Rc::new(move |window, cx| value.card(window, cx))
}

/// Step returned by [`TooltipLock::step`] for callers whose capture needs `&mut self`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockStep {
    /// Not locked (either Alt is not held, or Alt went down with no tooltip visible).
    Idle,
    /// A new Alt hold just started; call [`TooltipLock::capture`] with the currently visible
    /// tooltip payload (if any).
    Capture,
    /// Currently locked; keep rendering the frozen payload.
    Locked,
    /// A previously locked tooltip just unlocked; reconcile live hover.
    Unlocked,
}

/// Outcome of synchronizing a [`TooltipLock`] with the window's current Alt-inspect state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LockSync {
    /// Whether the tooltip is locked after synchronizing.
    pub(crate) locked: bool,
    /// Whether a previously locked tooltip just unlocked on this call.
    pub(crate) unlocked: bool,
}

/// Frozen payload paired with its card, which keeps the window's global lock state active until
/// this entry is cleared, unlocked, or dropped.
struct LockedValue<T> {
    value: T,
    card: Rc<LockedCard>,
}

/// Holds a floating tooltip's frozen payload `T` while Alt locks it in place so the pointer can
/// move into the tooltip and hover its keywords.
pub(crate) struct TooltipLock<T> {
    /// The lock epoch last observed. Prevents a tooltip that opens after Alt went down from
    /// locking mid-hold.
    seen_epoch: Option<u64>,
    /// The frozen payload while locked for `seen_epoch`.
    locked: Option<LockedValue<T>>,
    /// The id of the tooltip that a tap pinned, until [`hides_live`](Self::hides_live) gets
    /// another one.
    pinned: Option<String>,
}

impl<T> Default for TooltipLock<T> {
    fn default() -> Self {
        Self {
            seen_epoch: None,
            locked: None,
            pinned: None,
        }
    }
}

impl<T> TooltipLock<T> {
    /// Whether the tooltip is currently locked.
    #[must_use]
    pub(crate) const fn is_locked(&self) -> bool {
        self.locked.is_some()
    }

    /// Whether another floating tooltip in `window` is currently Alt-locked, so this unlocked
    /// tooltip should stay hidden until the lock releases.
    #[must_use]
    pub(crate) fn blocked_by_other(&self, window: &Window, cx: &App) -> bool {
        !self.is_locked() && state::has_locked_tooltip(window, cx)
    }

    /// The frozen payload while locked.
    #[must_use]
    pub(crate) const fn locked(&self) -> Option<&T> {
        match &self.locked {
            Some(entry) => Some(&entry.value),
            None => None,
        }
    }

    /// `card`, the locked tooltip without its position. It occludes the elements behind it, so
    /// that the pointer can enter it, and a tap of Alt pins it where it draws.
    pub(crate) fn frame(&self, card: impl IntoElement) -> Div {
        let locked = self.locked.as_ref().map(|entry| Rc::clone(&entry.card));
        div()
            .occlude()
            .relative()
            .child(card)
            .children(locked.map(|locked| {
                canvas(
                    move |bounds, _, _| locked.drawn.set(Some(bounds)),
                    |_, (), _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            }))
    }

    /// Unlocks immediately (for example when a modal opens, the build changes, or the view pans).
    /// Keeps `seen_epoch` so the tooltip does not re-lock during the same Alt hold.
    pub(crate) fn clear(&mut self) {
        self.locked = None;
    }

    /// Advances the lock state for `window` without running a closure. When this returns
    /// [`LockStep::Capture`], call [`capture`](Self::capture) with the currently visible tooltip.
    pub(crate) fn step(&mut self, window: &Window, cx: &App) -> LockStep {
        let Some(epoch) = state::lock_token(window, cx) else {
            self.seen_epoch = None;
            let Some(entry) = self.locked.take() else {
                return LockStep::Idle;
            };
            if entry.card.pinned.get() {
                self.pinned = Some(entry.card.id.clone());
            }
            return LockStep::Unlocked;
        };
        if self.seen_epoch != Some(epoch) {
            self.seen_epoch = Some(epoch);
            self.locked = None;
            return LockStep::Capture;
        }
        if self.locked.is_some() {
            LockStep::Locked
        } else {
            LockStep::Idle
        }
    }
}

impl<T: TooltipCard> TooltipLock<T> {
    /// Whether the tooltip `live` of the hovered element stays hidden, because a tap pinned it and
    /// it would only draw behind the pin. It shows again when the pointer leaves the element, or
    /// when the pin is dragged or closed.
    pub(crate) fn hides_live(&mut self, live: Option<&T>, window: &Window, cx: &App) -> bool {
        let hides = self.pinned.as_ref().is_some_and(|pinned| {
            live.is_some_and(|live| pin_id(live) == *pinned)
                && pin::is_pinned_in_place(pinned, window, cx)
        });
        if !hides {
            self.pinned = None;
        }
        hides
    }

    /// Changes the frozen payload while locked (for example to populate an in-flight async
    /// tooltip load that started before Alt went down).
    pub(crate) fn update_locked(&mut self, update: impl FnOnce(&mut T)) {
        if let Some(entry) = &mut self.locked {
            update(&mut entry.value);
            entry.card.render.replace(render_of(&entry.value));
        }
    }

    /// Stores the frozen tooltip payload for the epoch just started by [`LockStep::Capture`].
    /// Returns whether a tooltip was locked.
    pub(crate) fn capture(&mut self, value: Option<T>, cx: &App) -> bool {
        self.locked = value.map(|value| {
            let card = Rc::new(LockedCard::new(&value));
            state::acquire_tooltip_lock(&card, cx);
            LockedValue { value, card }
        });
        self.locked.is_some()
    }

    /// Synchronizes the lock with the window's current Alt-inspect state. When a new Alt hold
    /// begins, calls `capture` once to freeze the currently visible tooltip (if any).
    pub(crate) fn sync(
        &mut self,
        window: &Window,
        cx: &App,
        capture: impl FnOnce() -> Option<T>,
    ) -> LockSync {
        match self.step(window, cx) {
            LockStep::Capture => LockSync {
                locked: self.capture(capture(), cx),
                unlocked: false,
            },
            LockStep::Locked => LockSync {
                locked: true,
                unlocked: false,
            },
            LockStep::Unlocked => LockSync {
                locked: false,
                unlocked: true,
            },
            LockStep::Idle => LockSync {
                locked: false,
                unlocked: false,
            },
        }
    }
}
