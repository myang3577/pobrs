//! The choice of the unique item that an unidentified item is. The game shows only its base.

use gpui::{Context, Div, Role, SharedString, Window, div, prelude::*, px};
use pob_core::Game;
use pob_session::Sessions;
use pob_session::views::items::clipboard::game_item::GameItem;
use rubigo::{FocusableRow, Theme};

use super::view::{heading, muted, section};
use super::{PricePopup, PricedItem};
use crate::assets::asset_path;
use crate::assets::item_art::render_item_art_thumb;
use crate::widgets::colors;

/// The height of a unique item in the list.
const CHOICE_HEIGHT: f32 = 40.;
/// The size of the art of a unique item.
const ART_SIZE: f32 = 32.;

/// A unique item that the user can choose.
#[derive(Clone)]
pub(super) struct UniqueChoice {
    name: String,
    icon: Option<SharedString>,
}

/// The unique items that `item` can be. An item that can be only one of them gets its name, and
/// has no choice.
pub(super) fn find(
    sessions: &Sessions,
    game: Game,
    item: GameItem,
) -> (GameItem, Vec<UniqueChoice>) {
    let mut names = sessions.possible_uniques(game, &item);
    if names.len() == 1 {
        let name = names.remove(0);
        return (item.with_unique_name(name), Vec::new());
    }
    let choices = names.into_iter().map(|name| {
        let unique = item.clone().with_unique_name(name.clone());
        let icon = sessions.game_item_art(game, &unique);
        let icon = icon.map(|path| asset_path(game, &path).into());
        UniqueChoice { name, icon }
    });
    let choices = choices.collect();
    (item, choices)
}

impl PricePopup {
    /// The list of the unique items that the item can be.
    pub(super) fn uniques(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let choices = self.item.uniques.iter().enumerate();
        let choices: Vec<_> = choices
            .map(|(index, choice)| {
                let icon = choice.icon.as_ref();
                let art = icon.and_then(|path| render_item_art_thumb(path, ART_SIZE, window, cx));
                let theme = Theme::get(cx);
                div()
                    .id(("price-unique", index))
                    .debug_selector(move || format!("price-unique-{index}"))
                    .role(Role::Button)
                    .aria_label(choice.name.clone())
                    .focusable_row(theme)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .min_h(px(CHOICE_HEIGHT))
                    .px(px(8.))
                    .cursor_pointer()
                    .hover(|row| row.bg(theme.colors.raised))
                    .on_click(cx.listener(move |popup, _, window, cx| {
                        popup.choose_unique(index, window, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(ART_SIZE))
                            .children(art),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(colors::tone_color(Some("unique"), theme.colors.text))
                            .child(choice.name.clone()),
                    )
            })
            .collect();
        section()
            .child(heading("Which unique is it?", None, cx))
            .child(muted("Choose one to see its price.", cx).pb(px(4.)))
            .children(choices)
    }

    /// Checks the price of the item as the unique item `index` of the list.
    fn choose_unique(&mut self, index: usize, window: &Window, cx: &Context<Self>) {
        let PricedItem {
            sessions,
            ninja,
            item,
            shown,
            uniques,
            ..
        } = self.item.clone();
        let Some(choice) = uniques.into_iter().nth(index) else {
            return;
        };
        let game = shown.check.game;
        let item = item.with_unique_name(choice.name);
        let priced =
            cx.background_spawn(async move { PricedItem::new(sessions, ninja, game, item) });
        self.unique_task = Some(cx.spawn_in(window, async move |popup, cx| {
            if let Some(priced) = priced.await {
                let _ = popup.update_in(cx, |popup, window, cx| {
                    *popup = Self::new(priced, window, cx);
                    cx.notify();
                });
            }
        }));
    }
}
