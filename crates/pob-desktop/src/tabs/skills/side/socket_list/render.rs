//! Rendering of [`SocketGroupsList`], its rows, header buttons, and anchored hover tooltip.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Render, Role,
    SharedString, Styled, Window, anchored, canvas, deferred, div, point, prelude::*, px,
};
use pob_session::BuildView;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::display::{SocketGroupRowDisplay, format_socket_group_row};
use rubigo::{Button, ContextMenu, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::{LockedGroupTooltip, SocketGroupsEvent, SocketGroupsList};
use crate::sidebar::group_tooltip::render_group_tooltip;
use crate::widgets::colors;
use crate::widgets::context_menu::object_menu;
use crate::widgets::sets::DragGhost;
use crate::widgets::slot_icon::{equipped_item_hint, render_slot_icon};

const LIST_HEIGHT_PX: f32 = 300.0;

/// Drag payload for reordering socket groups.
#[derive(Debug, Clone, Copy)]
struct SkillGroupDrag(usize);

impl SocketGroupsList {
    fn render_row(
        &self,
        index: usize,
        group: &SkillGroupView,
        build: &BuildView,
        selected_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let game = self.session.read(cx).active_game();
        let is_selected = self.selected_index == Some(index);
        let is_main = usize::try_from(build.main_socket_group).ok() == Some(index + 1);
        let parts =
            format_socket_group_row(group, game, build.evaluated, is_main, build.sets.weapon_set);
        let text_row = render_row_text(&parts, is_selected, theme);
        let drag_label = SharedString::from(parts.label);

        let slot_icon = group.slot.as_deref().and_then(|slot| {
            let hint = equipped_item_hint(build, slot);
            render_slot_icon(self.manifest.as_deref(), slot, hint, 16.0)
        });

        let row_bounds = Rc::new(Cell::new(Bounds::default()));
        let probe_bounds = Rc::clone(&row_bounds);
        let hover_bounds = row_bounds;
        let list = cx.entity().downgrade();

        let row = div()
            .id(SharedString::from(format!("socket-group-row-{index}")))
            .debug_selector(move || format!("socket-group-row-{index}"))
            .relative()
            .role(Role::ListBoxOption)
            .aria_selected(is_selected)
            .w_full()
            .px(px(5.))
            .py(px(2.))
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(theme.text.compact)
            .cursor_pointer()
            .when(is_selected, |el| el.bg(theme.colors.selection_fill))
            .when(!is_selected, |el| {
                el.hover(|s| s.bg(theme.controls.button.bg.hover))
            })
            .child(
                canvas(
                    move |bounds, _, _| {
                        probe_bounds.set(bounds);
                        if let Some(selected) = &selected_bounds {
                            selected.set(Some(bounds));
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .when_some(slot_icon, ParentElement::child)
            .child(text_row)
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.set_hovered(index, hover_bounds.get().top(), *hovered, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    cx.emit(SocketGroupsEvent::Select(index));
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // The focus returns to the list when the menu of the row closes.
                    window.focus(&this.focus_handle, cx);
                    // A macOS Ctrl+click arrives as a right click; it selects as a click does.
                    let event = crate::widgets::input::pointer::pressed(event, cx);
                    if event.button == MouseButton::Left {
                        cx.stop_propagation();
                        cx.emit(SocketGroupsEvent::Select(index));
                    }
                }),
            )
            .on_drag(SkillGroupDrag(index), move |_, _, _, cx| {
                let text = drag_label.clone();
                cx.new(|_| DragGhost(text))
            })
            .can_drop(|dragged, _, _| dragged.is::<SkillGroupDrag>())
            .on_drop(cx.listener(move |_, drag: &SkillGroupDrag, _, cx| {
                cx.stop_propagation();
                if drag.0 != index {
                    cx.emit(SocketGroupsEvent::MoveGroup {
                        from: drag.0,
                        to: index,
                    });
                }
            }));
        object_menu(("socket-group-menu", index), row, move |_, cx| {
            list.update(cx, |list, cx| list.group_menu(index, cx))
                .unwrap_or_default()
        })
        .w_full()
    }
    fn render_list(
        &self,
        build: Option<&BuildView>,
        groups_len: usize,
        cx: &Context<Self>,
    ) -> ContextMenu {
        let theme = Theme::get(cx);
        let list_probe = Rc::clone(&self.list_bounds);
        let last_index = groups_len.saturating_sub(1);

        let mut list = div()
            .scroll_area(
                "socket-group-list",
                ScrollAxes::Vertical,
                &self.scroll_handle,
            )
            .debug_selector(|| "socket-group-list".to_owned())
            .relative()
            .role(Role::ListBox)
            .aria_label("Socket Groups:")
            .track_focus(&self.focus_handle)
            .h(px(LIST_HEIGHT_PX))
            .w_full()
            .bg(theme.colors.background)
            .border_1()
            .border_color(colors::border())
            .flex()
            .flex_col()
            .on_key_down(cx.listener(Self::handle_key_down))
            .can_drop(|dragged, _, _| dragged.is::<SkillGroupDrag>())
            .on_drop(cx.listener(move |_, drag: &SkillGroupDrag, _, cx| {
                if groups_len > 0 && drag.0 != last_index {
                    cx.emit(SocketGroupsEvent::MoveGroup {
                        from: drag.0,
                        to: last_index,
                    });
                }
            }));

        let selected_bounds = Rc::new(Cell::new(None));
        if let Some(build) = build {
            for (index, group) in build.skills.iter().enumerate() {
                let row_selected =
                    (self.selected_index == Some(index)).then(|| Rc::clone(&selected_bounds));
                list = list.child(self.render_row(index, group, build, row_selected, cx));
            }
        }
        // After the rows, so that the child index of a row is its group index for the scroll.
        list = list.child(
            canvas(move |bounds, _, _| list_probe.set(bounds), |_, (), _, _| {})
                .absolute()
                .inset_0(),
        );
        let list_weak = cx.entity().downgrade();
        object_menu("socket-group-list-menu", list, |_, _| Vec::new())
            .on_keyboard(move |_, cx| {
                let items = list_weak
                    .update(cx, |list, cx| {
                        list.selected_index
                            .map_or_default(|index| list.group_menu(index, cx))
                    })
                    .unwrap_or_default();
                (selected_bounds.get(), items)
            })
            .w_full()
    }
}

impl Render for SocketGroupsList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let build = self.session.read(cx).build().cloned();
        let can_edit = build.is_some();
        let groups_len = build.as_ref().map_or(0, |b| b.skills.len());
        let selected_group = build
            .as_ref()
            .and_then(|b| self.selected_index.and_then(|idx| b.skills.get(idx)));
        let can_delete = can_edit && selected_group.is_some_and(|g| g.source.is_none());
        let selected_for_delete = self.selected_index;
        let list = self.render_list(build.as_ref(), groups_len, cx);

        let live_lines = self.hovered_index.and_then(|hovered| {
            self.tooltip_cache
                .as_ref()
                .filter(|c| {
                    c.group_index == hovered
                        && c.revision == self.tooltip_revision
                        && !c.lines.is_empty()
                })
                .map(|c| c.lines.clone())
        });
        let live_pos = point(self.list_bounds.get().right() + px(8.), self.hovered_top);
        let sync = self.tooltip_lock.sync(window, cx, || {
            live_lines.clone().map(|lines| LockedGroupTooltip {
                pos: live_pos,
                lines,
            })
        });
        let tooltip = if sync.locked
            && let Some(locked) = self.tooltip_lock.locked()
        {
            let card = render_group_tooltip(&locked.lines, cx);
            Some((locked.pos, self.tooltip_lock.frame(card)))
        } else if !self.tooltip_lock.blocked_by_other(window, cx) {
            live_lines.map(|lines| (live_pos, render_group_tooltip(&lines, cx)))
        } else {
            None
        };

        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(render_list_header(
                can_edit,
                groups_len,
                can_delete,
                selected_for_delete,
                cx,
            ))
            .child(div().relative().child(list).child(
                Scrollbar::vertical("socket-group-scrollbar", &self.scroll_handle).overlay(),
            ))
            .when_some(tooltip, |el, (tooltip_pos, card)| {
                el.child(
                    deferred(
                        anchored()
                            .position(tooltip_pos)
                            .snap_to_window_with_margin(px(8.))
                            .child(card),
                    )
                    .with_priority(rubigo::layers::TOOLTIP),
                )
            })
    }
}

fn render_row_text(parts: &SocketGroupRowDisplay, is_selected: bool, theme: &Theme) -> gpui::Div {
    let label_text = if parts.disabled {
        format!("{} (Disabled)", parts.label)
    } else {
        parts.label.clone()
    };
    let label_color = if is_selected {
        gpui::white()
    } else if parts.muted {
        theme.colors.text_muted
    } else {
        theme.colors.text
    };
    let mut text_row = div()
        .flex()
        .items_center()
        .min_w_0()
        .flex_1()
        .overflow_hidden()
        .whitespace_nowrap()
        .child(div().text_color(label_color).child(label_text));

    if let Some(suffix) = parts.main_suffix {
        text_row = text_row.child(div().text_color(colors::ok()).child(format!(" {suffix}")));
    }
    if parts.full_dps {
        text_row = text_row.child(div().text_color(theme.colors.accent).child(" (FullDPS)"));
    }
    if !parts.colors.is_empty() {
        let mut color_group = div().flex().items_center().ml(px(4.));
        for (tok_idx, token) in parts.colors.iter().enumerate() {
            if tok_idx > 0 {
                color_group =
                    color_group.child(div().text_color(theme.colors.text_muted).child("-"));
            }
            let col = colors::gem_color(Some(token.color), theme.colors.text);
            color_group = color_group.child(div().text_color(col).child(token.letter.to_string()));
        }
        text_row = text_row.child(color_group);
    }
    text_row
}

fn render_list_header(
    can_edit: bool,
    groups_len: usize,
    can_delete: bool,
    selected_for_delete: Option<usize>,
    cx: &Context<SocketGroupsList>,
) -> gpui::Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .child(
            div()
                .text_size(theme.text.size)
                .text_color(theme.colors.text)
                .child("Socket Groups:"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div().debug_selector(|| "skills-new-btn".to_owned()).child(
                        Button::new("skills-new-group", "New")
                            .compact()
                            .disabled(!can_edit)
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(SocketGroupsEvent::NewGroup);
                            })),
                    ),
                )
                .child(
                    div()
                        .debug_selector(|| "skills-delete-all-btn".to_owned())
                        .child(
                            Button::new("skills-delete-all", "Delete All")
                                .danger()
                                .compact()
                                .disabled(!can_edit || groups_len == 0)
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.emit(SocketGroupsEvent::RequestDeleteAll);
                                })),
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| "skills-delete-btn".to_owned())
                        .child(
                            Button::new("skills-delete-group", "Delete")
                                .danger()
                                .compact()
                                .disabled(!can_delete)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    if let Some(idx) = selected_for_delete {
                                        cx.emit(SocketGroupsEvent::RequestDelete(idx));
                                    }
                                })),
                        ),
                ),
        )
}
