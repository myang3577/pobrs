//! Drawing of the "Gear" panel.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    Window, div, prelude::*, px,
};
use pob_session::views::items::slots::{EquipmentRow, parse_gear_socket_slot};
use rubigo::{IconName, Panel, Tab, Theme};

use super::super::ItemsTab;
use super::super::hover::{HoverPlace, tagged};
use super::super::layout::gear_hue;
use super::doll::{Arrangement, CELL_GAP, Cells, SlotSection, arrange, grid_height, grid_width};
use super::tile::Tile;
use crate::widgets::sets::BuildSetSelector;

/// Labels of the weapon set buttons.
const WEAPON_SET_LABELS: [&str; 3] = ["I", "II", "III"];
/// Width of a drop-down of sets.
const SET_SELECT_WIDTH: f32 = 130.;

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

/// The drop-down of `selector` for a build with `count` sets. One set has nothing to choose.
fn set_select(
    id: &'static str,
    selector: &gpui::Entity<BuildSetSelector>,
    count: usize,
    cx: &App,
) -> Option<AnyElement> {
    (count > 1).then(|| {
        tagged(id.to_owned(), selector.read(cx).select().clone())
            .w(px(SET_SELECT_WIDTH))
            .into_any_element()
    })
}

/// The tile of the slot `row` that takes `size`.
fn slot_tile(row: &EquipmentRow, size: (f32, f32)) -> Tile {
    let label = parse_gear_socket_slot(&row.slot)
        .map_or_else(|| row.label.clone(), |socket| format!("#{}", socket.index));
    Tile {
        place: HoverPlace::Slot(row.slot.clone()),
        name: row.slot.clone(),
        label,
        size,
    }
}

/// Tiles side by side in the middle that wrap.
fn tile_row() -> Div {
    div().flex().flex_wrap().justify_center().gap(px(CELL_GAP))
}

impl ItemsTab {
    /// The "Gear" panel with cells of `cell`.
    pub(in super::super) fn render_equipment(
        &self,
        cell: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Panel {
        let panel = Panel::new("Gear")
            .icon(IconName::Shirt, gear_hue())
            .flex_none();
        let Some(set_count) = self.build(cx).map(|build| build.sets.item_sets.len()) else {
            return panel.child(
                div()
                    .text_color(Theme::get(cx).colors.text_muted)
                    .child("Open a build to see its gear."),
            );
        };
        let game = self.session.read(cx).active_game();
        let Arrangement {
            grid,
            flasks,
            sections,
        } = arrange(game, &self.equipment.rows);
        let grid = self.render_grid(grid, cell, window, cx);
        let flasks: Vec<AnyElement> = flasks
            .into_iter()
            .map(|(row, cells)| self.render_tile(slot_tile(row, cells.size(cell)), window, cx))
            .collect();
        let sections: Vec<Div> = sections
            .into_iter()
            .map(|section| self.render_section(&section, cell, window, cx))
            .collect();
        let runes = self
            .equipment
            .runes
            .render(cx)
            .map(|runes| section("Runes", None, runes));
        let actions = [
            set_select("gear-set", &self.item_set, set_count, cx),
            self.render_weapon_sets(cx),
            Some(Self::render_gear_menu(cx).into_any_element()),
        ];
        actions
            .into_iter()
            .flatten()
            .fold(panel, Panel::action)
            .child(grid)
            // The charms stand on the bottom line of the flasks.
            .child(tile_row().items_end().pt(px(10.)).children(flasks))
            .children(sections)
            .children(runes)
            .child(self.render_jewels(cell, window, cx))
    }

    /// The slots `slots` at their cells, as in the inventory of the game.
    fn render_grid(
        &self,
        slots: Vec<(&EquipmentRow, Cells)>,
        cell: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let tiles: Vec<Div> = slots
            .into_iter()
            .map(|(row, cells)| {
                let (left, top) = cells.origin(cell);
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .child(self.render_tile(slot_tile(row, cells.size(cell)), window, cx))
            })
            .collect();
        div().flex().justify_center().child(
            div()
                .relative()
                .flex_none()
                .w(px(grid_width(cell)))
                .h(px(grid_height(cell)))
                .children(tiles),
        )
    }

    /// The buttons that choose the weapon set.
    fn render_weapon_sets(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sets = &self.build(cx)?.sets;
        let (active, count) = (sets.weapon_set, sets.weapon_set_count as usize);
        let theme = Theme::get(cx);
        let tabs = (1_u32..)
            .zip(WEAPON_SET_LABELS.iter().take(count))
            .map(|(set, label)| {
                Tab::new(format!("weapon-set-{set}"), *label)
                    .selected(active == set)
                    .px(px(9.))
                    .py(px(3.))
                    .rounded(theme.border.radius)
                    .shadow(Vec::new())
                    .when(active == set, |tab| tab.bg(theme.colors.raised))
                    .aria_label(format!("Weapon set {set}"))
                    .on_click(cx.listener(move |tab, _, _, cx| tab.show_weapon_set(set, cx)))
            });
        Some(
            div()
                .flex()
                .flex_none()
                .gap(px(2.))
                .p(px(2.))
                .rounded(theme.border.radius)
                .border_1()
                .border_color(theme.colors.hairline)
                .bg(theme.colors.background)
                .children(tabs)
                .into_any_element(),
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
        cell: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let tiles: Vec<AnyElement> = slots
            .rows
            .iter()
            .map(|row| self.render_tile(slot_tile(row, (cell, cell)), window, cx))
            .collect();
        section(slots.title, None, tile_row().children(tiles))
    }

    /// The jewel sockets of the passive tree, with the drop-down of the trees.
    fn render_jewels(&self, cell: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        let sockets = self.equipment.sockets.clone();
        let empty = sockets.is_empty().then(|| {
            div()
                .w_full()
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
                    size: (cell, cell),
                };
                self.render_tile(tile, window, cx)
            })
            .collect();
        let trees = self
            .build(cx)
            .map_or(0, |build| build.sets.tree_specs.len());
        section(
            "Jewels",
            set_select("jewel-tree", &self.passive_tree, trees, cx),
            tile_row().children(tiles).children(empty),
        )
    }
}
