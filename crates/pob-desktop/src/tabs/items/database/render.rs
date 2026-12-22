//! Drawing of the item databases. A database can list more than a thousand items, so the list
//! draws only the rows near the window.

use std::ops::Range;
use std::sync::Arc;

use gpui::{
    AnyElement, ClickEvent, Context, Div, InteractiveElement, IntoElement, Modifiers,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, img,
    prelude::*, px,
};
use pob_core::Game;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::views::items::card::{item_type_icon, poe2_item_type_icon};
use pob_session::views::items::database::{CatalogItem, DatabaseKind, database_row_name};
use rubigo::{Tab, Theme};

use super::super::drag::{DraggedItem, drag_ghost};
use super::super::hover::probe;
use super::picker::Picker;
use super::{DatabaseBrowser, DatabaseEvent, ListState};
use crate::assets::asset_path;
use crate::assets::item_art::{item_art_asset, render_item_art_thumb};
use crate::widgets::colors;
use crate::widgets::item_card::{ItemCardView, PreviewTarget, floating_card, item_name_color};

/// Height of a database row.
pub(super) const ROW_HEIGHT: f32 = 21.;
/// Width of the "Import from:" drop-down.
const IMPORT_FROM_WIDTH: f32 = 110.;
/// Rows drawn beyond the window edges.
const OVERSCAN: usize = 8;
/// Indent of the database list.
const LIST_INDENT: f32 = 40.;

/// The positions of the rows of `picker` that the window can show, with some rows beyond its
/// edges.
fn drawn_rows(picker: &Picker, window: &Window) -> Range<usize> {
    let count = picker.rows.len();
    let top = f32::from(picker.list_bounds.get().top());
    let height = f32::from(window.viewport_size().height);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Row positions are small non-negative counts."
    )]
    let (first, last) = {
        let first = ((-top) / ROW_HEIGHT).floor().max(0.) as usize;
        let last = ((height - top) / ROW_HEIGHT).ceil().max(0.) as usize;
        (first.saturating_sub(OVERSCAN), (last + OVERSCAN).min(count))
    };
    first..last.max(first)
}

fn pair(left: impl IntoElement, right: impl IntoElement) -> Div {
    div()
        .flex()
        .gap(px(4.))
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_1().min_w_0().child(right))
}

impl DatabaseBrowser {
    fn notice(&self, kind: DatabaseKind) -> Option<(String, bool)> {
        let noun = format!("{} items", kind.noun().to_lowercase());
        if !self.loaded {
            return Some((format!("Game data is required to browse {noun}."), false));
        }
        match self.lists.get(&kind) {
            None | Some(ListState::Loading) => Some((format!("Loading {noun}..."), false)),
            Some(ListState::Failed(error)) => {
                Some((format!("Could not load {noun}: {error}"), true))
            }
            Some(ListState::Ready(items)) if items.is_empty() => {
                Some((format!("No {noun} found."), false))
            }
            Some(ListState::Ready(_)) => None,
        }
    }

    fn render_selector(&self, cx: &mut Context<Self>) -> AnyElement {
        let row = div().flex().items_center().gap(px(5.6));
        if self.game == Game::Poe1 {
            return row
                .child(
                    div()
                        .flex_1()
                        .text_color(Theme::get(cx).colors.text_muted)
                        .child("Import from:"),
                )
                .child(
                    div()
                        .w(px(IMPORT_FROM_WIDTH))
                        .child(self.kind_choice.select().clone()),
                )
                .into_any_element();
        }
        let active = self.active_kind();
        row.child("Import from:")
            .children(DatabaseKind::for_game(self.game).iter().map(|kind| {
                let kind = *kind;
                Tab::new(
                    SharedString::from(format!("db-kind-{}", kind.noun())),
                    kind.label(),
                )
                .selected(active == kind)
                .on_click(cx.listener(move |this, _, _, cx| this.select_kind(kind, cx)))
                .into_any_element()
            }))
            .into_any_element()
    }

    fn render_filters(picker: &Picker) -> Div {
        let c = &picker.controls;
        let mut filters = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(pair(c.slot.select().clone(), c.item_type.select().clone()));
        if picker.kind == DatabaseKind::Unique {
            let sort = div()
                .debug_selector(|| "db-sort-Unique".to_owned())
                .child(c.sort.select().clone());
            filters = filters
                .child(pair(sort, c.league.select().clone()))
                .child(pair(
                    c.requirement.select().clone(),
                    c.source.select().clone(),
                ));
        }
        let noun = picker.kind.noun();
        let mut search = div()
            .min_w_0()
            .debug_selector(move || format!("db-search-{noun}"))
            .child(c.search.clone());
        search.style().flex_grow = Some(2.5);
        filters.child(
            div()
                .flex()
                .gap(px(4.))
                .child(search.flex_basis(px(0.)))
                .child(
                    div()
                        .flex_1()
                        .flex_basis(px(0.))
                        .min_w_0()
                        .child(c.mode.select().clone()),
                ),
        )
    }

