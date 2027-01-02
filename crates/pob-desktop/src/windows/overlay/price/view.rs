//! The view of a price check.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Render, Role,
    SharedString, Stateful, Styled, Window, div, prelude::*, px, relative,
};
use pob_core::Game;
use pob_session::Sessions;
use pob_session::views::items::clipboard::game_item::GameItemRarity;
use rubigo::{Button, FocusableRow, Icon, IconName, Scrollbar, Theme, scroll_y};

use super::listings::loading_table;
use super::{Exchange, Listings, OpenEntry, PriceClosed, PricePopup, PricedItem, text};
use crate::assets::asset_path;
use crate::assets::item_art::render_item_art_thumb;
use crate::dialogs::trade::ninja::row::{amount, large_price};
use crate::widgets::colors;

/// The space on the left and the right side of each part. The scrollbar is in the right one.
const SIDE: f32 = 16.;
/// The space on the left and the right side of a row of prices.
pub(super) const CELL_SIDE: f32 = 8.;
/// The height of a price.
pub(super) const ROW_HEIGHT: f32 = 24.;
/// The height of a price that is the answer by itself.
const MAIN_HEIGHT: f32 = 44.;
/// The number of rows that show while the listings load: as many as a search fetches.
const LOADING_ROWS: usize = 10;
/// The title of the prices of the exchange.
const EXCHANGE: &str = "In-game exchange";

/// The color of the name of an item.
pub(super) fn name_color(rarity: GameItemRarity, cx: &App) -> Hsla {
    let tone = match rarity {
        GameItemRarity::Normal => None,
        GameItemRarity::Magic => Some("magic"),
        GameItemRarity::Rare => Some("rare"),
        GameItemRarity::Unique => Some("unique"),
        GameItemRarity::Gem => Some("gem"),
        GameItemRarity::Other => Some("currency"),
    };
    colors::tone_color(tone, Theme::get(cx).colors.text)
}

/// How large a price is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PriceSize {
    /// A row of a narrow list, without the name of the currency.
    Short,
    Row,
    Main,
}

/// A price of `amount` items of `currency`, a short trade ID.
pub(super) fn price(
    sessions: &Sessions,
    game: Game,
    price: (f64, &str),
    size: PriceSize,
    window: &Window,
    cx: &mut App,
) -> Div {
    let art = sessions.currency_art(game, price.1);
    let art = art.map(|path| SharedString::from(asset_path(game, &path)));
    if size == PriceSize::Main {
        return large_price(price, art.as_ref(), window, cx);
    }
    let art = art.and_then(|path| render_item_art_thumb(&path, 20., window, cx));
    // A price without the art needs the name.
    let name = (size != PriceSize::Short || art.is_none()).then(|| price.1.to_owned());
    let number = div()
        .font_weight(FontWeight::SEMIBOLD)
        .min_w(px(38.))
        .text_right()
        .text_size(Theme::get(cx).text.compact)
        .child(amount(price.0));
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(number)
        .children(art)
        .children(name.map(|name| muted(name, cx)))
}

/// `name` as a link to the entry of its item in the Database.
pub(super) fn entry_link(name: Div, id: String, label: &str, cx: &App) -> Stateful<Div> {
    name.id(SharedString::from(id.clone()))
        .debug_selector(move || id)
        .role(Role::Link)
        .aria_label(format!("{label}, open in Database"))
        .focusable_row(Theme::get(cx))
        .cursor_pointer()
        .hover(gpui::Styled::underline)
}

/// A part of the popup.
pub(super) fn section() -> Div {
    div().flex().flex_none().flex_col().px(px(SIDE)).py(px(4.))
}

/// The title of a part, with a short text on the right side.
pub(super) fn heading(title: &'static str, right: Option<String>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_baseline()
        .justify_between()
        .child(
            div()
                .font_family(theme.text.heading_family.clone())
                .text_size(theme.text.compact)
                .font_weight(theme.text.section_weight)
                .child(title),
        )
        .children(right.map(|text| muted(text, cx)))
}

pub(super) fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .child(text.into())
}

/// A message in the place of the listings.
fn message(title: &'static str, text: impl Into<SharedString>, cx: &App) -> Div {
    let color = Theme::get(cx).colors.text_muted;
    section()
        .py(px(12.))
        .gap(px(2.))
        .child(heading(title, None, cx))
        .child(div().text_color(color).child(text.into()))
}

