//! The panel of the socket groups: the skill set, `New`, and the list with its context menu,
//! drag-and-drop reorder, keyboard navigation, and hover tooltips. Copy and Delete act on the
//! hovered group, else the selected one.

mod menu;
mod render;
mod row;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, FocusHandle, IntoElement, KeyDownEvent,
    Pixels, ScrollHandle, Subscription, Task, Window, px,
};
use pob_build::GroupGemStates;
use pob_data_gen::assets::GameAssetManifest;

use crate::actions::in_text_control;
use crate::session::SessionController;
use crate::sidebar::group_tooltip::{GroupTooltipLine, group_tooltip_lines, render_group_tooltip};
use crate::widgets::keywords::{TooltipCard, TooltipLock};
use crate::widgets::sets::BuildSetSelector;

/// Events emitted by [`SocketGroupsList`] to [`crate::tabs::skills::SkillsTab`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SocketGroupsEvent {
    /// User selected socket group `index`.
    Select(usize),
    /// User clicked `New`.
    NewGroup,
    /// User requested deleting socket group `index` (via menu or Delete/Backspace key).
    RequestDelete(usize),
    /// User chose "Duplicate" in the menu of socket group `index`.
    Duplicate(usize),
    /// User chose "Delete all..." in the menu of the panel.
    RequestDeleteAll,
    /// User reordered group `from` to `to` via drag-and-drop.
    MoveGroup { from: usize, to: usize },
}

pub(super) struct HoverTooltipCache {
    pub(super) group_index: usize,
    pub(super) revision: u64,
    pub(super) lines: Vec<GroupTooltipLine>,
}

/// Frozen socket group tooltip and its position while Alt locks it in place.
#[derive(Clone)]
pub(super) struct LockedGroupTooltip {
    pub(super) pos: gpui::Point<Pixels>,
    pub(super) lines: Vec<GroupTooltipLine>,
}

impl TooltipCard for LockedGroupTooltip {
    fn id(&self) -> String {
        format!("group-{:?}", self.lines)
    }

    fn card(&self, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        Some(render_group_tooltip(&self.lines, cx).into_any_element())
    }
}

/// Panel with the skill set and the scrollable list of socket groups.
pub(crate) struct SocketGroupsList {
    pub(super) session: Entity<SessionController>,
    pub(super) skill_set: Entity<BuildSetSelector>,
    pub(super) selected_index: Option<usize>,
    pub(super) hovered_index: Option<usize>,
    pub(super) hovered_top: Pixels,
    pub(super) list_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) tooltip_revision: u64,
    pub(super) tooltip_cache: Option<HoverTooltipCache>,
    pub(super) tooltip_lock: TooltipLock<LockedGroupTooltip>,
    tooltip_task: Option<Task<()>>,
    pub(super) manifest: Option<Arc<GameAssetManifest>>,
    pub(super) focus_handle: FocusHandle,
    /// Scrolls the list, and scrolls the row that the keys select into view.
    pub(super) scroll_handle: ScrollHandle,
    _subscription: Subscription,
}

impl EventEmitter<SocketGroupsEvent> for SocketGroupsList {}

impl SocketGroupsList {
    /// Creates the panel bound to `session` with the selector `skill_set`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        skill_set: Entity<BuildSetSelector>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.observe(&session, |this, _, cx| this.sync_session(cx));
        let mut list = Self {
            session,
            skill_set,
            selected_index: None,
            hovered_index: None,
            hovered_top: px(0.),
            list_bounds: Rc::new(Cell::new(Bounds::default())),
            tooltip_revision: 0,
            tooltip_cache: None,
            tooltip_lock: TooltipLock::default(),
            tooltip_task: None,
            manifest: None,
            focus_handle: cx.focus_handle().tab_stop(true),
            scroll_handle: ScrollHandle::new(),
            _subscription: subscription,
        };
        list.sync_session(cx);
        list
    }

    /// Updates which row appears selected, and scrolls it into view.
    pub(crate) fn set_selected(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.selected_index != index {
            self.selected_index = index;
            if let Some(index) = index {
                self.scroll_handle.scroll_to_item(index);
            }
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

    /// The hovered group, else the selected one: the group that Copy and Delete act on.
    fn target_index(&self) -> Option<usize> {
        self.hovered_index.or(self.selected_index)
    }

    /// Copies the hovered group, else the selected one, as upstream "Copy" (Mod+C).
    pub(crate) fn copy_group(&self, cx: &mut Context<Self>) {
        if let Some(index) = self.target_index() {
            self.copy_group_at(index, cx);
        }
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
        if mods.control || mods.platform || mods.alt || mods.shift {
            return;
        }
        let count = self.session.read(cx).build().map_or(0, |b| b.skills.len());
        if count == 0 {
            return;
        }
        let target = match event.keystroke.key.as_str() {
            "down" => Some(self.selected_index.map_or(0, |i| (i + 1) % count)),
            "up" => Some(
                self.selected_index
                    .map_or(count - 1, |i| (i + count - 1) % count),
            ),
            "home" => Some(0),
            "end" => Some(count - 1),
            _ => None,
        };
        if let Some(index) = target {
            cx.emit(SocketGroupsEvent::Select(index));
            self.scroll_handle.scroll_to_item(index);
            cx.stop_propagation();
            return;
        }
        if matches!(event.keystroke.key.as_str(), "delete" | "backspace")
            && let Some(index) = self.target_index()
        {
            cx.emit(SocketGroupsEvent::RequestDelete(index));
            cx.stop_propagation();
        }
    }
}
