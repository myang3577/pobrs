//! Drawing of the "Shared items" panel.

use gpui::{
    AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};
use pob_session::assets::item_art::ItemArtSource;
use pob_session::views::items::card::ItemDisplay;
use rubigo::{Button, IconName, Panel, ScrollArea, ScrollAxes, Theme};

use super::super::ItemsTab;
use super::super::detail::{active_item_art, art_box};
use super::super::drag::{DraggedItem, drag_ghost};
use super::super::hover::HoverPlace;
use super::super::layout::gear_hue;
use super::super::pool::is_delete_key;
use super::SharedEntry;
use crate::assets::item_art::render_item_art_thumb;
use crate::widgets::colors;
use crate::widgets::item_card::item_name_color;

/// Height of the scrolling list: about 7 rows.
const LIST_MAX_HEIGHT: f32 = 324.;
/// Side of the art box of a row.
const ROW_ART: f32 = 34.;

impl ItemsTab {
    /// The "Shared items" panel. Hidden while there are none: the menu of an item adds one.
    pub(in super::super) fn render_shared(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let error = self
            .shared
            .error
            .clone()
            .map(|error| div().text_color(colors::danger()).child(error));
        if error.is_none() && self.shared.items.is_empty() {
            return None;
        }
        let rows: Vec<AnyElement> = self
            .shared
            .items
            .iter()
            .map(|entry| self.render_shared_row(entry, window, cx))
            .collect();
        let list = div()
            .scroll_area("shared-rows", ScrollAxes::Vertical, &self.shared.scroll)
            .flex()
            .flex_col()
            .max_h(px(LIST_MAX_HEIGHT))
            .children(rows);
        let panel = Panel::new("Shared items")
            .icon(IconName::PackagePlus, gear_hue())
            .children(error)
            .child(list);
        Some(
            div()
                .id("shared-items")
                .debug_selector(|| "shared-items".to_owned())
                .flex_none()
                .can_drop(|dragged, _, _| {
                    dragged
                        .downcast_ref::<DraggedItem>()
                        .is_some_and(|item| !matches!(item, DraggedItem::Shared { .. }))
                })
                .on_drop(
                    cx.listener(|tab, dragged: &DraggedItem, _, cx| match dragged {
                        DraggedItem::Pool { id, .. } => tab.share_item(*id, cx),
                        DraggedItem::Catalog { item, .. } => tab.share_text(item.raw.clone(), cx),
                        DraggedItem::Trade { raw, .. } => tab.share_text(raw.clone(), cx),
                        DraggedItem::Shared { .. } => {}
                    }),
                )
                .child(panel)
                .into_any_element(),
        )
    }

    fn render_shared_row(
        &self,
        entry: &SharedEntry,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = entry.item.id;
        let place = HoverPlace::Shared(id);
        let raw = entry.item.raw.clone();
        let color = item_name_color(&raw);
        let art = active_item_art(&self.session, ItemArtSource::text(&raw), cx)
            .and_then(|art| render_item_art_thumb(&art.path, ROW_ART - 6., window, cx));
        let delete = Button::new(
            SharedString::from(format!("shared-delete-{id}")),
            format!("Delete {}", ItemDisplay::parse(&raw, None).name),
        )
        .icon_only(IconName::Trash2)
        .compact()
        .on_click(cx.listener(move |tab, _, _, cx| {
            cx.stop_propagation();
            tab.request_remove_shared(id, cx);
        }));
        let drag = DraggedItem::Shared {
            name: entry.item.name.clone(),
            raw: raw.clone(),
            slots: entry.slots.clone(),
        };
        let theme = Theme::get(cx);
        let row = div()
            .id(SharedString::from(format!("shared-row-{id}")))
            .debug_selector(move || format!("shared-row-{id}"))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(6.))
            .py(px(5.))
            .rounded(theme.border.radius)
            .cursor_pointer()
            .hover(|style| style.bg(theme.controls.list_row.bg.hover))
            .when(self.selection == place, |el| {
                el.bg(theme.colors.selection_fill)
            });
        let (row, bounds) = self.hover.targets.track(&place, row, cx);
        let row = row
            .child(art_box(ROW_ART, color, art, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(color)
                    .child(entry.item.name.clone()),
            )
            .child(delete)
            .on_hover(Self::hover_listener(place.clone(), bounds, cx))
            .children(self.render_place_card(&place, window, cx))
            .on_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                tab.select_place(HoverPlace::Shared(id), cx);
                if event.click_count() == 2 {
                    tab.open_item_text(raw.clone(), cx);
                }
            }))
            .on_key_down(cx.listener(move |tab, event: &KeyDownEvent, _, cx| {
                if is_delete_key(event) {
                    cx.stop_propagation();
                    tab.request_remove_shared(id, cx);
                }
            }))
            .on_drag(drag, drag_ghost);
        Self::with_item_menu(row, HoverPlace::Shared(id), cx).into_any_element()
    }
}
