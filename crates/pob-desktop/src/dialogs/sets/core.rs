//! Shared build-set pane state (`ConfigSet`, `SkillSet`, `ItemSet`, `TreeSpec`).

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, InteractiveElement, KeyDownEvent,
    ParentElement, ScrollHandle, Styled, Window, div, px,
};
use pob_build::SetKind;

use super::list::{
    SetListHandlers, SetListSpec, handle_pane_key, list_focus_handle, render_build_actions,
    render_set_list,
};
use super::prompt::SetPrompt;
use super::{SetDrag, SetListRow, SetMeta, SetSource, sets_in_build};
use crate::dialogs::form_helpers::InputCallbacks;
use crate::session::SessionController;
use crate::widgets::sets::set_title;

/// Callback invoked when a shared item set is dropped into the build pane.
pub(crate) type SharedDropCallback<V> = Rc<dyn Fn(&mut V, u32, usize, &mut Context<V>)>;

struct NamePromptInit {
    title: String,
    label: String,
    initial: String,
    action: BuildSetAction,
}

#[derive(Debug, Clone)]
pub(crate) enum BuildSetAction {
    New,
    Copy(u32),
    Rename(u32),
    Delete(u32),
}

/// Shared state and actions for a build set pane.
pub(crate) struct BuildSetCore {
    pub(crate) session: Entity<SessionController>,
    pub(crate) kind: SetKind,
    pub(crate) selected_id: Option<u32>,
    pub(crate) prompt: Option<SetPrompt<BuildSetAction>>,
    pub(crate) list_focus: FocusHandle,
    list_scroll: ScrollHandle,
}

