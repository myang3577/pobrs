//! The sockets of the display item: colour drop-downs, links, and "+" in `PoE` 1, and the `S`
//! (rune sockets) and `J` (jewel sockets) boxes in `PoE` 2.

use gpui::{
    App, AppContext, Context, Div, Entity, ParentElement, SharedString, Styled, Subscription,
    Window, div, px,
};
use pob_app::ItemCraftPatch;
use pob_core::Game;
use pob_workbench::views::DisplayItemView;
use pob_workbench::views::items::crafting::sockets::{
    MAX_SOCKETS, SOCKET_COLORS, Socket, can_add_socket, colored_indexes, format_socket_counts,
    format_sockets, has_link_box, linked_to_next, parse_sockets, socket_counts, with_color,
    with_link, with_new_socket,
};
use rubigo::{Checkbox, NumberField, NumberFieldEvent, Theme};

use super::ItemControls;
use super::layout::{NUMBER_WIDTH, button, craft_row, select};
use crate::tabs::items::choice::Choice;
use crate::tabs::items::hover::tagged;

/// The colour drop-down of a socket.
struct ColorBox {
    choice: Choice<String>,
    _subscription: Subscription,
}

/// The socket controls of the item.
pub(super) struct SocketControls {
    colors: Vec<ColorBox>,
    /// The sockets that the colour drop-downs show.
    sockets: Vec<Socket>,
    runes: Entity<NumberField>,
    jewels: Entity<NumberField>,
}

/// A `PoE` 2 socket count box.
fn count_box(
    label: &'static str,
    window: &mut Window,
    subscriptions: &mut Vec<Subscription>,
    cx: &mut Context<ItemControls>,
) -> Entity<NumberField> {
    let field = cx.new(|cx| {
        NumberField::new(Some(0.), window, cx)
            .integer()
            .range(0., f64::from(MAX_SOCKETS))
            .aria_label(format!("{label} sockets"), cx)
    });
    subscriptions.push(
        cx.subscribe(&field, move |c: &mut ItemControls, _, event, cx| {
            let NumberFieldEvent::Commit(Some(value)) = *event else {
                return;
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the field holds a whole number from 0 to 6"
            )]
            let count = value as u32;
            let Some(item) = c.item(cx) else {
                return;
            };
            let (runes, jewels) = socket_counts(&item.craft_state.sockets);
            let layout = if label == "S" {
                format_socket_counts(count, jewels)
            } else {
                format_socket_counts(runes, count)
            };
            if layout != format_socket_counts(runes, jewels) {
                c.patch(
                    ItemCraftPatch {
                        sockets: Some(layout),
                        ..ItemCraftPatch::default()
                    },
                    cx,
                );
            }
        }),
    );
    field
}

impl SocketControls {
    pub(super) fn new(
        window: &mut Window,
        subscriptions: &mut Vec<Subscription>,
        cx: &mut Context<ItemControls>,
    ) -> Self {
        Self {
            colors: Vec::new(),
            sockets: Vec::new(),
            runes: count_box("S", window, subscriptions, cx),
            jewels: count_box("J", window, subscriptions, cx),
        }
    }

    /// Shows the sockets of `item`.
    pub(super) fn sync(
        controls: &mut ItemControls,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) {
        controls.sockets.sockets = parse_sockets(&item.craft_state.sockets);
        Self::ensure_colors(controls, cx);
        controls.sockets.show(item, busy, cx);
    }

    fn show(&mut self, item: &DisplayItemView, busy: bool, cx: &mut App) {
        let (runes, jewels) = socket_counts(&item.craft_state.sockets);
        for (field, count) in [(&self.runes, runes), (&self.jewels, jewels)] {
            field.update(cx, |field, cx| {
                field.set_value(Some(f64::from(count)), cx);
                field.set_disabled(busy, cx);
            });
        }
        let options: Vec<(String, String)> = SOCKET_COLORS
            .iter()
            .map(|color| ((*color).to_owned(), (*color).to_owned()))
            .collect();
        for (index, socket) in self.sockets.iter().enumerate() {
            if let Some(color) = self.colors.get_mut(index) {
                color
                    .choice
                    .set(options.clone(), Some(&socket.color), busy, cx);
            }
        }
    }

    /// Makes a colour drop-down for each socket.
    fn ensure_colors(controls: &mut ItemControls, cx: &mut Context<ItemControls>) {
        while controls.sockets.colors.len() < controls.sockets.sockets.len() {
            let index = controls.sockets.colors.len();
            let (choice, subscription) = Choice::new(
                select(
                    format!("socket-color-{index}"),
                    format!("Socket {} colour", index + 1),
                    "",
                    cx,
                ),
                move |c: &ItemControls| c.sockets.colors.get(index).map(|color| &color.choice),
                move |c: &mut ItemControls, color: String, cx| {
                    let next = with_color(&c.sockets.sockets, index, &color);
                    c.set_sockets(&next, cx);
                },
                cx,
            );
            controls.sockets.colors.push(ColorBox {
                choice,
                _subscription: subscription,
            });
        }
    }

    /// The socket row, or nothing for an item that can have no sockets.
    pub(super) fn render(
        &self,
        game: Game,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) -> Option<Div> {
        let state = &item.craft_state;
        if !state.can_socket {
            return None;
        }
        if game == Game::Poe2 {
            let muted = Theme::get(cx).colors.text_muted;
            let boxes = [("S", &self.runes), ("J", &self.jewels)].map(|(label, field)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_color(muted).child(label))
                    .child(tagged(
                        format!("sockets-{label}"),
                        div().w(px(NUMBER_WIDTH)).child(field.clone()),
                    ))
            });
            return Some(craft_row().children(boxes));
        }
        let limits = state
            .socket_limits
            .as_ref()
            .filter(|limits| limits.selectable > 0)?;
        let mut row = craft_row();
        for index in colored_indexes(&self.sockets, limits.selectable) {
            let Some(color) = self.colors.get(index) else {
                continue;
            };
            let mut control = div()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(color.choice.tagged(cx));
            if has_link_box(&self.sockets, index, limits.selectable) {
                let linked = linked_to_next(&self.sockets, index);
                control = control.child(tagged(
                    format!("socket-link-{index}"),
                    Checkbox::new(
                        SharedString::from(format!("socket-link-{index}")),
                        "",
                        linked,
                    )
                    .aria_label(format!("Link sockets {} and {}", index + 1, index + 2))
                    .disabled(busy)
                    .on_change(cx.listener(move |c, checked: &bool, _, cx| {
                        let next = with_link(&c.sockets.sockets, index, *checked);
                        c.set_sockets(&next, cx);
                    })),
                ));
            }
            row = row.child(control);
        }
        if can_add_socket(&self.sockets, limits) {
            let limits = limits.clone();
            row = row.child(button(
                "socket-add",
                "+",
                busy,
                cx.listener(move |c, _, _, cx| {
                    let next = with_new_socket(&c.sockets.sockets, &limits);
                    c.set_sockets(&next, cx);
                }),
            ));
        }
        Some(row)
    }
}

impl ItemControls {
    /// Gives the item the `PoE` 1 socket layout of `sockets`.
    fn set_sockets(&mut self, sockets: &[Socket], cx: &mut Context<Self>) {
        self.patch(
            ItemCraftPatch {
                sockets: Some(format_sockets(sockets)),
                ..ItemCraftPatch::default()
            },
            cx,
        );
    }
}