    fn render_picker(
        &self,
        kind: DatabaseKind,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(picker) = self.pickers.get(&kind) else {
            return div().into_any_element();
        };
        let theme = Theme::get(cx);
        let items = self.items(kind);
        let notice = self.notice(kind).map(|(text, failed)| {
            div()
                .my(px(14.))
                .text_color(if failed {
                    colors::danger()
                } else {
                    theme.colors.text_muted
                })
                .child(text)
        });
        let status = if let Some(error) = &picker.sort_error {
            Some(
                div()
                    .my(px(14.))
                    .text_color(colors::danger())
                    .child(error.clone()),
            )
        } else if picker.sorting(&items) {
            Some(
                div()
                    .my(px(14.))
                    .text_color(theme.colors.text_muted)
                    .child("Sorting..."),
            )
        } else {
            None
        };
        let no_match = (!items.is_empty() && picker.rows.is_empty()).then(|| {
            div()
                .my(px(14.))
                .text_color(theme.colors.text_muted)
                .child("No items found that match those filters.")
        });
        let list = self.render_rows(picker, &items, window, cx);
        div()
            .flex()
            .flex_col()
            .child(Self::render_filters(picker))
            .children(notice)
            .children(status)
            .children(no_match)
            .child(list)
            .into_any_element()
    }

    fn render_rows(
        &self,
        picker: &Picker,
        items: &Arc<Vec<CatalogItem>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = picker.rows.len();
        let rows: Vec<AnyElement> = drawn_rows(picker, window)
            .filter_map(|at| {
                let index = *picker.rows.get(at)?;
                Some(self.render_row(picker.kind, at, index, &items[index], window, cx))
            })
            .collect();
        let hovered = self.hovered.is_some_and(|(kind, _)| kind == picker.kind);
        let card = hovered
            .then(|| self.render_card(picker, window, cx))
            .flatten();
        #[expect(clippy::cast_precision_loss, reason = "Row counts are small.")]
        let total = count as f32 * ROW_HEIGHT;
        div()
            .id(SharedString::from(format!(
                "db-list-{}",
                picker.kind.noun()
            )))
            .relative()
            .my(px(14.))
            .ml(px(LIST_INDENT))
            .h(px(total))
            .child(probe(&picker.list_bounds))
            .children(rows)
            .children(card)
            .into_any_element()
    }

