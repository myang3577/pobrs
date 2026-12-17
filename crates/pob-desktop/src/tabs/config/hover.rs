//! The hovered row and the pointed list entry of the tab, which choose the tooltip and the stat
//! change to calculate.

use gpui::Context;

use super::ConfigTab;
use super::preview::PreviewTarget;
use super::row::find_option;

/// The row under the pointer and the list entry that an open list points at.
#[derive(Default)]
pub(super) struct Hover {
    /// The id of the hovered option.
    row: Option<String>,
    /// The id of the option with an open list, and the pointed entry.
    pointed: Option<(String, usize)>,
}

impl Hover {
    /// Whether the tooltip of the option shows: its row is hovered or its list is open.
    pub(super) fn shows(&self, id: &str) -> bool {
        self.row.as_deref() == Some(id) || self.list_open(id)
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
    pub(super) fn set_hovered(&mut self, id: &str, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.hover.row = Some(id.to_owned());
        } else if self.hover.row.as_deref() == Some(id) {
            self.hover.row = None;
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
        let target = self
            .hover
            .active()
            .filter(|_| self.shows_diffs(cx))
            .and_then(|id| {
                let option = find_option(&self.frame, id)?;
                let value = option.preview_value(self.hover.pointed(id))?;
                Some(PreviewTarget::Option(id.to_owned(), value))
            });
        let store = self.store.clone();
        self.preview
            .update(cx, |preview, cx| preview.update(target, &store, cx));
    }
}
