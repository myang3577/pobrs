//! The keyboard focus as a hover: an element that shows a preview while the pointer is on it shows
//! it while it or one of its children has the focus too.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, FocusHandle, InteractiveElement, ParentElement, Pixels, Styled,
    Subscription, Window,
};
use rubigo::{Theme, focus_ring};

use crate::widgets::breakdown::bounds_probe;

/// The window bounds of an element, measured when it paints.
pub(crate) type BoundsCell = Rc<Cell<Bounds<Pixels>>>;

/// Reports when the focus enters or leaves an element and its children. Give the element the
/// handle with `track_focus`.
pub(crate) struct FocusWithin {
    pub(crate) handle: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl FocusWithin {
    pub(crate) fn new<T: 'static>(
        window: &mut Window,
        cx: &mut Context<T>,
        on_change: impl Fn(&mut T, bool, &mut Context<T>) + Clone + 'static,
    ) -> Self {
        let handle = cx.focus_handle();
        let on_enter = on_change.clone();
        // Focus listeners run while the window draws, which ignores a redraw request; deferring
        // the change lets it redraw.
        let subscriptions = [
            cx.on_focus_in(&handle, window, move |_, window, cx| {
                let on_change = on_enter.clone();
                cx.defer_in(window, move |view, _, cx| on_change(view, true, cx));
            }),
            cx.on_focus_out(&handle, window, move |_, _, window, cx| {
                let on_change = on_change.clone();
                cx.defer_in(window, move |view, _, cx| on_change(view, false, cx));
            }),
        ];
        Self {
            handle,
            _subscriptions: subscriptions,
        }
    }

    /// Makes the element a tab stop, or not.
    pub(crate) fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.handle = self.handle.tab_stop(tab_stop);
        self
    }
}

/// The focus of an element with a preview, and its bounds, which place the preview.
struct Target {
    focus: FocusWithin,
    bounds: BoundsCell,
}

/// The elements of a view whose focus shows a preview, by key.
pub(crate) struct FocusTargets<K> {
    targets: HashMap<K, Target>,
    /// Whether the element of a key is a tab stop. An element without it holds a control that is.
    tab_stop: fn(&K) -> bool,
}

/// Elements that are tab stops.
impl<K: Clone + Eq + Hash + 'static> Default for FocusTargets<K> {
    fn default() -> Self {
        Self::with_tab_stops(|_| true)
    }
}

impl<K: Clone + Eq + Hash + 'static> FocusTargets<K> {
    /// Elements that are tab stops when `tab_stop` is true for their key.
    pub(crate) fn with_tab_stops(tab_stop: fn(&K) -> bool) -> Self {
        Self {
            targets: HashMap::new(),
            tab_stop,
        }
    }

    /// Keeps the elements of `keys` and drops the others. The focus of an element calls
    /// `on_change` with its key, whether it has the focus, and its bounds.
    pub(crate) fn sync<T: 'static>(
        &mut self,
        keys: impl IntoIterator<Item = K>,
        window: &mut Window,
        cx: &mut Context<T>,
        on_change: impl Fn(&mut T, &K, bool, &BoundsCell, &mut Context<T>) + Clone + 'static,
    ) {
        let keys: HashSet<K> = keys.into_iter().collect();
        self.targets.retain(|key, _| keys.contains(key));
        for key in keys {
            if self.targets.contains_key(&key) {
                continue;
            }
            let bounds = BoundsCell::default();
            let (owned, measured, on_change) = (key.clone(), Rc::clone(&bounds), on_change.clone());
            let focus = FocusWithin::new(window, cx, move |view: &mut T, focused, cx| {
                on_change(view, &owned, focused, &measured, cx);
            })
            .tab_stop((self.tab_stop)(&key));
            self.targets.insert(key, Target { focus, bounds });
        }
    }

    /// `element` as the element of `key`: it takes the focus with the focus ring of the controls,
    /// and measures its bounds, which it returns. An unknown key measures the bounds only.
    pub(crate) fn track<E>(&self, key: &K, element: E, cx: &App) -> (E, BoundsCell)
    where
        E: InteractiveElement + ParentElement + Styled,
    {
        let target = self.targets.get(key);
        let bounds = target.map_or_else(BoundsCell::default, |target| Rc::clone(&target.bounds));
        let probe = Rc::clone(&bounds);
        let element = element
            .relative()
            .child(bounds_probe(move |area, _| probe.set(area)));
        let Some(target) = target else {
            return (element, bounds);
        };
        let theme = Theme::get(cx);
        let element = element
            .track_focus(&target.focus.handle)
            .focus_visible(|style| focus_ring(style, theme));
        (element, bounds)
    }

    /// The focus handle of the first element whose key matches `find`.
    #[cfg(test)]
    pub(crate) fn handle(&self, find: impl Fn(&K) -> bool) -> Option<FocusHandle> {
        self.targets
            .iter()
            .find(|(key, _)| find(key))
            .map(|(_, target)| target.focus.handle.clone())
    }
}