    fn render_row(
        &self,
        kind: DatabaseKind,
        at: usize,
        index: usize,
        item: &CatalogItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let game = self.game;
        let can_edit = self.session.read(cx).build().is_some();
        let (has_item_art, art_path) = {
            let build_session = self.session.read(cx).build_session();
            let has_manifest = build_session
                .assets()
                .item_art_manifest(game)
                .ok()
                .flatten()
                .is_some();
            let path = has_manifest
                .then(|| {
                    item_art_asset(
                        build_session,
                        game,
                        ItemArtSource {
                            base_name: Some(&item.base_name),
                            base_id: item.base_id.as_deref(),
                            ..ItemArtSource::text(&item.raw)
                        },
                    )
                })
                .flatten()
                .map(|art| art.path);
            (has_manifest, path)
        };
        let icon = if has_item_art {
            art_path
                .as_ref()
                .and_then(|path| render_item_art_thumb(path, 18., window, cx))
        } else {
            let key = match game {
                Game::Poe1 => item_type_icon(&item.item_type, item.weapon_type.is_some()),
                Game::Poe2 => poe2_item_type_icon(&item.item_type, item.weapon_type.is_some()),
            };
            self.row_icon(key, cx)
        };
        #[expect(clippy::cast_precision_loss, reason = "Row positions are small.")]
        let y = at as f32 * ROW_HEIGHT;
        let raw = item.raw.clone();
        let click_raw = raw.clone();
        let drag = DraggedItem::Catalog {
            game,
            item: Arc::new(item.clone()),
        };
        let row = div().id(SharedString::from(format!(
            "db-{}-row-{index}",
            kind.noun()
        )));
        let (row, _) = self.row_focus.track(&(kind, index), row, cx);
        let row = row
            .size_full()
            .flex()
            .items_center()
            .gap(px(5.6))
            .px(px(3.2))
            .cursor_pointer()
            .text_color(item_name_color(&item.raw))
            .children(icon)
            .child(div().min_w_0().truncate().child(database_row_name(item)))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.hover_row(kind, index, *hovered, cx);
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.click_row(kind, index, event.modifiers(), cx);
                if event.click_count() == 2 && can_edit {
                    cx.emit(DatabaseEvent::Open(click_raw.clone()));
                }
            }))
            .on_aux_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if let Some(modifiers) =
                    crate::widgets::input::pointer::ctrl_click_modifiers(event, cx)
                {
                    this.click_row(kind, index, modifiers, cx);
                }
            }))
            .when(can_edit, |row| row.on_drag(drag, drag_ghost))
            .debug_selector({
                let name = format!("db-row-{}-{}", kind.noun(), database_row_name(item));
                move || name.clone()
            });
        Self::with_row_menu(row, kind, index, cx)
            .absolute()
            .top(px(y))
            .left_0()
            .right_0()
            .h(px(ROW_HEIGHT))
            .into_any_element()
    }

    fn row_icon(&self, key: Option<&str>, cx: &Context<Self>) -> Option<AnyElement> {
        let session = self.session.read(cx);
        let manifest = session
            .build_session()
            .assets()
            .game_asset_manifest(self.game)
            .ok()
            .flatten()?;
        let path = manifest.ui_icons.get(key?)?;
        Some(
            img(SharedString::from(asset_path(self.game, path)))
                .size(px(16.))
                .flex_none()
                .into_any_element(),
        )
    }

    pub(super) fn item_at(&self, kind: DatabaseKind, index: usize) -> Option<&CatalogItem> {
        match self.lists.get(&kind)? {
            ListState::Ready(items) => items.get(index),
            _ => None,
        }
    }

    fn hover_row(
        &mut self,
        kind: DatabaseKind,
        index: usize,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        let target = if hovered {
            self.hovered = Some((kind, index));
            self.item_at(kind, index).map(|item| {
                PreviewTarget::text(&item.raw).with_base(&item.base_name, &item.base_lines)
            })
        } else if self.hovered == Some((kind, index)) {
            self.hovered = None;
            None
        } else {
            return;
        };
        let raw = target.as_ref().map(|target| target.raw.clone());
        cx.emit(DatabaseEvent::Hover(raw));
        let session = self.session.clone();
        self.preview.set(
            target.as_ref(),
            &session,
            |this: &mut Self| &mut this.preview,
            cx,
        );
        cx.notify();
    }

    /// Keeps a focus target for each drawn row: a focused row shows its item like a hovered row.
    fn sync_row_focus(
        &mut self,
        shown: &[DatabaseKind],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows: Vec<(DatabaseKind, usize)> = shown
            .iter()
            .filter_map(|kind| self.pickers.get(kind))
            .flat_map(|picker| {
                drawn_rows(picker, window)
                    .filter_map(|at| picker.rows.get(at).map(|&index| (picker.kind, index)))
            })
            .collect();
        self.row_focus
            .sync(rows, window, cx, |this, &(kind, index), focused, _, cx| {
                this.hover_row(kind, index, focused, cx);
            });
    }

    fn click_row(
        &mut self,
        kind: DatabaseKind,
        index: usize,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.item_at(kind, index).cloned() else {
            return;
        };
        if let Some(picker) = self.pickers.get_mut(&kind) {
            picker.selected = Some(item.raw.clone());
        }
        let ctrl = (modifiers.control || modifiers.platform) && !modifiers.alt;
        if !ctrl || self.session.read(cx).build().is_none() {
            return;
        }
        // An item that no slot takes goes to the item pool.
        let target = self.equip_target(&item, modifiers.shift, cx);
        let raw = item.raw;
        self.session.update(cx, |session, cx| match target {
            Some(slot) => {
                session.run_edit(move |session| session.equip_custom_item(&slot, &raw), cx);
            }
            None => session.run_edit(move |session| session.add_item(&raw), cx),
        });
    }

    fn render_card(&self, picker: &Picker, window: &Window, cx: &gpui::App) -> Option<AnyElement> {
        let target = self.preview.target()?;
        let computed = self.preview.card().cloned();
        let build_session = self.session.read(cx).build_session();
        let manifest = build_session
            .assets()
            .game_asset_manifest(self.game)
            .ok()
            .flatten();
        let art = item_art_asset(
            build_session,
            self.game,
            target.art_source(computed.as_ref()),
        );
        let mut card = ItemCardView::new(target.raw.clone(), computed)
            .id("db-hover-card")
            .manifest(manifest)
            .item_art(art)
            .ranges(picker.kind == DatabaseKind::Unique)
            .database(true)
            .diffs(self.preview.diffs())
            .skills(self.preview.skills());
        if let Some((base_name, base_lines)) = &target.base {
            card = card.base(base_name.clone(), base_lines.clone());
        }
        Some(floating_card(picker.list_bounds.get(), card, window))
    }
}

impl Render for DatabaseBrowser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stacked = self.stacked(window);
        let shown = self.shown(window);
        self.set_shown(shown.clone(), cx);
        self.sync_row_focus(&shown, window, cx);
        let mut section = div().id("item-database").flex().flex_col().gap(px(8.));
        if !stacked {
            section = section.child(self.render_selector(cx));
        }
        for kind in shown {
            if stacked {
                self.ensure_list(kind, cx);
            }
            section = section.child(self.render_picker(kind, window, cx));
        }
        section
    }
}
