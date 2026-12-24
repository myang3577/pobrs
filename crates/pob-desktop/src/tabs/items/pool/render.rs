//! Drawing of the "Not equipped" panel, and the rows of the item lists.

use gpui::{
    AnyElement, App, ClickEvent, Context, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, div, prelude::*, px,
};
use pob_session::assets::item_art::ItemArtSource;
use pob_session::views::items::BuildItemView;
use pob_session::views::items::card::build_item_icon;
use pob_session::views::items::pool::{
    ANY_LOADOUT, EMPTY_POOL_TEXT, NO_FILTER_MATCH_TEXT, socketed_ids, usage_text,
};
use rubigo::{Button, IconName, Menu, Panel, ScrollArea, ScrollAxes, Theme};

use super::super::ItemsTab;
use super::super::drag::{DraggedItem, drag_ghost};
use super::super::hover::HoverPlace;
use super::super::layout::gear_hue;
use crate::assets::item_art::{item_art_asset, render_item_art_box, render_item_art_thumb};
use crate::widgets::input::pointer::ctrl_click_modifiers;
use crate::widgets::item_card::item_name_color;
use crate::widgets::slot_icon::render_ui_icon;

/// Height of the scrolling item lists: about 7 rows.
const LIST_MAX_HEIGHT: f32 = 324.;
/// Side of the art box of a row.
const ROW_ART: f32 = 34.;

/// Whether `event` is the Delete or Backspace key with no modifier, which deletes the focused row.
pub(in super::super) fn is_delete_key(event: &KeyDownEvent) -> bool {
    let keystroke = &event.keystroke;
    matches!(keystroke.key.as_str(), "delete" | "backspace") && !keystroke.modifiers.modified()
}

/// The list of `rows`, which scrolls when it is long.
pub(in super::super) fn row_list(
    id: &'static str,
    scroll: &ScrollHandle,
    rows: Vec<AnyElement>,
) -> AnyElement {
    div()
        .scroll_area(id, ScrollAxes::Vertical, scroll)
        .flex()
        .flex_col()
        .max_h(px(LIST_MAX_HEIGHT))
        .children(rows)
        .into_any_element()
}

/// Muted text in place of a list.
pub(in super::super) fn list_notice(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_color(Theme::get(cx).colors.text_muted)
        .child(text.into())
        .into_any_element()
}

/// The box of the art of an item on the color `color` of its rarity.
pub(in super::super) fn art_box(
    side: f32,
    color: Hsla,
    art: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(Theme::get(cx).border.radius)
        .bg(color.opacity(0.09))
        .border_1()
        .border_color(color.opacity(0.38))
        .children(art)
        .into_any_element()
}

/// A row of an item list.
pub(in super::super) struct ListRow {
    pub(in super::super) place: HoverPlace,
    pub(in super::super) selector: String,
    pub(in super::super) name: String,
    pub(in super::super) detail: Option<String>,
    pub(in super::super) raw: String,
    pub(in super::super) art: Option<AnyElement>,
    /// The button that deletes the item.
    pub(in super::super) delete: Button,
}

