//! Scrolling the page to an option, and the order in which the effects of the options show.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::{Bounds, Context, IntoElement, Pixels, Task, Window, point, px};

use crate::tabs::config::ConfigTab;
use crate::tabs::config::row::OptionModel;
use crate::widgets::breakdown::bounds_probe;

/// How long the outline of a revealed option stays.
const MARK_TIME: Duration = Duration::from_millis(1600);
/// Least distance between a revealed option and an edge of the view.
const EDGE_GAP: f32 = 24.;

/// The option that the page goes to, and the places of the options.
#[derive(Default)]
pub(in crate::tabs::config) struct Reveal {
    /// The option to scroll to when its place is known.
    waiting: Option<String>,
    /// The option with an outline, and the end of the outline.
    marked: Option<(String, Task<()>)>,
    /// The places of the options in the last frames that drew them.
    places: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
}

impl Reveal {
    pub(in crate::tabs::config) fn waits_for(&self, id: &str) -> bool {
        self.waiting.as_deref() == Some(id)
    }

    pub(in crate::tabs::config) fn marks(&self, id: &str) -> bool {
        self.marked.as_ref().is_some_and(|(marked, _)| marked == id)
    }

    /// The space between the left edge of the window and the option with `id`.
    pub(in crate::tabs::config) fn left_of(&self, id: &str) -> Pixels {
        self.places.borrow().get(id).map_or(px(0.), Bounds::left)
    }
}

impl ConfigTab {
    /// Scrolls to the option with `id`. A search that hides the option ends, and its group opens.
    pub(in crate::tabs::config) fn reveal(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.page.entry_of(id).is_none() {
            self.search.update(cx, |search, cx| search.set_text("", cx));
        }
        let subject = self
            .unfiltered
            .as_ref()
            .unwrap_or(&self.page)
            .entry_of(id)
            .map(|(subject, _)| subject);
        if let Some(subject) = subject {
            self.collapsed.remove(&subject);
        }
        self.reveal.waiting = Some(id.to_owned());
        cx.notify();
    }

    fn scroll_to(&mut self, id: String, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        if !self.reveal.waits_for(&id) {
            return;
        }
        self.reveal.waiting = None;
        let (view, offset) = (self.scroll.bounds(), self.scroll.offset());
        let gap = px(EDGE_GAP);
        if bounds.top() < view.top() + gap || bounds.bottom() > view.bottom() - gap {
            let wanted = offset.y + view.center().y - bounds.center().y;
            let least = -self.scroll.max_offset().y;
            self.scroll
                .set_offset(point(offset.x, wanted.clamp(least, px(0.))));
        }
        let task = cx.spawn(async move |tab, cx| {
            cx.background_executor().timer(MARK_TIME).await;
            let _ = tab.update(cx, |tab, cx| {
                tab.reveal.marked = None;
                cx.notify();
            });
        });
        self.reveal.marked = Some((id, task));
        cx.notify();
    }

    /// Reports the place of `option` in the frame, and scrolls to it when `reveals`.
    pub(in crate::tabs::config) fn place_probe(
        &self,
        option: &OptionModel,
        reveals: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let (tab, id) = (cx.weak_entity(), option.option.id.clone());
        let places = Rc::clone(&self.reveal.places);
        bounds_probe(move |bounds, cx| {
            places.borrow_mut().insert(id.clone(), bounds);
            if reveals {
                let (tab, id) = (tab.clone(), id.clone());
                cx.defer(move |cx| {
                    let _ = tab.update(cx, |tab, cx| tab.scroll_to(id, bounds, cx));
                });
            }
        })
    }

    /// Calculates the missing effects after the frame: first of the options in the view, then of
    /// the others in their order on the page.
    pub(in crate::tabs::config) fn queue_effects(&self, window: &Window, cx: &mut Context<Self>) {
        let mut targets = self.page.effect_targets();
        let (effects, scroll) = (self.effects.clone(), self.scroll.clone());
        let places = Rc::clone(&self.reveal.places);
        window.defer(cx, move |_, cx| {
            let view = scroll.bounds();
            targets.sort_by_cached_key(|target| {
                let places = places.borrow();
                !places
                    .get(&target.id)
                    .is_some_and(|place| place.intersects(&view))
            });
            effects.update(cx, |effects, cx| effects.update(targets, cx));
        });
    }
}
