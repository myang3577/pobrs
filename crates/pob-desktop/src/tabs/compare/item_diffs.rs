//! The stat changes on the item cards of the Compare tab. As upstream
//! `ItemsTab:AddItemTooltip`, they are the changes of the build that owns the tooltip: the active
//! build for its own items and the power report rows, the compared build for its items.

use gpui::{Context, Entity, Task};
use pob_build::ComparedItem;

use crate::session::SessionController;
use crate::widgets::item_card::{COMPARE_DELAY, ItemDiffSection, delayed_query};

/// The build whose stat changes an item card shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DiffBuild {
    /// The active build.
    Active,
    /// The compared build at this 0-based position.
    Compared(usize),
}

/// The stat changes that a card shows: of `item` in each place of `build` that it fits.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ItemDiffsRequest {
    pub(super) build: DiffBuild,
    pub(super) item: ComparedItem,
    /// The revision of `build`, so that an edit of the build calculates the changes again.
    pub(super) revision: u64,
}

/// The stat changes of the last requested card, calculated on the background executor.
#[derive(Default)]
pub(super) struct ItemDiffs {
    request: Option<ItemDiffsRequest>,
    sections: Vec<ItemDiffSection>,
    task: Option<Task<()>>,
}

impl ItemDiffs {
    /// The stat changes of `request`. Empty until they are calculated.
    pub(super) fn sections(&self, request: &ItemDiffsRequest) -> Vec<ItemDiffSection> {
        if self.request.as_ref() == Some(request) {
            self.sections.clone()
        } else {
            Vec::new()
        }
    }

    /// Calculates the stat changes of `request`, unless they are calculated or are being
    /// calculated. `access` finds these changes in the view `V` that owns them.
    pub(super) fn load<V: 'static>(
        &mut self,
        request: &ItemDiffsRequest,
        session: &Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) {
        if self.request.as_ref() == Some(request) {
            return;
        }
        self.request = Some(request.clone());
        self.sections.clear();
        let asked = request.clone();
        let session = session.clone();
        self.task = Some(cx.spawn(async move |view, cx| {
            let (build, item) = (asked.build, asked.item.clone());
            let query = delayed_query(
                &session,
                COMPARE_DELAY,
                move |session| match build {
                    DiffBuild::Active => session.compare_item(&item, None),
                    DiffBuild::Compared(index) => {
                        session.compare_compared_build_item(index, &item, None)
                    }
                },
                cx,
            );
            let sections = query
                .await
                .map_or_default(|comparisons| ItemDiffSection::from_comparisons(&comparisons));
            let _ = view.update(cx, |view, cx| {
                let diffs = access(view);
                if diffs.request.as_ref() == Some(&asked) {
                    diffs.sections = sections;
                    diffs.task = None;
                    cx.notify();
                }
            });
        }));
    }
}
