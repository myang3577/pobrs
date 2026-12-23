//! The jewel picker of an allocated jewel socket, which "Choose jewel..." in its menu opens.

use gpui::{
    AnyElement, Context, Entity, Img, IntoElement, MouseButton, ObjectFit, ParentElement, Pixels,
    Point, Styled, anchored, deferred, div, img, prelude::*, px, white,
};
use pob_session::BuildView;
use pob_session::edit::tree_choices::TreeChoice;
use rubigo::{Button, FocusableRow, Theme};

use super::super::choices::ModalContext;
use crate::assets::item_art::{ItemArtCache, item_art_asset};
use crate::session::SessionController;
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;

/// Size of the art of a jewel.
const ICON_PX: f32 = 20.;

/// Target socket for [`SocketPopoverState`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SocketPopoverTarget {
    /// Socket node ID.
    pub(crate) node_id: u32,
    /// Socket display name.
    pub(crate) node_name: String,
    /// Window position where the menu of the socket opened.
    pub(crate) position: Point<Pixels>,
    /// Build generation when opened.
    pub(crate) generation: u64,
    /// Loads the art of the jewels.
    pub(crate) art_cache: Entity<ItemArtCache>,
}

/// Manages the allocated-socket jewel picker popover.
#[derive(Debug, Default)]
pub(crate) struct SocketPopoverState {
    target: Option<SocketPopoverTarget>,
}

impl SocketPopoverState {
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        self.target.is_some()
    }

    /// Opens the popover for `target`.
    pub(crate) fn open(&mut self, target: SocketPopoverTarget) {
        self.target = Some(target);
    }

    /// Closes the popover.
    pub(crate) fn close(&mut self) -> bool {
        self.target.take().is_some()
    }

    /// Closes the popover if the build changed or the socket is no longer allocated.
    pub(crate) fn sync(&mut self, generation: u64, is_allocated: impl Fn(u32) -> bool) {
        if let Some(target) = &self.target
            && (target.generation != generation || !is_allocated(target.node_id))
        {
            self.target = None;
        }
    }

    /// Renders the socket jewel popover when open.
    pub(crate) fn render<V: 'static>(
        &self,
        build: &BuildView,
        modal: ModalContext<'_, '_, V, Self>,
    ) -> Option<AnyElement> {
        let target = self.target.as_ref()?;
        let theme = Theme::get(modal.cx);
        let access = modal.access;
        let options = render_socket_options(build, target, modal.session, access, modal.cx);
        let close_entity = modal.cx.entity().downgrade();
        let outside_entity = modal.cx.entity().downgrade();

        let panel = div()
            .id("socket-jewel-popover")
            .occlude()
            .flex()
            .flex_col()
            .gap(px(6.))
            .min_w(px(220.))
            .max_w(px(300.))
            .max_h(px(280.))
            .overflow_y_scroll()
            .p(px(8.))
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border_strong)
            .text_size(theme.text.size)
            .text_color(theme.colors.text)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(move |_, _, cx| {
                let _ = outside_entity.update(cx, |view, cx| {
                    if access(view).close() {
                        cx.notify();
                    }
                });
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(target.node_name.clone()),
                    )
                    .child(
                        Button::new("socket-popover-close", "Close")
                            .compact()
                            .text_size(theme.text.compact)
                            .on_click(move |_, _, cx| {
                                let _ = close_entity.update(cx, |view, cx| {
                                    access(view).close();
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(options);

        Some(
            deferred(
                anchored()
                    .position(target.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(rubigo::layers::POPOVER)
            .into_any_element(),
        )
    }
}

fn render_socket_options<V: 'static>(
    build: &BuildView,
    target: &SocketPopoverTarget,
    session: &Entity<SessionController>,
    access: fn(&mut V) -> &mut SocketPopoverState,
    cx: &Context<V>,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let node_id = target.node_id;
    let socket = build.jewel_sockets.iter().find(|s| s.node_id == node_id);
    let active_item_id = socket.and_then(|s| s.item_id);
    let active_title = socket.and_then(|s| s.item_title.clone());

    let mut choices: Vec<(u32, String)> = build
        .jewel_items
        .iter()
        .map(|item| (item.id, item.title.clone()))
        .collect();
    if let Some(active_id) = active_item_id
        && !choices.iter().any(|(id, _)| *id == active_id)
    {
        let label = active_title.unwrap_or_else(|| format!("Item {active_id}"));
        choices.push((active_id, label));
    }

    let make_pick = |item_id: Option<u32>| {
        let pick_session = session.clone();
        let pick_entity = cx.entity().downgrade();
        move |cx: &mut gpui::App| {
            pick_session.update(cx, |session, cx| {
                session.make_tree_choice(TreeChoice::Jewel { node_id, item_id }, cx);
            });
            let _ = pick_entity.update(cx, |view, cx| {
                access(view).close();
                cx.notify();
            });
        }
    };

    let icon = |item_id: u32| {
        let item = build.all_items.iter().find(|item| item.id == item_id)?;
        let art = item_art_asset(session.read(cx).build_session(), build.game, item.into())?;
        Some(
            img(art.path)
                .image_cache(&target.art_cache)
                .size(px(ICON_PX))
                .flex_none()
                .object_fit(ObjectFit::Contain),
        )
    };
    let mut options = div().flex().flex_col().gap(px(4.)).child(option_button(
        "socket-opt-empty",
        None,
        "Empty socket",
        active_item_id.is_none(),
        theme,
        make_pick(None),
    ));
    for (item_id, title) in &choices {
        let item_id = *item_id;
        options = options.child(option_button(
            format!("socket-opt-{item_id}"),
            icon(item_id),
            title,
            active_item_id == Some(item_id),
            theme,
            make_pick(Some(item_id)),
        ));
    }
    if choices.is_empty() {
        options = options.child(
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child("No jewels in build items."),
        );
    }
    options
}

fn option_button(
    id: impl Into<gpui::ElementId>,
    icon: Option<Img>,
    label: &str,
    active: bool,
    theme: &Theme,
    on_pick: impl Fn(&mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .toggle_button(active)
        .aria_label(label.to_owned())
        .w_full()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(7.))
        .py(px(4.))
        .bg(if active {
            theme.colors.selection_fill
        } else {
            theme.controls.button.bg.normal
        })
        .border_1()
        .border_color(if active {
            theme.colors.accent_line
        } else {
            colors::border()
        })
        .text_size(theme.text.compact)
        .text_color(if active { white() } else { theme.colors.text })
        .focusable_row(theme)
        .cursor_pointer()
        .hover(|style| style.bg(theme.controls.button.bg.hover))
        .on_click(move |_, _, cx| on_pick(cx))
        .children(icon)
        .child(div().min_w_0().child(label.to_owned()))
}
