//! One row of the upgrades: the art, the name, and the base of the item, where it is from, the
//! changes that it makes, and the button that equips it.

use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, IntoElement, KeyDownEvent, Modifiers,
    ParentElement, SharedString, Styled, Window, div, prelude::*, px,
};
use pob_build::trade::TradeSlot;
use pob_core::Game;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::views::items::card::{item_type_icon, poe2_item_type_icon};
use pob_session::views::items::database::upgrades::{UpgradeItem, UpgradeOrigin, change_text};
use pob_session::views::items::database::{SlotRules, database_row_name};
use rubigo::{Button, Icon, IconName, TextTooltip, Theme};

use super::super::detail::{active_item_art, art_box, game_manifest};
use super::super::drag::{DraggedItem, drag_ghost};
use super::super::pool::is_delete_key;
use super::equip::equip_text;
use super::filters::SlotFilter;
use super::render::{ROW_HEIGHT, rows_height};
use super::{UpgradeBrowser, UpgradeEvent, UpgradeRow};
use crate::assets::item_art::render_item_art_thumb;
use crate::widgets::colors;
use crate::widgets::input::pointer::ctrl_click_modifiers;
use crate::widgets::item_card::item_name_color;
use crate::widgets::slot_icon::render_ui_icon;

/// Side of the art box of a row.
const ART_BOX: f32 = 42.;
/// Padding at the sides of a row.
pub(super) const ROW_PADDING: f32 = 8.;
/// Gap between the parts of a row.
pub(super) const ROW_GAP: f32 = 10.;

impl UpgradeBrowser {
    /// Width of a column of changes.
    pub(super) const fn column_width(&self) -> f32 {
        if self.compact { 62. } else { 78. }
    }

    /// Width of the Equip button, which can name a slot.
    pub(super) fn button_width(&self) -> f32 {
        match (self.compact, &self.filters.slot) {
            (true, _) => 34.,
            (false, SlotFilter::Selected) => 84.,
            (false, _) => 176.,
        }
    }

    /// The changes of the item, `…` while the calculation of a change runs.
    fn render_changes(&self, raw: &str, cx: &App) -> Vec<Div> {
        let theme = Theme::get(cx);
        self.columns()
            .into_iter()
            .map(|(column, _)| {
                let cell = div()
                    .w(px(self.column_width()))
                    .flex_none()
                    .text_right()
                    .font_weight(FontWeight::SEMIBOLD);
                let Some((before, change)) = self.ranking.change(raw, column) else {
                    let waiting = self.is_ranking() && !self.ranking.is_known(raw);
                    return cell.text_color(theme.colors.text_muted).child(if waiting {
                        "…"
                    } else {
                        ""
                    });
                };
                let text = change_text(before, change);
                let color = if text.starts_with('0') {
                    theme.colors.text_muted
                } else if change > 0.0 {
                    colors::ok()
                } else {
                    colors::stat_negative()
                };
                cell.text_color(color).child(text)
            })
            .collect()
    }

    fn row_art(
        &self,
        item: &UpgradeItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let item = &item.item;
        let source = ItemArtSource {
            base_name: Some(&item.base_name),
            base_id: item.base_id.as_deref(),
            ..ItemArtSource::text(&item.raw)
        };
        let path = active_item_art(&self.session, source, cx).map(|art| art.path);
        path.and_then(|path| render_item_art_thumb(&path, ART_BOX - 6., window, cx))
            .or_else(|| {
                let weapon = item.weapon_type.is_some();
                let key = match self.game {
                    Game::Poe1 => item_type_icon(&item.item_type, weapon),
                    Game::Poe2 => poe2_item_type_icon(&item.item_type, weapon),
                };
                render_ui_icon(game_manifest(&self.session, cx).as_deref(), key?, 20.)
            })
    }

    /// The drag of `item`.
    fn row_drag(&self, item: &UpgradeItem, cx: &App) -> DraggedItem {
        let slots = item.slots.clone().unwrap_or_default();
        match item.origin {
            UpgradeOrigin::Build(id) => DraggedItem::Pool {
                id,
                name: item.item.name.clone(),
                slots,
            },
            UpgradeOrigin::Shared(_) => DraggedItem::Shared {
                name: item.item.name.clone(),
                raw: item.item.raw.clone(),
                slots,
            },
            UpgradeOrigin::Trade => DraggedItem::Trade {
                name: item.item.name.clone(),
                raw: item.item.raw.clone(),
                slots,
            },
            UpgradeOrigin::Database(_) => DraggedItem::Catalog {
                rules: SlotRules::of(self.game, self.session.read(cx).build()),
                item: Arc::new(item.item.clone()),
            },
        }
    }