impl BuildSetCore {
    pub(crate) fn new<V: 'static>(
        session: Entity<SessionController>,
        kind: SetKind,
        cx: &mut Context<V>,
    ) -> Self {
        Self {
            session,
            kind,
            selected_id: None,
            prompt: None,
            list_focus: list_focus_handle(cx),
            list_scroll: ScrollHandle::new(),
        }
    }

    pub(crate) fn sync_selection(&mut self, cx: &App) {
        let Some(selected) = self.selected_id else {
            return;
        };
        let still_present = self.session.read(cx).build().is_some_and(|build| {
            sets_in_build(build, self.kind)
                .0
                .iter()
                .any(|(id, ..)| *id == selected)
        });
        if !still_present {
            self.selected_id = None;
        }
    }

    pub(crate) fn selected_title(&self, cx: &App) -> Option<(u32, String)> {
        let id = self.selected_id?;
        let build = self.session.read(cx).build()?;
        let (items, _) = sets_in_build(build, self.kind);
        items
            .into_iter()
            .find(|(item_id, ..)| *item_id == id)
            .map(|(item_id, title, _)| (item_id, set_title(&title).to_owned()))
    }

    pub(crate) fn set_count(&self, cx: &App) -> usize {
        self.session
            .read(cx)
            .build()
            .map_or(0, |build| sets_in_build(build, self.kind).0.len())
    }

    pub(crate) fn active_id(&self, cx: &App) -> Option<u32> {
        self.session
            .read(cx)
            .build()
            .map(|build| sets_in_build(build, self.kind).1)
    }

    fn open_name_prompt<V: 'static>(
        &mut self,
        init: NamePromptInit,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        self.prompt = Some(SetPrompt::name(
            init.title,
            init.label,
            init.initial,
            init.action,
            InputCallbacks::new(
                move |view, window, cx| access(view).submit_prompt(access, window, cx),
                move |view, window, cx| access(view).cancel_prompt(window, cx),
            ),
            window,
            cx,
        ));
        cx.notify();
    }

    pub(crate) fn open_new<V: 'static>(
        &mut self,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let meta = SetMeta::of(self.kind);
        self.open_name_prompt(
            NamePromptInit {
                title: meta.new_prompt_title(self.kind),
                label: meta.new_prompt_label(self.kind),
                initial: meta.new_initial_value(),
                action: BuildSetAction::New,
            },
            access,
            window,
            cx,
        );
    }

    pub(crate) fn open_copy<V: 'static>(
        &mut self,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        self.open_selected_name_prompt(true, access, window, cx);
    }

    pub(crate) fn open_rename<V: 'static>(
        &mut self,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        self.open_selected_name_prompt(false, access, window, cx);
    }

    fn open_selected_name_prompt<V: 'static>(
        &mut self,
        is_copy: bool,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let Some((id, initial)) = self.selected_title(cx) else {
            return;
        };
        let meta = SetMeta::of(self.kind);
        let (title, action) = if is_copy {
            (meta.copy_prompt_title(), BuildSetAction::Copy(id))
        } else {
            (meta.rename_prompt_title(), BuildSetAction::Rename(id))
        };
        self.open_name_prompt(
            NamePromptInit {
                title,
                label: meta.existing_prompt_label(self.kind),
                initial,
                action,
            },
            access,
            window,
            cx,
        );
    }

    pub(crate) fn open_delete<V: 'static>(&mut self, cx: &mut Context<V>) {
        if self.set_count(cx) <= 1 {
            return;
        }
        let Some((id, title)) = self.selected_title(cx) else {
            return;
        };
        let meta = SetMeta::of(self.kind);
        self.prompt = Some(SetPrompt::delete(
            meta.delete_prompt_title(),
            format!("Are you sure you want to delete '{title}'?"),
            SetMeta::delete_detail(self.kind).map(str::to_owned),
            BuildSetAction::Delete(id),
        ));
        cx.notify();
    }

    pub(crate) fn cancel_prompt<V: 'static>(&mut self, window: &mut Window, cx: &mut Context<V>) {
        self.prompt = None;
        if self.selected_id.is_some() {
            window.focus(&self.list_focus, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_prompt_name(&self, value: impl Into<gpui::SharedString>, cx: &mut App) {
        if let Some(input) = self.prompt.as_ref().and_then(SetPrompt::input_entity) {
            input.update(cx, |field, cx| field.set_text(value, cx));
        }
    }

    pub(crate) fn submit_prompt<V: 'static>(
        &mut self,
        access: fn(&mut V) -> &mut Self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let Some(prompt) = self.prompt.as_mut() else {
            return;
        };
        if prompt.is_busy() {
            return;
        }
        let action = prompt.action();
        let trimmed = prompt.trimmed_name(cx);
        if !matches!(action, BuildSetAction::Delete(_)) && trimmed.is_none() {
            return;
        }
        prompt.set_busy(true);
        prompt.set_error(None);

        let kind = self.kind;
        let activate = SetMeta::of(kind).activate_on_create;
        let next_tree_id = u32::try_from(self.set_count(cx))
            .unwrap_or(0)
            .saturating_add(1);
        let view_weak = cx.entity().downgrade();
        let window_handle = window.window_handle();
        let done_action = action.clone();
        let on_done = move |result: Result<(), String>, cx: &mut App| {
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = view_weak.update(cx, |view, cx| {
                    access(view).finish_prompt(result, &done_action, next_tree_id, window, cx);
                });
            });
        };

        let title = trimmed.unwrap_or_default();
        self.session.update(cx, |session, cx| match action {
            BuildSetAction::New => session.create_set(kind, title, activate, on_done, cx),
            BuildSetAction::Copy(id) => {
                session.duplicate_set(kind, id, title, activate, on_done, cx);
            }
            BuildSetAction::Rename(id) => session.rename_set(kind, id, title, on_done, cx),
            BuildSetAction::Delete(id) => session.delete_set(kind, id, on_done, cx),
        });
        cx.notify();
    }

    fn finish_prompt<V: 'static>(
        &mut self,
        result: Result<(), String>,
        action: &BuildSetAction,
        next_tree_id: u32,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        match result {
            Ok(()) => {
                self.prompt = None;
                if matches!(action, BuildSetAction::New | BuildSetAction::Copy(_))
                    && self.kind == SetKind::TreeSpec
                {
                    self.selected_id = Some(next_tree_id);
                } else if matches!(action, BuildSetAction::Delete(_)) {
                    self.selected_id = None;
                }
                if self.selected_id.is_some() {
                    window.focus(&self.list_focus, cx);
                }
            }
            Err(err) => {
                if let Some(prompt) = self.prompt.as_mut() {
                    prompt.set_busy(false);
                    prompt.set_error(Some(err));
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn activate<V: 'static>(&self, id: u32, cx: &mut Context<V>) {
        if self.active_id(cx) != Some(id) {
            let kind = self.kind;
            self.session
                .update(cx, |session, cx| session.select_set(kind, id, cx));
        }
    }

    pub(crate) fn reorder_build<V: 'static>(
        &mut self,
        dragged_id: u32,
        target_id: Option<u32>,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) {
        let Some(build) = self.session.read(cx).build() else {
            return;
        };
        let (items, _) = sets_in_build(build, self.kind);
        let Some(from_ix) = items.iter().position(|(id, ..)| *id == dragged_id) else {
            return;
        };
        let to_ix = target_id
            .and_then(|target| items.iter().position(|(id, ..)| *id == target))
            .unwrap_or_else(|| items.len().saturating_sub(1));
        if from_ix == to_ix {
            return;
        }
        let from = u32::try_from(from_ix + 1).unwrap_or(1);
        let to = u32::try_from(to_ix + 1).unwrap_or(1);
        let kind = self.kind;
        let view_weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.move_set(
                kind,
                from,
                to,
                move |result, cx| {
                    if result.is_ok() && kind == SetKind::TreeSpec {
                        let _ = view_weak.update(cx, |view, cx| {
                            access(view).selected_id = Some(to);
                            cx.notify();
                        });
                    }
                },
                cx,
            );
        });
    }

    pub(crate) fn render_pane<V: 'static>(
        &self,
        id_prefix: &'static str,
        rows: &[SetListRow],
        access: fn(&mut V) -> &mut Self,
        on_shared_drop: Option<SharedDropCallback<V>>,
        cx: &Context<V>,
    ) -> Div {
        let has_selection = self.selected_id.is_some();
        let can_delete = rows.len() > 1;
        let meta = SetMeta::of(self.kind);

        let copy_v = cx.entity().downgrade();
        let delete_v = cx.entity().downgrade();
        let new_v = cx.entity().downgrade();
        let rename_v = cx.entity().downgrade();
        let actions = render_build_actions(
            id_prefix,
            has_selection,
            can_delete,
            move |window, cx| {
                let _ = copy_v.update(cx, |v, cx| access(v).open_copy(access, window, cx));
            },
            move |_, cx| {
                let _ = delete_v.update(cx, |v, cx| access(v).open_delete(cx));
            },
            move |window, cx| {
                let _ = new_v.update(cx, |v, cx| access(v).open_new(access, window, cx));
            },
            move |window, cx| {
                let _ = rename_v.update(cx, |v, cx| access(v).open_rename(access, window, cx));
            },
            cx,
        );

        let handlers = build_list_handlers(rows, access, on_shared_drop, cx);
        let pane_rename = Rc::clone(&handlers.rename);
        let pane_delete = Rc::clone(&handlers.delete);
        let list = render_set_list(
            &SetListSpec {
                id_prefix,
                aria_label: meta.list_label,
                source: SetSource::Build,
                rows,
                selected: self.selected_id,
                can_delete,
                empty_text: None,
                focus_handle: &self.list_focus,
                scroll: &self.list_scroll,
            },
            &handlers,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(238.))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if handle_pane_key(
                    event,
                    has_selection,
                    can_delete,
                    pane_rename.as_ref(),
                    pane_delete.as_ref(),
                    window,
                    cx,
                ) {
                    cx.stop_propagation();
                }
            })
            .child(actions)
            .child(list)
    }

    pub(crate) fn render_prompt<V: 'static>(
        &self,
        id: &'static str,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> Option<AnyElement> {
        let prompt = self.prompt.as_ref()?;
        let submit_v = cx.entity().downgrade();
        let cancel_v = cx.entity().downgrade();
        Some(prompt.render(
            id,
            move |window, cx| {
                let _ = submit_v.update(cx, |v, cx| access(v).submit_prompt(access, window, cx));
            },
            move |window, cx| {
                let _ = cancel_v.update(cx, |v, cx| access(v).cancel_prompt(window, cx));
            },
            cx,
        ))
    }
}

