//! The view of a price check.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Render, Role,
    SharedString, Stateful, Styled, Window, div, prelude::*, px, relative,
};
use jiff::Timestamp;
use pob_session::views::items::clipboard::game_item::GameItemRarity;
use rubigo::{Button, FocusableRow, Icon, IconName, Scrollbar, Theme, scroll_y};

use super::search::Found;
use super::text::Column;
use super::{Exchange, Listings, Ninja, PriceClosed, PricePopup, text};
use crate::assets::asset_path;
use crate::assets::item_art::render_item_art_thumb;
use crate::widgets::colors;

/// The space on the left and the right side of each part. The scrollbar is in the right one.
const SIDE: f32 = 16.;
/// The space on the left and the right side of a row of prices.
const CELL_SIDE: f32 = 8.;
/// The widths of a number and of the age of a listing.
const NUMBER_WIDTH: f32 = 64.;
const AGE_WIDTH: f32 = 80.;
/// The height of a price.
const ROW_HEIGHT: f32 = 24.;
/// The height of a price that is the answer by itself.
const MAIN_HEIGHT: f32 = 44.;
/// The number of rows that show while the listings load: as many as a search fetches.
const LOADING_ROWS: usize = 10;
/// The title of the prices of the exchange.
const EXCHANGE: &str = "In-game exchange";

/// The color of the name of an item.
fn name_color(rarity: GameItemRarity, cx: &App) -> Hsla {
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
enum PriceSize {
    Row,
    Main,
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
            .child(popup.check.name.clone());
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
    fn price(
        &self,
        (amount, currency): (f64, &str),
        size: PriceSize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let game = self.item.check.game;
        let is_main = size == PriceSize::Main;
        let art = self.item.sessions.currency_art(game, currency);
        let art = art.map(|path| SharedString::from(asset_path(game, &path)));
        let art_size = if is_main { 30. } else { 20. };
        let art = art.and_then(|path| render_item_art_thumb(&path, art_size, window, cx));
        let text = &Theme::get(cx).text;
        let number = div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(text::amount(amount));
        let number = if is_main {
            number
                .font_family(text.heading_family.clone())
                .text_size(px(22.))
        } else {
            number.min_w(px(38.)).text_right().text_size(text.compact)
        };
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(number)
            .children(art)
            .child(muted(currency.to_owned(), cx))
    }

    /// The table of the prices, with `rows` below its titles. `columns` has the titles between the
    /// price and the age.
    fn table(columns: &[Column], rows: impl IntoIterator<Item = Div>, cx: &App) -> Div {
        let theme = Theme::get(cx);
        let titles = div()
            .flex()
            .px(px(CELL_SIDE))
            .pb(px(2.))
            .border_b(theme.border.width)
            .border_color(theme.colors.border_strong)
            .child(muted("Price", cx).flex_1())
            .children(
                columns
                    .iter()
                    .map(|(title, ..)| muted(*title, cx).w(px(NUMBER_WIDTH)).text_right()),
            )
            .child(muted("Listed", cx).w(px(AGE_WIDTH)).text_right());
        let stripe = theme.colors.background;
        let rows = rows.into_iter().enumerate();
        section()
            .pt(px(0.))
            .child(titles)
            .children(rows.map(|(index, row)| row.when(index % 2 == 1, |row| row.bg(stripe))))
    }

    fn found(&self, found: &Found, window: &Window, cx: &mut Context<Self>) -> Div {
        let now = Timestamp::now();
        let priced: Vec<_> = found
            .listings
            .iter()
            .filter_map(|listing| Some((listing.price.as_ref()?, listing)))
            .collect();
        // A column without a number tells nothing.
        let columns: Vec<Column> = text::columns(self.item.check.kind)
            .iter()
            .filter(|(_, number, _)| {
                priced
                    .iter()
                    .any(|(_, listing)| number(&listing.numbers).is_some())
            })
            .copied()
            .collect();
        let rows: Vec<Div> = priced
            .iter()
            .enumerate()
            .map(|(index, (price, listing))| {
                let price = (price.amount, price.currency.as_str());
                let age = listing.listed_at.as_ref();
                let age = age.and_then(|at| text::age(at, now)).unwrap_or_default();
                let numbers = columns.iter().map(|(title, number, unit)| {
                    let text = number(&listing.numbers).map(|number| format!("{number}{unit}"));
                    muted(text.unwrap_or_default(), cx)
                        .debug_selector(move || format!("price-listing-{index}-{title}"))
                        .w(px(NUMBER_WIDTH))
                        .text_right()
                });
                let numbers: Vec<Div> = numbers.collect();
                div()
                    .debug_selector(move || format!("price-listing-{index}"))
                    .flex()
                    .items_center()
                    .px(px(CELL_SIDE))
                    .h(px(ROW_HEIGHT))
                    .child(self.price(price, PriceSize::Row, window, cx).flex_1())
                    .children(numbers)
                    .child(muted(age, cx).w(px(AGE_WIDTH)).text_right())
            })
            .collect();
        Self::table(&columns, rows, cx)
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
            .debug_selector(|| "price-ninja".to_owned())
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(MAIN_HEIGHT));
        let source = muted("poe.ninja", cx);
        let found = match self.ninja.as_ref()? {
            Ninja::Loading => {
                let text = muted("Loading…", cx);
                let text = text.debug_selector(|| "price-ninja-loading".to_owned());
                return Some(row.child(text).child(source));
            }
            Ninja::Absent => {
                return Some(row.child(muted("No price available", cx)).child(source));
            }
            Ninja::Found(found) => found,
        };
        let price = (found.price.amount, found.price.currency.id());
        let label = format!(
            "{} {} on poe.ninja, opens its page",
            text::amount(price.0),
            price.1
        );
        let price = self.price(price, PriceSize::Main, window, cx);
        let change = found.change.and_then(text::change);
        let page = found.page.clone();
        let theme = Theme::get(cx);
        let icon = Icon::new(IconName::ExternalLink).size(px(12.));
        let source = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(source)
            .child(icon.color(theme.colors.text_muted));
        Some(
            row.role(Role::Link)
                .aria_label(label)
                .focusable_row(theme)
                .cursor_pointer()
                .hover(|row| row.bg(theme.colors.raised))
                .on_click(move |_, _, cx| cx.open_url(&page))
                .child(price)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .children(change)
                        .child(source),
                ),
        )
    }

    fn listings(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        Some(match self.listings.as_ref()? {
            Listings::Searching => Self::table(&[], bars(LOADING_ROWS, ROW_HEIGHT, cx), cx),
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
