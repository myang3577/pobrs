//! Two-pane `Manage Item Sets` modal with build item sets and cross-build shared item sets.

use std::rc::Rc;

use gpui::{
    App, Context, Div, Entity, EventEmitter, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, Styled, Subscription, Task, Window, div, px,
};
use pob_build::SetKind;
use pob_session::library::shared_item_sets::{SharedItemSetEdit, SharedItemSetView};

use super::core::BuildSetCore;
use super::list::{
    SetListHandlers, SetListSpec, handle_pane_key, render_inline_error, render_set_list,
    render_shared_actions,
};
use super::manager::SetManagerEvent;
use super::prompt::SetPrompt;
use super::{SetDrag, SetListRow, SetMeta, SetSource, default_set_rows, drop_position};
use crate::dialogs::form_helpers::{
    InputCallbacks, ListHandles, dialog_modal_no_close, done_button,
};
use crate::session::{SessionController, SessionEvent};

type SharedSetsDone = Box<dyn FnOnce(Result<Vec<SharedItemSetView>, String>, &mut App)>;

const SHARED_EMPTY_TEXT: &str = "This is a list of item sets that will be shared between all of your builds. You can add sets to this list by dragging them from the build's set list.";

#[derive(Debug, Clone)]
enum SharedAction {
    Rename(u32),
    Delete(u32),
}

