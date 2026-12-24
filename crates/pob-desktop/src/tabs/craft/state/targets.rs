//! The modifiers that a method can put on the item, which the modifier picker lists.

use std::sync::Arc;

use gpui::{Context, Task};
use pob_core::Game;
use pob_craft::item::Influence;
use pob_session::crafting::calculator::{TargetGroup, target_groups};

use super::CraftState;

/// What the list of modifiers depends on: the base, the item level, and the influences.
type Key = (Game, u32, u16, Vec<Influence>);

/// The list of the last item, and the running work for it.
#[derive(Default)]
pub(super) struct Targets {
    key: Option<Key>,
    groups: Option<Arc<[TargetGroup]>>,
    _task: Option<Task<()>>,
}

impl CraftState {
    /// Every modifier that a method can put on the item, by side and text. `None` while it loads:
    /// the state notifies when it is there.
    pub(in crate::tabs::craft) fn target_groups(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<Arc<[TargetGroup]>> {
        let bench = self.bench()?;
        let item = bench.item().clone();
        let game = Arc::clone(bench.game());
        let key = (
            self.game,
            item.base,
            item.item_level,
            item.influences.clone(),
        );
        if self.targets.key.as_ref() == Some(&key) {
            return self.targets.groups.clone();
        }
        let request = self
            .session
            .read(cx)
            .query(move |_| Ok(target_groups(&game, &item)), cx);
        let task = cx.spawn(async move |state, cx| {
            let groups = request.await.unwrap_or_default();
            let _ = state.update(cx, |state, cx| {
                state.targets.groups = Some(groups.into());
                cx.notify();
            });
        });
        self.targets = Targets {
            key: Some(key),
            groups: None,
            _task: Some(task),
        };
        None
    }
}