    /// The name of the item, the mark of the best item, and its base with its source.
    fn render_name(item: &UpgradeItem, best: bool, cx: &App) -> Div {
        let theme = Theme::get(cx);
        let gold = colors::warn();
        let mark = best.then(|| {
            div()
                .id("upgrade-best")
                .debug_selector(|| "upgrade-best".to_owned())
                .flex()
                .flex_none()
                .items_center()
                .gap(px(3.))
                .text_size(theme.text.small)
                .text_color(gold)
                .tooltip(|_, cx| {
                    let text = "Biggest upgrade in this list";
                    cx.new(|_| TextTooltip(text.into())).into()
                })
                .child(Icon::new(IconName::Star).size(theme.text.small).color(gold))
                .child("Best")
        });
        let source = item.origin_text();
        let (name, base) = (&item.item.name, &item.item.base_name);
        let detail = if name == base {
            source
        } else {
            format!("{base}, {source}")
        };
        div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(item_name_color(&item.item.raw))
                            .child(name.clone()),
                    )
                    .children(mark),
            )
            .child(
                div()
                    .truncate()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(detail),
            )
    }

    fn render_equip(&self, item: &UpgradeItem, row: UpgradeRow, cx: &mut Context<Self>) -> Div {
        let slot = self.equip_slot(item, cx);
        let busy = self.session.read(cx).has_pending_edits();
        let name = database_row_name(&item.item);
        let text = equip_text(&self.filters.slot, slot.as_ref());
        let button = Button::new(
            SharedString::from(format!("upgrade-equip-{name}")),
            text.clone(),
        );
        let button = if self.compact {
            button.icon_only(IconName::Check)
        } else {
            button.icon(IconName::Check)
        };
        div()
            .w(px(self.button_width()))
            .flex_none()
            .flex()
            .justify_end()
            .child(
                button
                    .aria_label(format!("{text}: {name}"))
                    .disabled(slot.is_none() || busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let Some(item) = this.item(row) else {
                            return;
                        };
                        if let Some(slot) = this.equip_slot(item, cx) {
                            let (origin, raw) = (item.origin, item.item.raw.clone());
                            cx.emit(UpgradeEvent::Equip(origin, raw, slot));
                        }
                    })),
            )
    }

    pub(super) fn render_row(
        &self,
        at: usize,
        row: UpgradeRow,
        best: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.item(row) else {
            return div().into_any_element();
        };
        let can_edit = self.session.read(cx).build().is_some();
        let (origin, open_raw) = (item.origin, item.item.raw.clone());
        let color = item_name_color(&item.item.raw);
        let art = self.row_art(item, window, cx);
        let name = Self::render_name(item, best, cx);
        let changes = self.render_changes(&item.item.raw, cx);
        let equip = self.render_equip(item, row, cx);
        let drag = self.row_drag(item, cx);
        let selector = format!("upgrade-row-{}", database_row_name(&item.item));
        let theme = Theme::get(cx);
        let element = div()
            .id(SharedString::from(format!("upgrade-{row:?}")))
            .debug_selector(move || selector.clone())
            .size_full()
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .px(px(ROW_PADDING))
            .rounded(theme.border.radius)
            .cursor_pointer()
            .hover(|style| style.bg(theme.controls.list_row.bg.hover));
        let (element, bounds) = self.row_focus.track(&row, element, cx);
        let element = element
            .child(art_box(ART_BOX, color, art, cx))
            .child(name)
            .child(div().flex().flex_none().children(changes))
            .child(equip)
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                this.hover_row(row, &bounds, *hovered, Some(window), cx);
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.click_row(row, event.modifiers(), cx);
                if event.click_count() == 2 && can_edit {
                    cx.emit(UpgradeEvent::Open(origin, open_raw.clone()));
                }
            }))
            .on_aux_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if let Some(modifiers) = ctrl_click_modifiers(event, cx) {
                    this.click_row(row, modifiers, cx);
                }
            }))
            .on_key_down(cx.listener(move |_, event: &KeyDownEvent, _, cx| {
                if is_delete_key(event)
                    && matches!(origin, UpgradeOrigin::Build(_) | UpgradeOrigin::Shared(_))
                {
                    cx.stop_propagation();
                    cx.emit(UpgradeEvent::Delete(origin));
                }
            }))
            .when(can_edit, |row| row.on_drag(drag, drag_ghost));
        let menu = self.with_row_menu(element, row, cx).size_full();
        div()
            .absolute()
            .top(px(rows_height(at)))
            .left_0()
            .right_0()
            .h(px(ROW_HEIGHT))
            .py(px(1.))
            .border_b_1()
            .border_color(Theme::get(cx).colors.hairline)
            .child(menu)
            .into_any_element()
    }

    /// A Ctrl+click on a row equips its item in the slot of the item, or takes it off that slot. It
    /// adds an item that no slot takes to the build.
    fn click_row(&self, row: UpgradeRow, modifiers: Modifiers, cx: &mut Context<Self>) {
        let ctrl = (modifiers.control || modifiers.platform) && !modifiers.alt;
        if !ctrl || self.session.read(cx).build().is_none() {
            return;
        }
        let Some(item) = self.item(row) else {
            return;
        };
        let (origin, raw) = (item.origin, item.item.raw.clone());
        match self.default_slot(item, modifiers.shift, cx) {
            Some(TradeSlot::Slot(slot))
                if self.is_equipped_in(item, &TradeSlot::Slot(slot.clone()), cx) =>
            {
                cx.emit(UpgradeEvent::Unequip(slot));
            }
            Some(slot) => cx.emit(UpgradeEvent::Equip(origin, raw, slot)),
            None if matches!(origin, UpgradeOrigin::Build(_)) => {}
            None => cx.emit(UpgradeEvent::Add(raw)),
        }
    }
}