fn build_list_handlers<V: 'static>(
    rows: &[SetListRow],
    access: fn(&mut V) -> &mut BuildSetCore,
    on_shared_drop: Option<SharedDropCallback<V>>,
    cx: &Context<V>,
) -> SetListHandlers {
    let weak = cx.entity().downgrade();
    let row_ids: Vec<u32> = rows.iter().map(|row| row.id).collect();
    let row_count = rows.len();

    let (select_v, activate_v, rename_v, delete_v, drop_v) =
        (weak.clone(), weak.clone(), weak.clone(), weak.clone(), weak);
    SetListHandlers {
        select: Rc::new(move |id, _, cx| {
            let _ = select_v.update(cx, |v, cx| {
                access(v).selected_id = Some(id);
                cx.notify();
            });
        }),
        activate: Some(Rc::new(move |id, _, cx| {
            let _ = activate_v.update(cx, |v, cx| access(v).activate(id, cx));
        })),
        rename: Rc::new(move |window, cx| {
            let _ = rename_v.update(cx, |v, cx| access(v).open_rename(access, window, cx));
        }),
        delete: Rc::new(move |_, cx| {
            let _ = delete_v.update(cx, |v, cx| access(v).open_delete(cx));
        }),
        drop: Rc::new(move |drag: SetDrag, target_id, _, cx| match drag.source {
            SetSource::Build => {
                let _ = drop_v.update(cx, |v, cx| {
                    access(v).reorder_build(drag.id, target_id, access, cx);
                });
            }
            SetSource::Shared => {
                if let Some(handler) = &on_shared_drop {
                    let pos = super::drop_position(&row_ids, target_id, row_count);
                    let _ = drop_v.update(cx, |v, cx| handler(v, drag.id, pos, cx));
                }
            }
        }),
    }
}
