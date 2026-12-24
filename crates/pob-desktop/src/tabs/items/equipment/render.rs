//! Drawing of the "Equipment" panel.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    Window, div, px,
};
use pob_session::views::items::slots::parse_gear_socket_slot;
use rubigo::{Button, IconName, Panel, Theme};

use super::super::ItemsTab;
use super::super::hover::{HoverPlace, tagged};
use super::super::layout::{PageWidth, gear_hue, segment, segments};
use super::doll::{CellSize, SlotSection, arrange};
use super::tile::Tile;
use crate::widgets::sets::BuildSetSelector;

/// Side of the tile of a socket.
const SOCKET_TILE: f32 = 46.;
/// Gap between the tiles of a section.
const TILE_GAP: f32 = 6.;
/// Labels of the weapon set buttons.
const WEAPON_SET_LABELS: [&str; 3] = ["I", "II", "III"];

/// The size of a cell of the picture on a page of `width`.
const fn cell_size(width: PageWidth) -> CellSize {
    match width {
        PageWidth::Compact => CellSize {
            width: 50.,
            height: 44.,
        },
        PageWidth::Stacked | PageWidth::Wide => CellSize {
            width: 64.,
            height: 52.,
        },
    }
}

/// A group of the panel with `title`, and `controls` at the end of the title row.
fn section(
    title: impl Into<SharedString>,
    controls: Option<AnyElement>,
    content: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(7.))
        .pt(px(14.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.into()),
                )
                .children(controls),
        )
        .child(content)
}

/// The set drop-down of `selector` and the button that manages the sets.
fn set_controls(
    selector: &gpui::Entity<BuildSetSelector>,
    (id, label): (&'static str, &'static str),
    cx: &App,
) -> Div {
    let manage = selector.downgrade();
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(div().w(px(130.)).child(selector.read(cx).select().clone()))
        .child(
            Button::new(id, label)
                .icon_only(IconName::Settings2)
                .on_click(move |_, _, cx| {
                    let _ = manage.update(cx, BuildSetSelector::open_manager);
                }),
        )
}

impl ItemsTab {
    /// The "Equipment" panel.
    pub(in super::super) fn render_equipment(
        &self,
        width: PageWidth,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Panel {
        let panel = Panel::new("Equipment")
            .icon(IconName::Shirt, gear_hue())
            .flex_none();
        if self.build(cx).is_none() {
            return panel.child(
                div()
                    .text_color(Theme::get(cx).colors.text_muted)
                    .child("Open a build to see its equipment."),
            );
        }
        let game = self.session.read(cx).active_game();
        let cell = cell_size(width);
        let (picture, sections) = arrange(game, &self.equipment.rows);
        let tiles: Vec<AnyElement> = picture
            .into_iter()
            .map(|(row, cells)| {
                let (left, top) = cells.origin(cell);
                let tile = Tile {
                    place: HoverPlace::Slot(row.slot.clone()),
                    name: row.slot.clone(),
                    label: row.label.clone(),
                    size: cells.size(cell),
                };
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .child(self.render_tile(tile, window, cx))
                    .into_any_element()
            })
            .collect();
        let (picture_width, picture_height) = cell.picture();
        let sections: Vec<Div> = sections
            .into_iter()
            .map(|section| self.render_section(&section, cell, window, cx))
            .collect();
        let runes = self
            .equipment
            .runes
            .render(cx)
            .map(|runes| section("Runes", None, runes));
        panel
            .action(set_controls(
                &self.item_set,
                ("set-manage-item-set", "Manage item sets"),
                cx,
            ))
            .child(self.render_toolbar(cx))
            .child(
                div().flex().justify_center().child(
                    div()
                        .relative()
                        .w(px(picture_width))
                        .h(px(picture_height))
                        .children(tiles),
                ),
            )
            .children(sections)
            .children(runes)
            .child(self.render_jewels(window, cx))
    }

    /// The weapon sets and the trade search of all slots.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let sets = self.build(cx).map(|build| {
            let count = build.sets.weapon_set_count as usize;
            (build.sets.weapon_set, count)
        });
        let buttons = sets.map(|(active, count)| {
            let tabs = (1_u32..)
                .zip(WEAPON_SET_LABELS.iter().take(count))
                .map(|(set, label)| {
                    segment(format!("weapon-set-{set}"), *label, active == set, cx)
                        .aria_label(format!("Weapon set {set}"))
                        .on_click(cx.listener(move |tab, _, _, cx| tab.show_weapon_set(set, cx)))
                });
            segments(cx).children(tabs)
        });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .pb(px(12.))
            .children(buttons)
            .child(
                Button::new("items-trade-search", "Trade for these items")
                    .icon(IconName::ShoppingCart)
                    .tooltip("Search the trade site for upgrades to your equipped items.")
                    .on_click(cx.listener(|tab, _, window, cx| tab.open_trade_search(window, cx))),
            )
    }

    fn show_weapon_set(&mut self, set: u32, cx: &mut Context<Self>) {
        let current = self.build(cx).map(|build| build.sets.weapon_set);
        if current != Some(set) {
            self.session.update(cx, |session, cx| {
                session.run_edit(move |session| session.set_weapon_set(set), cx);
            });
        }
    }

    /// The slots of `slots` as tiles that wrap.
    fn render_section(
        &self,
        slots: &SlotSection<'_>,
        cell: CellSize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let tiles: Vec<AnyElement> = slots
            .rows
            .iter()
            .map(|row| {
                let socket = parse_gear_socket_slot(&row.slot);
                let tile = Tile {
                    place: HoverPlace::Slot(row.slot.clone()),
                    name: row.slot.clone(),
                    label: socket
                        .map_or_else(|| row.label.clone(), |socket| format!("#{}", socket.index)),
                    size: if slots.sockets {
                        (SOCKET_TILE, SOCKET_TILE)
                    } else {
                        (cell.width, cell.height)
                    },
                };
                self.render_tile(tile, window, cx)
            })
            .collect();
        section(slots.title, None, tile_row().children(tiles))
    }

    /// The jewel sockets of the passive tree, with the drop-down of the trees.
    fn render_jewels(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let sockets = self.equipment.sockets.clone();
        let empty = sockets.is_empty().then(|| {
            div()
                .text_color(Theme::get(cx).colors.text_muted)
                .child("Allocate a jewel socket on the passive tree to use a jewel.")
        });
        let tiles: Vec<AnyElement> = sockets
            .into_iter()
            .map(|socket| {
                let tile = Tile {
                    place: HoverPlace::Socket(socket.node_id),
                    name: format!("Socket #{}", socket.index),
                    label: format!("#{}", socket.index),
                    size: (SOCKET_TILE, SOCKET_TILE),
                };
                self.render_tile(tile, window, cx)
            })
            .collect();
        let controls = set_controls(
            &self.passive_tree,
            ("set-manage-tree-spec", "Manage passive trees"),
            cx,
        );
        section(
            "Jewels",
            Some(tagged("jewel-tree".to_owned(), controls).into_any_element()),
            tile_row().children(tiles).children(empty),
        )
    }
}

/// Tiles side by side that wrap.
fn tile_row() -> Div {
    div().flex().flex_wrap().gap(px(TILE_GAP))
}