impl ItemsTab {
    /// `row` as an element with its card, its hover, and its focus.
    pub(in super::super) fn render_list_row(
        &self,
        row: ListRow,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let color = item_name_color(&row.raw);
        let art = art_box(ROW_ART, color, row.art, cx);
        let theme = Theme::get(cx);
        let selected = self.selection == row.place;
        let selector = row.selector.clone();
        let element = div()
            .id(SharedString::from(row.selector))
            .debug_selector(move || selector.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(6.))
            .py(px(5.))
            .rounded(theme.border.radius)
            .cursor_pointer()
            .hover(|style| style.bg(theme.controls.list_row.bg.hover))
            .when(selected, |el| el.bg(theme.colors.selection_fill));
        let (element, bounds) = self.hover.targets.track(&row.place, element, cx);
        element
            .child(art)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_color(color).child(row.name))
                    .children(row.detail.map(|detail| {
                        div()
                            .truncate()
                            .text_size(theme.text.small)
                            .text_color(theme.colors.text_muted)
                            .child(detail)
                    })),
            )
            .child(row.delete)
            .on_hover(Self::hover_listener(row.place.clone(), bounds, cx))
            .children(self.render_place_card(&row.place, window, cx))
    }

    /// The "Not equipped" panel, or the items that the loadout filter chooses.
    pub(in super::super) fn render_pool(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let can_edit = self.pool_can_edit(cx);
        let visible: Vec<BuildItemView> =
            self.visible_pool_items(cx).into_iter().cloned().collect();
        let empty = visible.is_empty().then(|| {
            let has_items = self
                .build(cx)
                .is_some_and(|build| !build.all_items.is_empty());
            let filtered = has_items && self.pool.is_filtered();
            list_notice(
                if filtered {
                    NO_FILTER_MATCH_TEXT
                } else {
                    EMPTY_POOL_TEXT
                },
                cx,
            )
        });
        let rows: Vec<AnyElement> = visible
            .iter()
            .map(|item| self.render_pool_row(item, can_edit, window, cx))
            .collect();
        let tab = cx.entity().downgrade();
        let more = Menu::new("pool-more", "More", move |_, cx| {
            tab.update(cx, |tab, cx| tab.pool_menu(cx))
                .unwrap_or_default()
        })
        .disabled(self.build(cx).is_none());
        let panel = Panel::new(self.pool.choice.clone())
            .icon(IconName::Layers, gear_hue())
            .flex_none()
            .action(div().debug_selector(|| "pool-more".to_owned()).child(more))
            .children(empty)
            .child(row_list("pool-rows", &self.pool.scroll, rows));
        div()
            .id("item-pool")
            .debug_selector(|| "item-pool".to_owned())
            .flex_none()
            .can_drop(move |dragged, _, _| {
                can_edit
                    && dragged
                        .downcast_ref::<DraggedItem>()
                        .is_some_and(|item| !matches!(item, DraggedItem::Pool { .. }))
            })
            .on_drop(cx.listener(|tab, dragged: &DraggedItem, _, cx| {
                tab.add_dropped_item(dragged, cx);
            }))
            .child(panel)
            .into_any_element()
    }

    /// The art of build item `item` in a box of `size`, or the icon of its type when the game has
    /// no item art.
    pub(in super::super) fn build_item_art(
        &self,
        item: &BuildItemView,
        size: (f32, f32),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session.read(cx);
        let game = session.active_game();
        let path = item_art_asset(session.build_session(), game, item.into()).map(|art| art.path);
        path.and_then(|path| render_item_art_box(&path, size, window, cx))
    }

    /// The art of item text `raw` for a row, or the icon of an item type.
    pub(in super::super) fn row_art(
        &self,
        source: ItemArtSource<'_>,
        icon: Option<&str>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let path =
            super::super::detail::active_item_art(&self.session, source, cx).map(|art| art.path);
        path.and_then(|path| render_item_art_thumb(&path, ROW_ART - 6., window, cx))
            .or_else(|| render_ui_icon(self.manifest(cx).as_deref(), icon?, 18.))
    }

    fn render_pool_row(
        &self,
        item: &BuildItemView,
        can_edit: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((game, usage)) = self.build(cx).map(|build| {
            let socketed = socketed_ids(&build.jewel_sockets);
            let usage = usage_text(item, &build.sets, &socketed);
            (build.game, usage.or_else(|| item.equipped_slot.clone()))
        }) else {
            return div().into_any_element();
        };
        let id = item.id;
        let (click_item, aux_item, delete_item) = (item.clone(), item.clone(), item.clone());
        let can_reorder = self.pool.choice == ANY_LOADOUT;
        let delete = Button::new(
            SharedString::from(format!("pool-delete-{id}")),
            format!("Delete {}", item.title),
        )
        .icon_only(IconName::Trash2)
        .compact()
        .disabled(!can_edit)
        .on_click(cx.listener(move |tab, _, _, cx| {
            cx.stop_propagation();
            tab.request_delete(&delete_item, cx);
        }));
        let row = ListRow {
            place: HoverPlace::Pool(id),
            selector: format!("pool-row-{id}"),
            name: item.name.clone(),
            detail: usage,
            raw: item.raw.clone(),
            art: self.row_art(item.into(), build_item_icon(game, item), window, cx),
            delete,
        };
        let row = self
            .render_list_row(row, window, cx)
            .on_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                tab.click_pool_item(&click_item, event.modifiers(), cx);
                if event.click_count() == 2 && can_edit {
                    tab.open_build_item(id, cx);
                }
            }))
            .on_aux_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                if let Some(modifiers) = ctrl_click_modifiers(event, cx) {
                    tab.click_pool_item(&aux_item, modifiers, cx);
                }
            }))
            .on_key_down(cx.listener(move |tab, event: &KeyDownEvent, _, cx| {
                if is_delete_key(event) {
                    cx.stop_propagation();
                    tab.delete_pool_item(id, cx);
                }
            }))
            .when(can_edit, |row| {
                row.on_drag(DraggedItem::of_build(item), drag_ghost)
            })
            .can_drop(move |dragged, _, _| {
                dragged
                    .downcast_ref::<DraggedItem>()
                    .is_some_and(|dragged| match dragged {
                        DraggedItem::Pool { id: dragged, .. } => can_reorder && *dragged != id,
                        DraggedItem::Catalog { .. } | DraggedItem::Shared { .. } => can_edit,
                    })
            })
            .on_drop(cx.listener(move |tab, dragged: &DraggedItem, _, cx| {
                cx.stop_propagation();
                match dragged {
                    DraggedItem::Pool { id: dragged, .. } => tab.move_pool_item(*dragged, id, cx),
                    DraggedItem::Catalog { .. } | DraggedItem::Shared { .. } => {
                        tab.add_dropped_item(dragged, cx);
                    }
                }
            }));
        Self::with_item_menu(row, HoverPlace::Pool(id), cx).into_any_element()
    }
}