/// A warning in a box.
pub(super) fn warning(title: &'static str, text: impl Into<SharedString>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let icon = Icon::new(IconName::TriangleAlert).size(px(16.));
    div()
        .flex()
        .gap(px(8.))
        .p(px(8.))
        .rounded(theme.border.radius)
        .bg(theme.colors.background)
        .child(icon.color(colors::warn()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_color(colors::warn()).child(title))
                .child(muted(text, cx)),
        )
}

/// The bars of `count` prices that did not come yet.
fn bars(count: usize, height: f32, cx: &App) -> impl Iterator<Item = Div> + use<> {
    let color = Theme::get(cx).colors.raised;
    let bar = move |width: f32| div().w(px(width)).h(px(12.)).rounded(px(6.)).bg(color);
    (0..count).map(move |_| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(CELL_SIDE))
            .h(px(height))
            .child(bar(110.))
            .child(bar(56.))
    })
}

impl PricePopup {
    /// The league and the button that closes the popup.
    fn title_bar(&self, cx: &Context<Self>) -> Div {
        let league = self.league.clone().unwrap_or_default();
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(32.))
            .pl(px(SIDE))
            .pr(px(4.))
            .bg(Theme::get(cx).colors.background)
            .child(muted(league, cx).min_w_0().truncate())
            .child(
                Button::new("price-close", "Close")
                    .icon_only(IconName::X)
                    .compact()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PriceClosed))),
            )
    }

    fn header(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let popup = &self.item;
        let art = self.icon.as_ref();
        let art = art.and_then(|path| render_item_art_thumb(path, 36., window, cx));
        let color = name_color(popup.item.rarity, cx);
        let subtitle = text::subtitle(&popup.item);
        let theme = Theme::get(cx);
        let art = art.map(|art| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(36.))
                .child(art)
        });
        let name = div()
            .text_size(theme.text.size)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(popup.shown.check.name.clone());
        let name = match popup.entry.clone() {
            Some(entry) => {
                let open = OpenEntry(popup.game(), entry);
                let id = "price-open-entry".to_owned();
                entry_link(name.self_start(), id, &popup.shown.check.name, cx)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(open.clone())))
                    .into_any_element()
            }
            None => name.into_any_element(),
        };
        section().pt(px(12.)).child(
            div()
                .debug_selector(|| "price-header".to_owned())
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(CELL_SIDE))
                .py(px(6.))
                .rounded(theme.border.radius)
                .bg(theme.colors.background)
                .children(art)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(name)
                        .child(muted(subtitle, cx)),
                ),
        )
    }

    /// The row above the listings: the search or its number of items, and the trade site.
    fn actions(&self, cx: &Context<Self>) -> Div {
        let state = if self.can_search() {
            Button::new("price-search", "Search")
                .icon(IconName::Search)
                .compact()
                .primary()
                .on_click(cx.listener(|popup, _, _, cx| popup.search_again(cx)))
                .into_any_element()
        } else {
            let text = match &self.listings {
                Some(Listings::Found(found)) => text::found(found.total),
                Some(Listings::Waiting(_)) => "Waiting…".to_owned(),
                _ => "Searching…".to_owned(),
            };
            muted(text, cx).pl(px(CELL_SIDE)).into_any_element()
        };
        section()
            .debug_selector(|| "price-actions".to_owned())
            .flex_row()
            .items_center()
            .justify_between()
            .min_h(px(40.))
            .child(state)
            .child(
                Button::new("price-trade-site", "Trade")
                    .icon(IconName::ExternalLink)
                    .compact()
                    .aria_label("Open on trade site")
                    .tooltip("Open on trade site")
                    .disabled(self.league.is_none())
                    .on_click(cx.listener(|popup, _, _, cx| popup.open_trade_site(cx))),
            )
    }

    /// A price of `amount` items of `currency`, a short trade ID.
    pub(super) fn price(
        &self,
        price: (f64, &str),
        size: PriceSize,
        window: &Window,
        cx: &mut App,
    ) -> Div {
        let PricedItem {
            sessions, shown, ..
        } = &self.item;
        self::price(sessions, shown.check.game, price, size, window, cx)
    }

    /// The prices of the exchange for one item and for the stack.
    fn exchange(&self, exchange: &Exchange, window: &Window, cx: &mut Context<Self>) -> Div {
        let item = &self.item.item;
        let stack = item.facts.stack_size.filter(|count| *count > 1);
        let price = match exchange {
            Exchange::Loading => {
                let count = if stack.is_some() { 2 } else { 1 };
                return section().child(heading(EXCHANGE, None, cx)).children(bars(
                    count,
                    MAIN_HEIGHT,
                    cx,
                ));
            }
            Exchange::Failed => {
                let text = "Check your connection, or try again in a few minutes.";
                let button = Button::new("price-retry", "Try again")
                    .on_click(cx.listener(|popup, _, _, cx| popup.search_again(cx)));
                return message("Couldn't get the exchange price", text, cx)
                    .child(div().flex().pt(px(8.)).child(button));
            }
            Exchange::Found(price) => price,
        };
        let stack = stack.map(|count| (count, price.stack));
        let rows: Vec<Div> = std::iter::once((1, price.one))
            .chain(stack)
            .map(|(count, price)| {
                let label = text::count(count, &item.base_type);
                let price = (price.amount, price.currency.id());
                div()
                    .debug_selector(move || format!("price-exchange-{count}"))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .justify_between()
                    .px(px(CELL_SIDE))
                    .h(px(MAIN_HEIGHT))
                    .child(muted(label, cx))
                    .child(self.price(price, PriceSize::Main, window, cx))
            })
            .collect();
        let hour = "average, last hour".to_owned();
        section()
            .child(heading(EXCHANGE, Some(hour), cx))
            .children(rows)
    }

    /// The price of poe.ninja, which opens its page.
    fn ninja(&self, window: &Window, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let row = section()
            .id("price-ninja")
            .debug_selector(|| "price-ninja".to_owned());
        Some(self.ninja.as_ref()?.render(row, window, cx))
    }

    fn listings(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        Some(match self.listings.as_ref()? {
            Listings::Searching => loading_table(bars(LOADING_ROWS, ROW_HEIGHT, cx), cx),
            Listings::Waiting(seconds) => {
                let (title, text) = text::wait(*seconds);
                message(title, text, cx)
            }
            Listings::Found(found) if found.total == 0 => {
                let (title, text) = text::nothing_found(found.has_filters);
                message(title, text, cx).debug_selector(|| title.to_owned())
            }
            Listings::Found(found) if found.listings.iter().all(|item| item.price.is_none()) => {
                message(
                    "Couldn't read the prices",
                    "Open the search on the trade site to see them.",
                    cx,
                )
            }
            Listings::Found(found) => self.found(found, window, cx),
            Listings::Failed(failure) => {
                let (title, text) = text::failure(failure);
                message(title, text, cx)
            }
        })
    }
}

