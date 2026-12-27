//! The view of a price check.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Render, Role,
    SharedString, Stateful, Styled, Window, div, prelude::*, px, relative,
};
use jiff::Timestamp;
use pob_session::views::items::clipboard::game_item::GameItemRarity;
use rubigo::{Button, Checkbox, Icon, IconName, NumberField, Scrollbar, Theme, scroll_y};

use super::search::Found;
use super::{Exchange, Listings, Ninja, PriceClosed, PricePopup, text};
use crate::assets::asset_path;
use crate::assets::item_art::render_item_art_thumb;
use crate::widgets::colors;

/// The space on the left and the right side of each part. The scrollbar is in the right one.
const SIDE: f32 = 16.;
/// The height of a price.
const ROW_HEIGHT: f32 = 24.;
/// The smallest height of a filter.
const FILTER_HEIGHT: f32 = 28.;
/// The width of the field of a value.
const FIELD_WIDTH: f32 = 56.;
/// The number of rows that show while the listings load.
const LOADING_ROWS: usize = 5;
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

/// A part of the popup, with a line above it.
pub(super) fn section(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_none()
        .flex_col()
        .px(px(SIDE))
        .py(px(8.))
        .border_t(theme.border.width)
        .border_color(theme.colors.hairline)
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
    section(cx)
        .py(px(12.))
        .gap(px(2.))
        .child(heading(title, None, cx))
        .child(div().text_color(color).child(text.into()))
}

/// A warning in a box.
fn warning(title: &'static str, text: impl Into<SharedString>, cx: &App) -> Div {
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
fn searching(title: &'static str, count: usize, cx: &App) -> Div {
    let color = Theme::get(cx).colors.raised;
    let bar = |width: f32| div().w(px(width)).h(px(12.)).rounded(px(6.)).bg(color);
    section(cx)
        .child(heading(title, None, cx))
        .children((0..count).map(|_| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(ROW_HEIGHT))
                .child(bar(110.))
                .child(bar(56.))
        }))
}

