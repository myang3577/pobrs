//! Skills workspace tab: Skill set selector, Socket Groups list, Usage Tips, Gem Options, and
//! selected socket group editor with gem table, search combobox, and tooltips.

mod confirm_modal;
mod detail;
mod side;
#[cfg(test)]
mod tests;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use pob_build::PlannerNoteTarget;
use pob_core::Game;
use pob_session::views::skill_views::clipboard::{format_skill_group, parse_skill_group_text};
use pob_session::views::skill_views::display::socket_group_display_label;
use rubigo::{MenuItem, ScrollArea, ScrollAxes, Scrollbar};

use confirm_modal::{ConfirmModalKind, render_confirm_modal};
use detail::{SkillGroupDetail, SkillGroupDetailEvent};
use side::{GemOptionsPanel, SocketGroupsEvent, SocketGroupsList, render_usage_tips};

use crate::dialogs::planner_note::{PlannerNoteEvent, PlannerNoteModal};
use crate::session::{EditOutcome, SessionController};
use crate::widgets::sets::BuildSetSelector;

const SIDE_COLUMN_WIDTH_PX: f32 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionTarget {
    Index(usize),
    Last,
}

/// Skills workspace tab view entity.
pub struct SkillsTab {
    session: Entity<SessionController>,
    skill_set_selector: Entity<BuildSetSelector>,
    socket_list: Entity<SocketGroupsList>,
    gem_options: Entity<GemOptionsPanel>,
    detail: Entity<SkillGroupDetail>,
    context_key: (Game, Option<u32>),
    build_generation: u64,
    selection: Option<SelectionTarget>,
    confirm_modal: Option<ConfirmModalKind>,
    planner_note: Option<(Entity<PlannerNoteModal>, Subscription)>,
    scroll_handle: ScrollHandle,
    detail_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl SkillsTab {
    /// Creates the Skills tab bound to `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let skill_set_selector = cx.new(|cx| BuildSetSelector::skill_set(session.clone(), cx));
        let socket_list = cx.new(|cx| SocketGroupsList::new(session.clone(), cx));
        let gem_options = cx.new(|cx| GemOptionsPanel::new(session.clone(), window, cx));
        let detail = cx.new(|cx| SkillGroupDetail::new(session.clone(), window, cx));

        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.observe(&skill_set_selector, |_, _, cx| cx.notify()),
            cx.subscribe_in(&socket_list, window, Self::on_socket_list_event),
            cx.subscribe_in(&detail, window, Self::on_detail_event),
        ];

        let mut tab = Self {
            session,
            skill_set_selector,
            socket_list,
            gem_options,
            detail,
            context_key: (Game::Poe1, None),
            build_generation: 0,
            selection: None,
            confirm_modal: None,
            planner_note: None,
            scroll_handle: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// Whether any modal owned by this tab (set manager, delete confirm, or planner note) is open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &App) -> bool {
        self.confirm_modal.is_some()
            || self.planner_note.is_some()
            || self.skill_set_selector.read(cx).is_manager_open()
    }

    /// Returns any open dialogs owned by this tab for mounting in the shell modal layer.
    #[must_use]
    pub fn render_dialogs(&self, tab: &WeakEntity<Self>, cx: &App) -> Vec<AnyElement> {
        let mut dialogs = Vec::new();
        if let Some(dialog) = self.skill_set_selector.read(cx).render_dialog() {
            dialogs.push(dialog);
        }
        if let Some((modal, _)) = &self.planner_note {
            dialogs.push(modal.clone().into_any_element());
        }
        if let Some(kind) = &self.confirm_modal {
            let confirm_tab = tab.clone();
            let close_tab = tab.clone();
            dialogs.push(render_confirm_modal(
                kind,
                move |_, cx| {
                    let _ = confirm_tab.update(cx, Self::execute_confirm_modal);
                },
                move |_, cx| {
                    let _ = close_tab.update(cx, |this, cx| {
                        this.confirm_modal = None;
                        cx.notify();
                    });
                },
                cx,
            ));
        }
        dialogs
    }

    /// Embedded skill set selector entity.
    #[must_use]
    pub const fn skill_set_selector(&self) -> &Entity<BuildSetSelector> {
        &self.skill_set_selector
    }

    /// Currently resolved selected socket group index, if any.
    #[must_use]
    pub fn selected_group_index(&self, cx: &App) -> Option<usize> {
        let count = self.session.read(cx).build().map_or(0, |b| b.skills.len());
        resolve_selection(self.selection, count)
    }

    #[cfg(test)]
    pub(crate) fn running_ranking_cancel_token(
        &self,
        gem_index: usize,
        cx: &App,
    ) -> Option<pob_build::CancelToken> {
        self.detail
            .read(cx)
            .running_ranking_cancel_token(gem_index, cx)
    }