impl PricePopup {
    /// The parts below the name of the item.
    fn body(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !self.item.uniques.is_empty() {
            return vec![self.uniques(window, cx).into_any_element()];
        }
        if let Some(exchange) = &self.exchange {
            return vec![self.exchange(exchange, window, cx).into_any_element()];
        }
        let ninja = self.ninja(window, cx).map(IntoElement::into_any_element);
        let filters = self.filters(window, cx).into_any_element();
        let listings = self.listings(window, cx).map(IntoElement::into_any_element);
        let build = self.build_effect(cx).map(IntoElement::into_any_element);
        ninja
            .into_iter()
            .chain([filters, self.actions(cx).into_any_element()])
            .chain(listings)
            .chain(build)
            .collect()
    }
}

impl Render for PricePopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_new = self.item.is_new.then(|| {
            let (title, text) = text::NEW_ITEM;
            let warning = warning(title, text, cx);
            section().child(warning.debug_selector(|| "price-new-item".to_owned()))
        });
        let body = self.body(window, cx);
        let parts = scroll_y("price-parts", &self.scroll, cx)
            .size_full()
            .border_0()
            .children(is_new)
            .children(body);
        let bar = Scrollbar::vertical("price-scrollbar", &self.scroll).overlay();
        div()
            .flex()
            .flex_col()
            .size_full()
            .text_size(Theme::get(cx).text.small)
            .line_height(relative(1.3))
            .child(self.title_bar(cx))
            .child(self.header(window, cx))
            .child(div().relative().flex_1().min_h_0().child(parts).child(bar))
    }
}