/// Modal dialog managing both build item sets and the shared item set library.
pub struct ItemSetManagerModal {
    build: BuildSetCore,
    shared_sets: Option<Vec<SharedItemSetView>>,
    shared_selected: Option<u32>,
    shared_prompt: Option<SetPrompt<SharedAction>>,
    shared_error: Option<String>,
    shared_busy: bool,
    shared_list: ListHandles,
    load_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SetManagerEvent> for ItemSetManagerModal {}

impl ItemSetManagerModal {
    /// Opens `Manage Item Sets` and loads the shared item set list for the active game.
    pub fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| {
                this.build.sync_selection(cx);
                cx.notify();
            }),
            cx.subscribe(&session, |this, _, event, cx| {
                if *event == SessionEvent::LibraryChanged {
                    this.reload_shared(cx);
                }
            }),
        ];
        let shared_list = ListHandles::new(cx);
        let build = BuildSetCore::new(session, SetKind::ItemSet, cx);
        let mut modal = Self {
            build,
            shared_sets: None,
            shared_selected: None,
            shared_prompt: None,
            shared_error: None,
            shared_busy: false,
            shared_list,
            load_task: None,
            _subscriptions: subscriptions,
        };
        modal.reload_shared(cx);
        modal
    }

    /// Loads the shared item set list for the active game. An ID of the list before can name
    /// another set in the list of a new user folder, so the selection and the prompt end.
    fn reload_shared(&mut self, cx: &mut Context<Self>) {
        self.shared_sets = None;
        self.shared_selected = None;
        self.shared_prompt = None;
        let session = &self.build.session;
        let game = session.read(cx).active_game();
        let query = session.read(cx).query(
            move |session| session.library().list_shared_item_sets(game),
            cx,
        );
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |modal, cx| {
                match result {
                    Ok(list) => modal.shared_sets = Some(list),
                    Err(err) => modal.shared_error = Some(err.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Loaded shared item sets, once the background query completes.
    #[must_use]
    pub fn shared_sets(&self) -> Option<&[SharedItemSetView]> {
        self.shared_sets.as_deref()
    }

    /// Currently selected build item set ID.
    #[must_use]
    pub const fn selected_build_id(&self) -> Option<u32> {
        self.build.selected_id
    }

    /// Currently selected shared item set ID.
    #[must_use]
    pub const fn selected_shared_id(&self) -> Option<u32> {
        self.shared_selected
    }

    /// Whether a build or shared prompt is open.
    #[must_use]
    pub const fn has_prompt(&self) -> bool {
        self.build.prompt.is_some() || self.shared_prompt.is_some()
    }

    /// Shares build item set `id` into the shared list at 1-based `position`.
    pub fn share_from_build(&mut self, id: u32, position: usize, cx: &mut Context<Self>) {
        self.run_shared_list_mutation(cx, move |session, done, cx| {
            session.share_item_set(id, position, done, cx);
        });
    }

    /// Copies shared item set `id` into the active build at 1-based `position`.
    pub fn add_to_build(&mut self, id: u32, position: usize, cx: &mut Context<Self>) {
        if self.shared_busy || self.shared_sets.is_none() {
            return;
        }
        self.shared_busy = true;
        self.shared_error = None;
        let weak = cx.entity().downgrade();
        self.build.session.update(cx, |session, cx| {
            session.add_shared_item_set(
                id,
                position,
                move |result, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.shared_busy = false;
                        if let Err(err) = result {
                            this.shared_error = Some(err);
                        }
                        cx.notify();
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    /// Selects a shared item set row programmatically.
    pub fn select_shared(&mut self, id: Option<u32>, cx: &mut Context<Self>) {
        self.shared_selected = id;
        cx.notify();
    }

    /// Opens the shared delete confirmation prompt for the selected shared set.
    pub fn open_shared_delete(&mut self, cx: &mut Context<Self>) {
        let Some((id, title)) = self.selected_shared_entry() else {
            return;
        };
        self.shared_error = None;
        self.shared_prompt = Some(SetPrompt::delete(
            "Delete Item Set".to_owned(),
            format!("Are you sure you want to delete '{title}' from the shared item set list?"),
            None,
            SharedAction::Delete(id),
        ));
        cx.notify();
    }

    /// Opens the shared rename prompt for the selected shared set.
    pub fn open_shared_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, title)) = self.selected_shared_entry() else {
            return;
        };
        self.shared_error = None;
        self.shared_prompt = Some(SetPrompt::name(
            "Rename".to_owned(),
            "Enter name for this item set:".to_owned(),
            title,
            SharedAction::Rename(id),
            InputCallbacks::new(Self::submit_shared_prompt, Self::cancel_shared_prompt),
            window,
            cx,
        ));
        cx.notify();
    }

    /// Submits the active shared prompt.
    pub fn submit_shared_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shared_busy || self.shared_sets.is_none() {
            return;
        }
        let Some(prompt) = self.shared_prompt.as_mut() else {
            return;
        };
        if prompt.is_busy() {
            return;
        }
        let Some(edit) = build_shared_edit(prompt, cx) else {
            return;
        };
        let is_delete = matches!(edit, SharedItemSetEdit::Delete { .. });
        prompt.set_busy(true);
        prompt.set_error(None);
        self.shared_busy = true;
        self.shared_error = None;

        let weak = cx.entity().downgrade();
        let window_handle = window.window_handle();
        self.build.session.update(cx, |session, cx| {
            session.edit_shared_item_set(
                edit,
                move |result, cx| {
                    let _ = window_handle.update(cx, |_, window, cx| {
                        let _ = weak.update(cx, |this, cx| {
                            this.finish_shared_prompt(result, is_delete, window, cx);
                        });
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    fn finish_shared_prompt(
        &mut self,
        result: Result<Vec<SharedItemSetView>, String>,
        is_delete: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.shared_busy = false;
        match result {
            Ok(list) => {
                self.shared_prompt = None;
                if is_delete {
                    self.shared_selected = None;
                }
                self.apply_shared_list(list);
                if self.shared_selected.is_some() {
                    window.focus(&self.shared_list.focus, cx);
                }
            }
            Err(err) => {
                self.shared_error = Some(err.clone());
                if let Some(prompt) = self.shared_prompt.as_mut() {
                    prompt.set_busy(false);
                    prompt.set_error(Some(err));
                }
            }
        }
        cx.notify();
    }

    fn cancel_shared_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shared_prompt = None;
        if self.shared_selected.is_some() {
            window.focus(&self.shared_list.focus, cx);
        }
        cx.notify();
    }

    fn move_shared(&mut self, dragged_id: u32, target_id: Option<u32>, cx: &mut Context<Self>) {
        let Some(list) = &self.shared_sets else {
            return;
        };
        if target_id == Some(dragged_id) {
            return;
        }
        let position = target_id
            .and_then(|target| {
                list.iter()
                    .position(|set| set.id == target)
                    .map(|ix| ix + 1)
            })
            .unwrap_or(list.len());
        if position == 0 {
            return;
        }
        let edit = SharedItemSetEdit::Move {
            id: dragged_id,
            position,
        };
        self.run_shared_list_mutation(cx, move |session, done, cx| {
            session.edit_shared_item_set(edit, done, cx);
        });
    }

    fn run_shared_list_mutation(
        &mut self,
        cx: &mut Context<Self>,
        dispatch: impl FnOnce(&mut SessionController, SharedSetsDone, &mut Context<SessionController>),
    ) {
        if self.shared_busy || self.shared_sets.is_none() {
            return;
        }
        self.shared_busy = true;
        self.shared_error = None;
        let weak = cx.entity().downgrade();
        let done: SharedSetsDone = Box::new(move |result, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.shared_busy = false;
                match result {
                    Ok(list) => this.apply_shared_list(list),
                    Err(err) => this.shared_error = Some(err),
                }
                cx.notify();
            });
        });
        self.build
            .session
            .update(cx, |session, cx| dispatch(session, done, cx));
        cx.notify();
    }

    fn apply_shared_list(&mut self, list: Vec<SharedItemSetView>) {
        if let Some(selected) = self.shared_selected
            && !list.iter().any(|set| set.id == selected)
        {
            self.shared_selected = None;
        }
        self.shared_sets = Some(list);
    }

    fn selected_shared_entry(&self) -> Option<(u32, String)> {
        let id = self.shared_selected?;
        self.shared_sets
            .as_ref()?
            .iter()
            .find(|set| set.id == id)
            .map(|set| (set.id, set.title.clone()))
    }

    fn shared_list_handlers(rows: &[SetListRow], cx: &Context<Self>) -> SetListHandlers {
        let sel_v = cx.entity().downgrade();
        let del_v = cx.entity().downgrade();
        let ren_v = cx.entity().downgrade();
        let drop_v = cx.entity().downgrade();
        let row_ids: Vec<u32> = rows.iter().map(|row| row.id).collect();
        let row_count = rows.len();

        SetListHandlers {
            select: Rc::new(move |id, _, cx| {
                let _ = sel_v.update(cx, |this, cx| {
                    this.shared_selected = Some(id);
                    cx.notify();
                });
            }),
            activate: None,
            copy: None,
            rename: Rc::new(move |window, cx| {
                let _ = ren_v.update(cx, |this, cx| this.open_shared_rename(window, cx));
            }),
            delete: Rc::new(move |_, cx| {
                let _ = del_v.update(cx, Self::open_shared_delete);
            }),
            drop: Rc::new(move |drag: SetDrag, target_id, _, cx| match drag.source {
                SetSource::Build => {
                    let pos = drop_position(&row_ids, target_id, row_count);
                    let _ = drop_v.update(cx, |this, cx| this.share_from_build(drag.id, pos, cx));
                }
                SetSource::Shared => {
                    let _ = drop_v.update(cx, |this, cx| this.move_shared(drag.id, target_id, cx));
                }
            }),
        }
    }

    fn render_shared_pane(&self, window: &Window, cx: &Context<Self>) -> Div {
        let rows: Vec<SetListRow> = self
            .shared_sets
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|set| SetListRow {
                id: set.id,
                label: set.title.clone(),
                tooltip: (!set.slots.is_empty()).then(|| set.slots.join("\n")),
                current: false,
            })
            .collect();
        let has_selection = self.shared_selected.is_some();
        let empty_text = self
            .shared_sets
            .as_ref()
            .is_some_and(Vec::is_empty)
            .then_some(SHARED_EMPTY_TEXT);
        let handlers = Self::shared_list_handlers(&rows, cx);
        let pane_del = Rc::clone(&handlers.delete);
        let pane_ren = Rc::clone(&handlers.rename);
        let bar_del = Rc::clone(&handlers.delete);
        let bar_ren = Rc::clone(&handlers.rename);

        let actions = render_shared_actions(
            has_selection,
            move |window, cx| bar_del(window, cx),
            move |window, cx| bar_ren(window, cx),
            cx,
        );
        let list = render_set_list(
            &SetListSpec {
                id_prefix: "shared-item-set",
                aria_label: "Shared item sets",
                source: SetSource::Shared,
                rows: &rows,
                selected: self.shared_selected,
                can_delete: true,
                empty_text,
                handles: &self.shared_list,
            },
            &handlers,
            window,
            cx,
        );

        let mut pane = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(238.))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if handle_pane_key(
                    event,
                    has_selection,
                    true,
                    pane_ren.as_ref(),
                    pane_del.as_ref(),
                    window,
                    cx,
                ) {
                    cx.stop_propagation();
                }
            })
            .child(actions);

        if let Some(error) = &self.shared_error {
            pane = pane.child(div().mb(px(4.)).child(render_inline_error(error, cx)));
        }
        pane.child(list)
    }
}

fn build_shared_edit(prompt: &SetPrompt<SharedAction>, cx: &App) -> Option<SharedItemSetEdit> {
    match prompt.action() {
        SharedAction::Rename(id) => Some(SharedItemSetEdit::Rename {
            id,
            title: prompt.trimmed_name(cx)?,
        }),
        SharedAction::Delete(id) => Some(SharedItemSetEdit::Delete { id }),
    }
}

impl Render for ItemSetManagerModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(prompt) =
            self.build
                .render_prompt("item-set-prompt", |this: &mut Self| &mut this.build, cx)
        {
            return prompt;
        }
        if let Some(prompt) = &self.shared_prompt {
            let submit_v = cx.entity().downgrade();
            let cancel_v = cx.entity().downgrade();
            return prompt.render(
                "shared-item-set-prompt",
                move |window, cx| {
                    let _ = submit_v.update(cx, |this, cx| this.submit_shared_prompt(window, cx));
                },
                move |window, cx| {
                    let _ = cancel_v.update(cx, |this, cx| this.cancel_shared_prompt(window, cx));
                },
                cx,
            );
        }

        let build_rows = self
            .build
            .session
            .read(cx)
            .build()
            .map_or_else(Vec::new, |build| default_set_rows(build, SetKind::ItemSet));
        let build_pane = self.build.render_pane(
            "build-item-set",
            &build_rows,
            |this: &mut Self| &mut this.build,
            Some(Rc::new(|this: &mut Self, id, pos, cx| {
                this.add_to_build(id, pos, cx);
            })),
            window,
            cx,
        );
        let shared_pane = self.render_shared_pane(window, cx);
        let emit_close = |_: &mut Self, cx: &mut Context<Self>| cx.emit(SetManagerEvent::Close);

        dialog_modal_no_close(
            "item-set-manager-modal",
            SetMeta::of(SetKind::ItemSet).modal_title(),
            720.,
            emit_close,
            cx,
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(10.))
                .child(build_pane)
                .child(shared_pane),
        )
        .footer(done_button("item-set-manager-done", emit_close, cx))
        .into_any_element()
    }
}