    /// Selects socket group `index`, as a click on its row does.
    pub fn select_group(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selection = Some(SelectionTarget::Index(index));
        self.sync_selection_children(cx);
    }

    /// Pastes the skill group of the clipboard `text` when no modal is open (Mod+V).
    pub fn paste_group(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.has_open_modal(cx) {
            return;
        }
        self.add_group_text(text, cx);
    }

    /// Adds a copy of socket group `index` after the last group.
    fn duplicate_group(&mut self, index: usize, cx: &mut Context<Self>) {
        let text = self
            .session
            .read(cx)
            .build()
            .and_then(|build| build.skills.get(index))
            .map(format_skill_group);
        if let Some(text) = text {
            self.add_group_text(&text, cx);
        }
    }

    /// Adds the skill group of `text` after the last group and selects it.
    fn add_group_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.session.read(cx).build().is_none() {
            return;
        }
        let Some(paste) = parse_skill_group_text(text) else {
            return;
        };
        let on_done =
            select_after_edit(cx.entity().downgrade(), Some(SelectionTarget::Last), false);
        self.session.update(cx, |session, cx| {
            session.paste_skill_group(paste, on_done, cx);
        });
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (game, active_set, generation, group_count) = {
            let session = self.session.read(cx);
            let build = session.build();
            (
                session.active_game(),
                build.map(|b| b.sets.active_skill_set),
                session.build_generation(),
                build.map_or(0, |b| b.skills.len()),
            )
        };
        let next_key = (game, active_set);
        let build_replaced = self.build_generation != generation;
        if build_replaced {
            self.build_generation = generation;
            self.confirm_modal = None;
            self.planner_note = None;
        }
        if build_replaced || self.context_key != next_key {
            self.context_key = next_key;
            self.selection = (group_count > 0).then_some(SelectionTarget::Index(0));
        } else if matches!(self.selection, Some(SelectionTarget::Index(idx)) if idx >= group_count)
        {
            self.selection = None;
        }
        self.sync_selection_children(cx);
    }

    /// The context menu of socket group `index`.
    pub fn group_menu(&self, index: usize, cx: &mut App) -> Vec<MenuItem> {
        self.socket_list
            .update(cx, |list, cx| list.group_menu(index, cx))
    }

    /// The context menu of gem `gem_index` of the selected socket group. The row after the last
    /// gem adds a gem.
    pub fn gem_menu(&self, gem_index: usize, cx: &mut App) -> Vec<MenuItem> {
        let row = self.detail.read(cx).gem_row(gem_index).cloned();
        row.map_or_else(Vec::new, |row| row.update(cx, |row, cx| row.gem_menu(cx)))
    }

    /// Copies the hovered socket group, else the selected one (Mod+C).
    pub fn copy_group(&mut self, cx: &mut Context<Self>) {
        self.socket_list.update(cx, |list, cx| list.copy_group(cx));
    }

    fn sync_selection_children(&mut self, cx: &mut Context<Self>) {
        let resolved = self.selected_group_index(cx);
        if let (Some(SelectionTarget::Last), Some(idx)) = (self.selection, resolved) {
            self.selection = Some(SelectionTarget::Index(idx));
        }
        self.socket_list
            .update(cx, |list, cx| list.set_selected(resolved, cx));
        self.detail
            .update(cx, |detail, cx| detail.set_selected(resolved, cx));
        cx.notify();
    }

    fn on_socket_list_event(
        &mut self,
        _: &Entity<SocketGroupsList>,
        event: &SocketGroupsEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match *event {
            SocketGroupsEvent::Select(index) => self.select_group(index, cx),
            SocketGroupsEvent::NewGroup => self.add_new_group(cx),
            SocketGroupsEvent::RequestDelete(index) => self.request_delete_group(index, cx),
            SocketGroupsEvent::Duplicate(index) => self.duplicate_group(index, cx),
            SocketGroupsEvent::RequestDeleteAll => {
                self.confirm_modal = Some(ConfirmModalKind::DeleteAll);
                cx.notify();
            }
            SocketGroupsEvent::MoveGroup { from, to } => self.move_group(from, to, cx),
        }
    }

    fn on_detail_event(
        &mut self,
        _: &Entity<SkillGroupDetail>,
        event: &SkillGroupDetailEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SkillGroupDetailEvent::OpenPlannerNote {
            group_index,
            gem_index,
            name,
        } = event;
        let target = PlannerNoteTarget::Gem {
            group_index: *group_index,
            gem_index: *gem_index,
        };
        let title = format!("Note: {name}");
        let modal =
            cx.new(|cx| PlannerNoteModal::new(self.session.clone(), target, title, window, cx));
        let sub = cx.subscribe(&modal, |this, _, _: &PlannerNoteEvent, cx| {
            this.planner_note = None;
            cx.notify();
        });
        self.planner_note = Some((modal, sub));
        cx.notify();
    }

    fn add_new_group(&mut self, cx: &mut Context<Self>) {
        let on_done = select_after_edit(cx.entity().downgrade(), Some(SelectionTarget::Last), true);
        self.session.update(cx, |session, cx| {
            session.add_skill_group(None, None, on_done, cx);
        });
    }

    fn move_group(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let on_done = select_after_edit(
            cx.entity().downgrade(),
            Some(SelectionTarget::Index(to)),
            false,
        );
        self.session.update(cx, |session, cx| {
            session.move_skill_group(from, to, on_done, cx);
        });
    }

    fn request_delete_group(&mut self, index: usize, cx: &mut Context<Self>) {
        let group_info = self.session.read(cx).build().and_then(|build| {
            let group = build.skills.get(index)?;
            Some((
                group.source.is_some(),
                group.gems.is_empty(),
                socket_group_display_label(group, build.evaluated),
            ))
        });
        let Some((is_granted, is_empty, label)) = group_info else {
            return;
        };
        if is_granted {
            self.confirm_modal = Some(ConfirmModalKind::CannotDeleteGranted);
            cx.notify();
        } else if is_empty {
            self.delete_group(index, cx);
        } else {
            self.confirm_modal = Some(ConfirmModalKind::DeleteGroup { index, label });
            cx.notify();
        }
    }

    fn execute_confirm_modal(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.confirm_modal.take() else {
            return;
        };
        match kind {
            ConfirmModalKind::CannotDeleteGranted => {}
            ConfirmModalKind::DeleteGroup { index, .. } => self.delete_group(index, cx),
            ConfirmModalKind::DeleteAll => self.delete_all_groups(cx),
        }
        cx.notify();
    }

    fn delete_group(&mut self, index: usize, cx: &mut Context<Self>) {
        self.detail.update(cx, SkillGroupDetail::discard_pending);
        let on_done = select_after_edit(cx.entity().downgrade(), None, false);
        self.session.update(cx, |session, cx| {
            session.remove_skill_group(index, on_done, cx);
        });
    }

    fn delete_all_groups(&mut self, cx: &mut Context<Self>) {
        self.detail.update(cx, SkillGroupDetail::discard_pending);
        let on_done = select_after_edit(cx.entity().downgrade(), None, false);
        self.session.update(cx, |session, cx| {
            session.remove_all_skill_groups(on_done, cx);
        });
    }
}

