//! The price of a unique item on poe.ninja. Without a price, the card shows none.

use std::time::Duration;

use gpui::{App, Context, Div, SharedString, Stateful, Task, Window, div, prelude::*, px};
use pob_core::Game;
use pob_session::database::{EntryCard, EntryFilter};
use pob_session::poe_ninja::prices::DataUnique;
use pob_trade::Realm;
use rubigo::Theme;

use crate::assets::asset_path;
use crate::dialogs::trade::ninja::{Ninja, NinjaFound, NinjaPrices, PriceLeague, price_league};
use crate::dialogs::trade::site::TradeSite;
use crate::home::database::DatabasePage;
use crate::home::database::details::EntryView;
use crate::widgets::item_card::MAX_WIDTH;

/// How long an entry is open before the page asks for its price, so that the arrow keys do not ask
/// for each entry on their way.
const OPEN_TIME: Duration = Duration::from_millis(200);

/// The price of the item that shows.
pub(in crate::home::database) struct EntryPrice {
    item: DataUnique,
    shown: Ninja,
    /// The request. `None` while the league is not known.
    task: Option<Task<()>>,
}

/// Whether the variant `label` is the item before a patch. Each label of the game data with the
/// number of a patch is one, such as `Pre 3.19.0` and `3.19.0`.
fn is_older(label: &str) -> bool {
    label
        .split('.')
        .zip(label.split('.').skip(1))
        .any(|(before, after)| {
            before.ends_with(|last: char| last.is_ascii_digit())
                && after.starts_with(|first: char| first.is_ascii_digit())
        })
}

impl EntryView {
    /// The price, which shows below the card. It is a panel of the page, because it is not a part
    /// of the item, and it is below the card, so that the card does not move without a price.
    pub(in crate::home::database) fn render_price(
        &self,
        window: &Window,
        cx: &mut App,
    ) -> Option<Stateful<Div>> {
        let price = self.price.as_ref().map(|price| &price.shown);
        let price = price.filter(|price| !matches!(price, Ninja::Absent))?;
        let theme = Theme::get(cx);
        let row = div()
            .id("database-price")
            .debug_selector(|| "database-price".to_owned())
            .w(px(MAX_WIDTH))
            .gap(px(12.))
            .px(px(12.))
            .text_size(theme.text.small)
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.hairline)
            .rounded(theme.border.panel_radius);
        Some(price.render(row, window, cx))
    }

    /// The item for a price of `game`. An older version of an item has another price.
    fn priced_item(&self, game: Game) -> Option<DataUnique> {
        let EntryCard::Item(item) = &self.card else {
            return None;
        };
        let shows_older = item.variants.iter().any(|selector| {
            let mut options = selector.options.iter();
            options.any(|option| Some(option.id) == selector.selected && is_older(&option.label))
        });
        if !item.is_unique || shows_older {
            return None;
        }
        let entry = &self.row.entry;
        let item_type = entry.filters.iter().find_map(|filter| match filter {
            EntryFilter::Kind(item_type) => Some(item_type),
            _ => None,
        })?;
        DataUnique::new(game, item_type, (&entry.name, &item.base_name), &item.raw)
    }
}

impl DatabasePage {
    /// Loads the price of the item that shows, unless it shows or loads now.
    pub(in crate::home::database) fn load_price(&mut self, cx: &mut Context<Self>) {
        let game = self.shown.game;
        let has_prices = NinjaPrices::get(cx).is_some();
        let Some(view) = self.entry_mut() else {
            return;
        };
        let item = view.priced_item(game).filter(|_| has_prices);
        if view.price.as_ref().map(|price| &price.item) == item.as_ref() {
            return;
        }
        view.price = item.map(|item| EntryPrice {
            item,
            shown: Ninja::Loading,
            task: None,
        });
        if view.price.is_some() {
            TradeSite::refresh_leagues(Realm::of_game(game)[0], cx);
            self.ask_price(cx);
        }
    }

    /// Asks poe.ninja for the price that waits for its league, when the league is known.
    pub(in crate::home::database) fn ask_price(&mut self, cx: &mut Context<Self>) {
        let game = self.shown.game;
        let waiting = self.entry().and_then(|view| view.price.as_ref());
        let waiting = waiting
            .filter(|price| price.task.is_none() && matches!(price.shown, Ninja::Loading))
            .map(|price| price.item.clone());
        let (Some(item), Some(prices)) = (waiting, NinjaPrices::get(cx)) else {
            return;
        };
        let chosen = self.session.read(cx).build_session().price_league(game);
        let league = match price_league(game, chosen, cx) {
            PriceLeague::Loading => return,
            PriceLeague::Known(league) => league,
            PriceLeague::Unknown => {
                self.show_price(Ninja::Absent, cx);
                return;
            }
        };
        let task = cx.spawn(async move |this, cx| {
            // The source answers one request at a time, and a request that runs cannot stop.
            cx.background_executor().timer(OPEN_TIME).await;
            let request = this.read_with(cx, |this, cx| {
                this.session.read(cx).query(
                    move |session| {
                        // The card is complete without a price, so an error shows nothing.
                        let Ok(Some(price)) = prices.price(game, &league, &item.item()) else {
                            return Ok(None);
                        };
                        let art = session.currency_art(game, price.price.currency.id());
                        let art = art.map(|path| SharedString::from(asset_path(game, &path)));
                        Ok(Some(NinjaFound { price, art }))
                    },
                    cx,
                )
            });
            let Ok(request) = request else {
                return;
            };
            let found = request.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                this.show_price(found.map_or(Ninja::Absent, Ninja::Found), cx);
            });
        });
        if let Some(price) = self.entry_mut().and_then(|view| view.price.as_mut()) {
            price.task = Some(task);
        }
    }

    fn show_price(&mut self, shown: Ninja, cx: &mut Context<Self>) {
        if let Some(price) = self.entry_mut().and_then(|view| view.price.as_mut()) {
            price.shown = shown;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_older;

    #[test]
    fn a_version_before_a_patch_is_older() {
        for label in [
            "Pre 3.19.0",
            "Skill Reservation (Pre 3.16.0)",
            "Fire Pre 3.0.0",
        ] {
            assert!(is_older(label), "{label}");
        }
        for label in [
            "Current",
            "Buff Effect (Current)",
            "Precise Aim",
            "Legacy of Gold",
        ] {
            assert!(!is_older(label), "{label}");
        }
    }
}
