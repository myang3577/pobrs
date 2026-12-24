//! The hovered row and the pointed list entry of the tab, which choose the tooltip and the stat
//! change to calculate. The keyboard focus in a row counts as a hover.

use std::time::Duration;

use gpui::{Context, Task, Window};

use super::ConfigTab;
use super::preview::PreviewTarget;
use crate::widgets::input::focus_within::FocusWithin;

/// The pause before the tooltip of a row, so that a pointer that passes over the tiles covers
/// none of them.
const TOOLTIP_DELAY: Duration = Duration::from_millis(300);

/// The row under the pointer and the list entry that an open list points at.
#[derive(Default)]
pub(super) struct Hover {
    /// The id of the hovered option.
    row: Option<String>,
    /// Whether the pause before the tooltip of the hovered option is over.
    rested: bool,
    /// The pause before the tooltip.
    pause: Option<Task<()>>,
    /// The id of the option with an open list, and the pointed entry.
    pointed: Option<(String, usize)>,
}

impl Hover {
    /// Whether the tooltip of the option shows: the pointer rests on its row or its
    /// list is open.
    pub(super) fn shows(&self, id: &str) -> bool {
        (self.rested && self.row.as_deref() == Some(id)) || self.list_open(id)
    }

    /// Whether the list of the option is open.
    pub(super) fn list_open(&self, id: &str) -> bool {
        self.pointed.as_ref().is_some_and(|(open, _)| open == id)
    }

    /// The pointed entry of the list of the option.
    pub(super) fn pointed(&self, id: &str) -> Option<usize> {
        self.pointed
            .as_ref()
            .filter(|(open, _)| open == id)
            .map(|(_, index)| *index)
    }

    /// The option that the tooltip is for.
    fn active(&self) -> Option<&str> {
        self.pointed
            .as_ref()
            .map(|(id, _)| id.as_str())
            .or(self.row.as_deref())
    }
}

impl ConfigTab {
    /// Makes the focus in the row of the option count as a hover.
    pub(super) fn sync_row_focus(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.row_focus.contains_key(id) {
            let owned = id.to_owned();
            let focus = FocusWithin::new(window, cx, move |tab: &mut Self, focused, cx| {
                tab.set_hovered(&owned, focused, cx);
            });
            self.row_focus.insert(id.to_owned(), focus);
        }
    }

    pub(super) fn set_hovered(&mut self, id: &str, hovered: bool, cx: &mut Context<Self>) {
        let current = self.hover.row.as_deref() == Some(id);
        if hovered == current {
            return;
        }
        if hovered {
            self.hover.row = Some(id.to_owned());
            self.hover.rested = false;
            self.hover.pause = Some(cx.spawn(async move |tab, cx| {
                cx.background_executor().timer(TOOLTIP_DELAY).await;
                let _ = tab.update(cx, |tab, cx| {
                    tab.hover.rested = true;
                    cx.notify();
                });
            }));
        } else {
            self.hover.row = None;
            self.hover.pause = None;
        }
        self.refresh_preview(cx);
        cx.notify();
    }

    pub(super) fn set_pointed(&mut self, id: &str, pointed: Option<usize>, cx: &mut Context<Self>) {
        match pointed {
            Some(index) => self.hover.pointed = Some((id.to_owned(), index)),
            None if self.hover.list_open(id) => self.hover.pointed = None,
            None => {}
        }
        self.refresh_preview(cx);
        cx.notify();
    }

    /// Calculates the stat change of a click on the hovered option, as the tooltip of upstream
    /// shows it. Upstream previews no invalid option.
    pub(super) fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        let target = self.hover.active().and_then(|id| {
            let option = self.option(id)?;
            let value = option.preview_value(self.hover.pointed(id))?;
            Some(PreviewTarget::Option(id.to_owned(), value))
        });
        let session = self.session.clone();
        self.preview
            .update(cx, |preview, cx| preview.update(target, &session, cx));
    }
}