impl PricePopup {
    fn header(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let popup = &self.item;
        let art = self.icon.as_ref();
        let art = art.and_then(|path| render_item_art_thumb(path, 32., window, cx));
        let color = name_color(popup.item.rarity, cx);
        let subtitle = text::subtitle(&popup.item, &popup.check);
        let theme = Theme::get(cx);
        let icon = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(36.))
            .border(theme.border.width)
            .border_color(theme.colors.border_strong)
            .rounded(theme.border.radius)
            .bg(theme.colors.background)
            .children(art);
        let name = div()
            .text_size(theme.text.size)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(popup.check.name.clone());
        div()
            .flex()
            .items_center()
            .flex_none()
            .gap(px(10.))
            .px(px(SIDE))
            .py(px(8.))
            .child(icon)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(name)
                    .child(muted(subtitle, cx)),
            )
            .child(
                Button::new("price-close", "Close")
                    .icon_only(IconName::X)
                    .compact()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PriceClosed))),
            )
    }

    fn filter_row(&self, index: usize, cx: &Context<Self>) -> Div {
        let filter = &self.item.check.filters[index];
        let fields = &self.fields[index];
        let colors = &Theme::get(cx).colors;
        let color = if filter.on {
            colors.text
        } else {
            colors.text_muted
        };
        let field = |label: &'static str, field: &gpui::Entity<NumberField>| {
            muted(label, cx)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .child(div().w(px(FIELD_WIDTH)).child(field.clone()))
        };
        let check = Checkbox::new(("price-filter", index), filter.text.clone(), filter.on)
            .text_size(Theme::get(cx).text.small)
            .text_color(color)
            .on_change(cx.listener(move |popup, on, _, cx| popup.switch_filter(index, *on, cx)));
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(FILTER_HEIGHT))
            .child(
                div()
                    .debug_selector(move || format!("price-filter-{index}"))
                    .flex_1()
                    .min_w_0()
                    .child(check),
            )
            .children(
                fields.min.as_ref().map(|min| {
                    field("min", min).debug_selector(move || format!("price-min-{index}"))
                }),
            )
            .children(
                fields.max.as_ref().map(|max| {
                    field("max", max).debug_selector(move || format!("price-max-{index}"))
                }),
            )
    }

    /// The mod lines that the search leaves out.
    fn unknown(&self, cx: &App) -> Option<Div> {
        let (title, text) = text::unknown_mods(&self.item.check.unknown)?;
        let warning = warning(title, text, cx).mt(px(4.));
        Some(warning.debug_selector(|| "price-unknown".to_owned()))
    }

    fn filters(&self, cx: &Context<Self>) -> Div {
        let button = Button::new("price-search", "Search again")
            .icon(IconName::Search)
            .compact();
        let button = if self.can_search() {
            button.primary()
        } else {
            button.disabled(true)
        };
        let button = button
            .w_full()
            .on_click(cx.listener(|popup, _, _, cx| popup.search_again(cx)));
        section(cx)
            .children((0..self.fields.len()).map(|index| self.filter_row(index, cx)))
            .children(self.unknown(cx))
            .child(div().pt(px(6.)).child(button))
    }

    /// A price of `amount` items of `currency`, a short trade ID.
    fn price(&self, amount: f64, currency: &str, window: &Window, cx: &mut Context<Self>) -> Div {
        let game = self.item.check.game;
        let art = self.item.sessions.currency_art(game, currency);
        let art = art.map(|path| SharedString::from(asset_path(game, &path)));
        let art = art.and_then(|path| render_item_art_thumb(&path, 20., window, cx));
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .min_w(px(38.))
                    .text_right()
                    .text_size(Theme::get(cx).text.compact)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text::amount(amount)),
            )
            .children(art)
            .child(muted(currency.to_owned(), cx))
    }

    fn found(&self, found: &Found, window: &Window, cx: &mut Context<Self>) -> Div {
        let now = Timestamp::now();
        let priced = found.listings.iter().filter_map(|listing| {
            let age = listing.listed_at.as_ref();
            Some((
                listing.price.as_ref()?,
                age.and_then(|at| text::age(at, now)),
            ))
        });
        let rows: Vec<Div> = priced
            .enumerate()
            .map(|(index, (price, age))| {
                div()
                    .debug_selector(move || format!("price-listing-{index}"))
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(ROW_HEIGHT))
                    .child(self.price(price.amount, &price.currency, window, cx))
                    .children(age.map(|age| muted(age, cx)))
            })
            .collect();
        let count = text::found(found.total);
        section(cx)
            .child(heading("Cheapest instant buyouts", Some(count), cx))
            .children(rows)
    }

    /// The prices of the exchange for one item and for the stack.
    fn exchange(&self, exchange: &Exchange, window: &Window, cx: &mut Context<Self>) -> Div {
        let item = &self.item.item;
        let stack = item.facts.stack_size.filter(|count| *count > 1);
        let price = match exchange {
            Exchange::Loading => {
                let count = if stack.is_some() { 2 } else { 1 };
                return searching(EXCHANGE, count, cx);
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
                div()
                    .debug_selector(move || format!("price-exchange-{count}"))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(ROW_HEIGHT))
                    .child(muted(label, cx).min_w(px(64.)))
                    .child(self.price(price.amount, price.currency.id(), window, cx))
            })
            .collect();
        let hour = "average, last hour".to_owned();
        section(cx)
            .child(heading(EXCHANGE, Some(hour), cx))
            .children(rows)
    }

    /// The price of poe.ninja, which opens its page.
    fn ninja(&self, window: &Window, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let row = section(cx)
            .id("price-ninja")
            .debug_selector(|| "price-ninja".to_owned())
            .flex_row()
            .items_center()
            .gap(px(6.))
            .h(px(32.))
            .py(px(0.))
            .child(muted("poe.ninja", cx).min_w(px(72.)));
        let found = match self.ninja.as_ref()? {
            Ninja::Loading => {
                let text = muted("Loading…", cx);
                return Some(row.child(text.debug_selector(|| "price-ninja-loading".to_owned())));
            }
            Ninja::Absent => return Some(row.child(muted("No price available", cx))),
            Ninja::Found(found) => found,
        };
        let (amount, currency) = (found.price.amount, found.price.currency.id());
        let price = self.price(amount, currency, window, cx);
        let change = found.change.and_then(text::change);
        let page = found.page.clone();
        let theme = Theme::get(cx);
        let icon = Icon::new(IconName::ExternalLink).size(px(14.));
        Some(
            row.role(Role::Link)
                .aria_label("Open poe.ninja")
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .hover(|row| row.bg(theme.colors.raised))
                .on_click(move |_, _, cx| cx.open_url(&page))
                .child(price)
                .child(div().flex_1())
                .children(change.map(|change| muted(change, cx)))
                .child(icon.color(theme.colors.text_muted)),
        )
    }

    fn listings(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        Some(match self.listings.as_ref()? {
            Listings::Searching => searching("Searching…", LOADING_ROWS, cx),
            Listings::Waiting(seconds) => {
                let (title, text) = text::wait(*seconds);
                message(title, text, cx)
            }
            Listings::Found(found) if found.total == 0 => message(
                "Nothing matches",
                "Turn off a mod or lower a value, then search again.",
                cx,
            ),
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

    fn footer(&self, cx: &Context<Self>) -> Div {
        let league = muted(self.league.clone().unwrap_or_default(), cx);
        section(cx)
            .debug_selector(|| "price-footer".to_owned())
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(league.min_w_0())
            .children(self.exchange.is_none().then(|| {
                Button::new("price-trade-site", "Open on trade site")
                    .icon(IconName::ExternalLink)
                    .compact()
                    .disabled(self.league.is_none())
                    .on_click(cx.listener(|popup, _, _, cx| popup.open_trade_site(cx)))
            }))
    }
}

impl PricePopup {
    /// The parts between the header and the footer.
    fn body(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.item.check.unidentified {
            let text = "Its price depends on the mods.";
            return vec![message("Identify this item first", text, cx).into_any_element()];
        }
        if let Some(exchange) = &self.exchange {
            return vec![self.exchange(exchange, window, cx).into_any_element()];
        }
        let ninja = self.ninja(window, cx).map(IntoElement::into_any_element);
        let filters = self.filters(cx).into_any_element();
        let listings = self.listings(window, cx).map(IntoElement::into_any_element);
        let build = self.build_effect(cx).map(IntoElement::into_any_element);
        ninja
            .into_iter()
            .chain([filters])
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
            section(cx).child(warning.debug_selector(|| "price-new-item".to_owned()))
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
            .child(self.header(window, cx))
            .child(div().relative().flex_1().min_h_0().child(parts).child(bar))
            .children((!self.item.check.unidentified).then(|| self.footer(cx)))
    }
}
