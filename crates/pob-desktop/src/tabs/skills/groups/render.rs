//! Rendering of [`SocketGroupsList`]: its header, the list, and the anchored hover tooltip.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Context, Div, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Render, Role, SharedString, Styled, Window, anchored, canvas, deferred, div, point,
    prelude::*, px,
};
use pob_core::Game;
use pob_session::BuildView;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::display::format_socket_group_row;
use rubigo::{
    Button, ContextMenu, IconName, Menu, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme, outline,
};

use super::super::accent;
use super::row::render_row_text;
use super::{LockedGroupTooltip, SocketGroupsEvent, SocketGroupsList};
use crate::sidebar::group_tooltip::render_group_tooltip;
use crate::widgets::context_menu::{danger_entry, mod_key, object_menu};
use crate::widgets::sets::DragGhost;

/// Drag payload for reordering socket groups.
#[derive(Debug, Clone, Copy)]
struct SkillGroupDrag(usize);

impl SocketGroupsList {
    fn render_row(
        &self,
        (index, group): (usize, &SkillGroupView),
        build: &BuildView,
        art: Div,
        selected_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let game = self.session.read(cx).active_game();
        let is_selected = self.selected_index == Some(index);
        let is_main = usize::try_from(build.main_socket_group).ok() == Some(index + 1);
        let parts =
            format_socket_group_row(group, game, build.evaluated, is_main, build.sets.weapon_set);
        let text_row = render_row_text(&parts, cx);
        let drag_label = SharedString::from(parts.label);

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
            .flex_none()
            .px(px(8.))
            .py(px(7.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(theme.border.radius)
            .cursor_pointer()
            .when(is_selected, |el| el.bg(theme.colors.raised))
            .when(!is_selected, |el| {
                el.hover(|s| s.bg(theme.controls.list_row.bg.hover))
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
            .child(art)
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
        .flex_none()
    }

    fn render_list(
        &self,
        build: Option<&BuildView>,
        art: Vec<Div>,
        cx: &Context<Self>,
    ) -> ContextMenu {
        let theme = Theme::get(cx);
        let list_probe = Rc::clone(&self.list_bounds);
        let groups_len = art.len();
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
            .aria_label("Socket groups")
            .track_focus(&self.focus_handle)
            .focus_visible(|style| style.shadow(outline(theme.colors.accent, px(1.))))
            .min_h_0()
            .w_full()
            .rounded(theme.border.radius)
            .flex()
            .flex_col()
            .gap(px(2.))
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
            for (index, (group, art)) in build.skills.iter().zip(art).enumerate() {
                let row_selected =
                    (self.selected_index == Some(index)).then(|| Rc::clone(&selected_bounds));
                list = list.child(self.render_row((index, group), build, art, row_selected, cx));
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
            .flex()
            .flex_col()
            .min_h_0()
    }

    /// The tooltip of the hovered group, or the tooltip that Alt holds in place.
    fn render_tooltip(&mut self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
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
        let (position, card) = if sync.locked
            && let Some(locked) = self.tooltip_lock.locked()
        {
            let card = render_group_tooltip(&locked.lines, cx);
            (locked.pos, self.tooltip_lock.frame(card))
        } else if !self.tooltip_lock.blocked_by_other(window, cx) {
            (live_pos, render_group_tooltip(&live_lines?, cx))
        } else {
            return None;
        };
        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(card),
            )
            .with_priority(rubigo::layers::TOOLTIP)
            .into_any_element(),
        )
    }

    /// The panel without content: its title, `New`, and the commands that few users need.
    fn render_panel(game: Option<Game>, has_groups: bool, cx: &Context<Self>) -> Panel {
        let (title, icon) = match game {
            Some(Game::Poe2) => ("Skills", IconName::Gem),
            Some(Game::Poe1) | None => ("Links", IconName::Link),
        };
        let list = cx.entity().downgrade();
        Panel::new(title)
            .icon(icon, accent())
            .action(
                div().debug_selector(|| "skills-new-btn".to_owned()).child(
                    Button::new("skills-new-group", "New")
                        .icon(IconName::Plus)
                        .compact()
                        .disabled(game.is_none())
                        .tooltip(format!(
                            "Add an empty socket group. {} adds a copied one.",
                            mod_key("V")
                        ))
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(SocketGroupsEvent::NewGroup);
                        })),
                ),
            )
            .action(
                div().debug_selector(|| "skills-more".to_owned()).child(
                    Menu::new("skills-more", "More", move |_, _| {
                        let delete = danger_entry("Delete all...", &list, |_, _, cx| {
                            cx.emit(SocketGroupsEvent::RequestDeleteAll);
                        });
                        vec![delete.disabled(!has_groups)]
                    })
                    .compact()
                    .disabled(game.is_none()),
                ),
            )
    }
}

impl Render for SocketGroupsList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let build = self.session.read(cx).build().cloned();
        let art: Vec<Div> = build.as_ref().map_or_default(|build| {
            let groups = build.skills.iter();
            groups
                .map(|group| self.render_group_art(group, build, window, cx))
                .collect()
        });
        let game = build.as_ref().map(|build| build.game);
        let has_groups = !art.is_empty();
        let list = self.render_list(build.as_ref(), art, cx);
        let tooltip = self.render_tooltip(window, cx);
        Self::render_panel(game, has_groups, cx)
            .max_h_full()
            .child(
                div()
                    .flex_none()
                    .when(has_groups, |row| row.pb(px(8.)))
                    .child(self.skill_set.clone()),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(list)
                    .child(
                        Scrollbar::vertical("socket-group-scrollbar", &self.scroll_handle)
                            .overlay()
                            .auto_hide(),
                    ),
            )
            .children(tooltip)
    }
}