fn select_after_edit(
    tab: WeakEntity<SkillsTab>,
    next: Option<SelectionTarget>,
    focus_first_gem: bool,
) -> impl FnOnce(EditOutcome, &mut SessionController, &mut Context<SessionController>) + 'static {
    move |outcome, _, cx| {
        if outcome == EditOutcome::Applied {
            cx.defer(move |cx| {
                let _ = tab.update(cx, |this, cx| {
                    this.selection = next;
                    this.sync_selection_children(cx);
                    if focus_first_gem {
                        this.detail
                            .update(cx, SkillGroupDetail::request_focus_first_gem);
                    }
                });
            });
        }
    }
}

fn resolve_selection(selection: Option<SelectionTarget>, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    match selection? {
        SelectionTarget::Last => Some(count - 1),
        SelectionTarget::Index(idx) => (idx < count).then_some(idx),
    }
}

impl Render for SkillsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div()
            .scroll_area(
                "skills-tab-scroll",
                ScrollAxes::Vertical,
                &self.scroll_handle,
            )
            .flex_1()
            .min_h_0()
            .p(px(14.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(14.))
                    .min_w_0()
                    .child(
                        div()
                            .w(px(SIDE_COLUMN_WIDTH_PX))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(self.skill_set_selector.clone())
                            .child(self.socket_list.clone())
                            .child(render_usage_tips(cx))
                            .child(self.gem_options.clone()),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .scroll_area(
                                        "skills-detail-pane",
                                        ScrollAxes::Horizontal,
                                        &self.detail_scroll,
                                    )
                                    .child(self.detail.clone()),
                            )
                            .child(
                                Scrollbar::horizontal(
                                    "skills-detail-scrollbar",
                                    &self.detail_scroll,
                                )
                                .overlay()
                                .auto_hide(),
                            ),
                    ),
            );

        div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(content)
            .child(
                Scrollbar::vertical("skills-tab-scrollbar", &self.scroll_handle)
                    .overlay()
                    .auto_hide(),
            )
    }
}
