//! Socket Groups list with `New`/`Delete All`/`Delete` actions, click/right-click/Ctrl-click
//! shortcuts, drag-and-drop reorder, keyboard navigation, and hover tooltips.

mod render;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    Bounds, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, Pixels,
    ScrollHandle, Subscription, Task, Window, px,
};
use pob_build::GroupGemStates;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::views::skill_views::clipboard::format_skill_group;

use crate::actions::in_text_control;
use crate::session::SessionController;
use crate::sidebar::group_tooltip::{GroupTooltipLine, group_tooltip_lines};

/// Events emitted by [`SocketGroupsList`] to [`crate::tabs::skills::SkillsTab`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SocketGroupsEvent {
    /// User selected socket group `index`.
    Select(usize),
    /// User clicked `New`.
    NewGroup,
    /// User requested deleting socket group `index` (via button or Delete/Backspace key).
    RequestDelete(usize),
    /// User clicked `Delete All`.
    RequestDeleteAll,
    /// User reordered group `from` to `to` via drag-and-drop.
    MoveGroup { from: usize, to: usize },
}

pub(super) struct HoverTooltipCache {
    pub(super) group_index: usize,
    pub(super) revision: u64,
    pub(super) lines: Vec<GroupTooltipLine>,
}

/// Scrollable Socket Groups listbox with header buttons and hover tooltip.
pub(crate) struct SocketGroupsList {
    pub(super) session: Entity<SessionController>,
    pub(super) selected_index: Option<usize>,
    pub(super) hovered_index: Option<usize>,
    pub(super) hovered_top: Pixels,
    pub(super) list_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) tooltip_revision: u64,
    pub(super) tooltip_cache: Option<HoverTooltipCache>,
    tooltip_task: Option<Task<()>>,
    pub(super) manifest: Option<Arc<GameAssetManifest>>,
    pub(super) focus_handle: FocusHandle,
    pub(super) scroll: ScrollHandle,
    _subscription: Subscription,
}

impl EventEmitter<SocketGroupsEvent> for SocketGroupsList {}

impl SocketGroupsList {
    /// Creates the Socket Groups list bound to `session`.
    pub(crate) fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&session, |this, _, cx| this.sync_session(cx));
        let mut list = Self {
            session,
            selected_index: None,
            hovered_index: None,
            hovered_top: px(0.),
            list_bounds: Rc::new(Cell::new(Bounds::default())),
            tooltip_revision: 0,
            tooltip_cache: None,
            tooltip_task: None,
            manifest: None,
            focus_handle: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            _subscription: subscription,
        };
        list.sync_session(cx);
        list
    }

    /// Updates which row appears selected.
    pub(crate) fn set_selected(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.selected_index != index {
            self.selected_index = index;
            cx.notify();
        }
    }

    fn sync_session(&mut self, cx: &mut Context<Self>) {
        let (revision, manifest) = {
            let session = self.session.read(cx);
            let game = session.active_game();
            let manifest = session
                .build_session()
                .assets()
                .game_asset_manifest(game)
                .ok()
                .flatten();
            (session.build_revision(), manifest)
        };
        self.manifest = manifest;
        if self.tooltip_revision != revision {
            self.tooltip_revision = revision;
            self.tooltip_cache = None;
            self.tooltip_task = None;
        }
        cx.notify();
    }

    pub(super) fn set_hovered(
        &mut self,
        index: usize,
        row_top: Pixels,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        if !hovered {
            if self.hovered_index == Some(index) {
                self.hovered_index = None;
                self.tooltip_task = None;
                cx.notify();
            }
            return;
        }
        self.hovered_index = Some(index);
        self.hovered_top = row_top;

        let (group, revision) = {
            let session = self.session.read(cx);
            let Some(group) = session.build().and_then(|b| b.skills.get(index)).cloned() else {
                return;
            };
            (group, session.build_revision())
        };

        if self
            .tooltip_cache
            .as_ref()
            .is_some_and(|c| c.group_index == index && c.revision == revision)
        {
            cx.notify();
            return;
        }

        self.tooltip_revision = revision;
        let query = self
            .session
            .read(cx)
            .query(move |session| session.skill_group_gem_states(index), cx);
        self.tooltip_task = Some(cx.spawn(async move |this, cx| {
            let result: Result<GroupGemStates, _> = query.await;
            let _ = this.update(cx, |list, cx| {
                if list.session.read(cx).build_revision() != revision
                    || list.tooltip_revision != revision
                {
                    return;
                }
                if let Ok(states) = result {
                    let lines = group_tooltip_lines(&group, &states);
                    list.tooltip_cache = Some(HoverTooltipCache {
                        group_index: index,
                        revision,
                        lines,
                    });
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if in_text_control(window) {
            return;
        }
        let mods = event.keystroke.modifiers;
        let primary = mods.control || mods.platform;
        if primary && !mods.alt && !mods.shift && event.keystroke.key.eq_ignore_ascii_case("c") {
            if let Some(index) = self.selected_index
                && let Some(group) = self
                    .session
                    .read(cx)
                    .build()
                    .and_then(|b| b.skills.get(index))
                && group.source.is_none()
            {
                let text = format_skill_group(group);
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                cx.stop_propagation();
            }
            return;
        }
        if primary || mods.alt || mods.shift {
            return;
        }
        let count = self.session.read(cx).build().map_or(0, |b| b.skills.len());
        if count == 0 {
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => {
                let next = self.selected_index.map_or(0, |i| (i + 1) % count);
                cx.emit(SocketGroupsEvent::Select(next));
                cx.stop_propagation();
            }
            "up" => {
                let next = self
                    .selected_index
                    .map_or(count - 1, |i| (i + count - 1) % count);
                cx.emit(SocketGroupsEvent::Select(next));
                cx.stop_propagation();
            }
            "home" => {
                cx.emit(SocketGroupsEvent::Select(0));
                cx.stop_propagation();
            }
            "end" => {
                cx.emit(SocketGroupsEvent::Select(count - 1));
                cx.stop_propagation();
            }
            "delete" | "backspace" => {
                if let Some(index) = self.selected_index {
                    cx.emit(SocketGroupsEvent::RequestDelete(index));
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    }
}
