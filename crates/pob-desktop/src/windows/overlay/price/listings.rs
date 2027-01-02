//! The table of the listings. The listings of one seller with the same price are one row, so that
//! one player with many items does not look like many sellers.

use gpui::{App, Context, Div, ParentElement, Styled, Window, div, prelude::*, px};
use jiff::Timestamp;
use pob_session::import::trade::price_check::PriceItemKind;
use pob_trade::{ListingNumbers, TradeListing, TradePrice};
use rubigo::Theme;

use super::search::Found;
use super::view::{CELL_SIDE, PriceSize, ROW_HEIGHT, muted, section};
use super::{PricePopup, text};

/// The widths of a number and of the age of a listing.
const NUMBER_WIDTH: f32 = 64.;
const AGE_WIDTH: f32 = 80.;

/// A column of the listings with a number of the items.
#[derive(Clone, Copy)]
struct Column {
    title: &'static str,
    number: fn(&ListingNumbers) -> Option<u64>,
    unit: &'static str,
}

const fn column(title: &'static str, number: fn(&ListingNumbers) -> Option<u64>) -> Column {
    Column {
        title,
        number,
        unit: "",
    }
}

const ITEM_LEVEL: Column = column("Item level", |numbers| numbers.item_level);
const GEM_LEVEL: Column = column("Level", |numbers| numbers.gem_level);
/// The trade site does not give the quality of a gem that has none.
const QUALITY: Column = Column {
    unit: "%",
    ..column("Quality", |numbers| {
        numbers.quality.or(numbers.gem_level.map(|_| 0))
    })
};
const STACK: Column = column("Stack", |numbers| numbers.stack_size);

/// The columns that tell the listings of an item of `kind` apart.
const fn columns(kind: PriceItemKind) -> &'static [Column] {
    match kind {
        PriceItemKind::Gem => &[GEM_LEVEL, QUALITY],
        PriceItemKind::Gear | PriceItemKind::Base => &[ITEM_LEVEL],
        PriceItemKind::Named => &[ITEM_LEVEL, STACK],
        PriceItemKind::Unique
        | PriceItemKind::Map
        | PriceItemKind::MapBase
        | PriceItemKind::Area
        | PriceItemKind::Beast
        | PriceItemKind::Viscera => &[],
    }
}

/// The listings of one seller with the same price.
struct Offer<'a> {
    price: &'a TradePrice,
    first: &'a TradeListing,
    more: Vec<&'a TradeListing>,
}

impl<'a> Offer<'a> {
    fn listings(&self) -> impl Iterator<Item = &'a TradeListing> {
        std::iter::once(self.first).chain(self.more.iter().copied())
    }

    fn has(&self, listing: &TradeListing, price: &TradePrice) -> bool {
        !listing.seller.is_empty()
            && self.first.seller == listing.seller
            && self.price.currency == price.currency
            && self.price.amount.total_cmp(&price.amount).is_eq()
    }

    /// How many listings the offer has, such as `×4`. `None` for one listing.
    fn count(&self) -> Option<String> {
        (!self.more.is_empty()).then(|| format!("×{}", self.more.len() + 1))
    }

    /// The time of the newest listing.
    fn listed_at(&self) -> Option<&'a str> {
        self.listings()
            .filter_map(|listing| listing.listed_at.as_deref())
            .max()
    }

    /// The number of `column`, or its lowest and its highest number, such as `81–84`.
    fn number(&self, column: Column) -> Option<String> {
        let numbers = || {
            self.listings()
                .filter_map(|listing| (column.number)(&listing.numbers))
        };
        let (low, high) = (numbers().min()?, numbers().max()?);
        let unit = column.unit;
        Some(if low == high {
            format!("{low}{unit}")
        } else {
            format!("{low}–{high}{unit}")
        })
    }
}

/// The offers of `listings`, each in the place of its first listing. A listing without a price is
/// not in them.
fn offers(listings: &[TradeListing]) -> Vec<Offer<'_>> {
    let mut offers: Vec<Offer<'_>> = Vec::new();
    for listing in listings {
        let Some(price) = &listing.price else {
            continue;
        };
        match offers.iter_mut().find(|offer| offer.has(listing, price)) {
            Some(offer) => offer.more.push(listing),
            None => offers.push(Offer {
                price,
                first: listing,
                more: Vec::new(),
            }),
        }
    }
    offers
}

/// The table with `rows` in the place of the listings that did not come yet.
pub(super) fn loading_table(rows: impl IntoIterator<Item = Div>, cx: &App) -> Div {
    table(&[], rows, cx)
}

/// The table of the prices, with `rows` below its titles. `columns` are between the price and the
/// age.
fn table(columns: &[Column], rows: impl IntoIterator<Item = Div>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let titles = div()
        .flex()
        .px(px(CELL_SIDE))
        .pb(px(2.))
        .border_b(theme.border.width)
        .border_color(theme.colors.border_strong)
        .child(muted("Price", cx).flex_1().min_w_0())
        .children(columns.iter().map(|column| {
            muted(column.title, cx)
                .flex_none()
                .w(px(NUMBER_WIDTH))
                .text_right()
        }))
        .child(
            muted("Listed", cx)
                .flex_none()
                .w(px(AGE_WIDTH))
                .text_right(),
        );
    let stripe = theme.colors.background;
    let rows = rows.into_iter().enumerate();
    section()
        .pt(px(0.))
        .child(titles)
        .children(rows.map(|(index, row)| row.when(index % 2 == 1, |row| row.bg(stripe))))
}

/// The number of listings in a row, next to its price.
fn count_badge(count: String, cx: &App) -> Div {
    let theme = Theme::get(cx);
    muted(count, cx)
        .px(px(5.))
        .rounded(px(4.))
        .bg(theme.colors.raised)
}

impl PricePopup {
    /// The listings that a search found.
    pub(super) fn found(&self, found: &Found, window: &Window, cx: &mut Context<Self>) -> Div {
        let now = Timestamp::now();
        let offers = offers(&found.listings);
        // A column without a number tells nothing.
        let columns: Vec<Column> = columns(self.item.shown.check.kind)
            .iter()
            .filter(|column| offers.iter().any(|offer| offer.number(**column).is_some()))
            .copied()
            .collect();
        let rows: Vec<Div> = offers
            .iter()
            .enumerate()
            .map(|(index, offer)| {
                let price = (offer.price.amount, offer.price.currency.as_str());
                let age = offer.listed_at().and_then(|at| text::age(at, now));
                let badge = offer.count().map(|count| {
                    count_badge(count, cx)
                        .debug_selector(move || format!("price-listing-{index}-count"))
                });
                let numbers = columns.iter().map(|column| {
                    let title = column.title;
                    muted(offer.number(*column).unwrap_or_default(), cx)
                        .debug_selector(move || format!("price-listing-{index}-{title}"))
                        .flex_none()
                        .w(px(NUMBER_WIDTH))
                        .text_right()
                });
                let numbers: Vec<Div> = numbers.collect();
                let price = self.price(price, PriceSize::Row, window, cx);
                div()
                    .debug_selector(move || format!("price-listing-{index}"))
                    .flex()
                    .items_center()
                    .px(px(CELL_SIDE))
                    .h(px(ROW_HEIGHT))
                    .child(price.flex_1().min_w_0().children(badge))
                    .children(numbers)
                    .child(
                        muted(age.unwrap_or_default(), cx)
                            .flex_none()
                            .w(px(AGE_WIDTH))
                            .text_right(),
                    )
            })
            .collect();
        table(&columns, rows, cx)
    }
}

#[cfg(test)]
mod tests {
    use pob_trade::{ListedItem, ListingNumbers, TradeListing, TradePrice};

    use super::{ITEM_LEVEL, QUALITY, STACK, offers};

    /// A listing of `seller` for `amount` chaos, listed on the day `day` of December.
    fn listing(seller: &str, amount: f64, day: u32, numbers: ListingNumbers) -> TradeListing {
        TradeListing {
            id: String::new(),
            item_text: String::new(),
            item: ListedItem::default(),
            numbers,
            price: Some(TradePrice {
                amount,
                currency: "chaos".to_owned(),
                kind: "~b/o".to_owned(),
            }),
            listed_at: Some(format!("2026-12-{day:02}T22:31:05Z")),
            whisper: None,
            seller: seller.to_owned(),
            weight: 0.0,
        }
    }

    fn level(item_level: u64) -> ListingNumbers {
        ListingNumbers {
            item_level: Some(item_level),
            ..ListingNumbers::default()
        }
    }

    #[test]
    fn the_listings_of_a_seller_with_one_price_are_one_row() {
        let mut other_currency = listing("a", 12.0, 9, level(84));
        if let Some(price) = &mut other_currency.price {
            price.currency = "divine".to_owned();
        }
        let mut no_price = listing("a", 12.0, 9, level(84));
        no_price.price = None;
        let listings = [
            listing("a", 12.0, 3, level(84)),
            listing("b", 12.0, 4, level(84)),
            listing("a", 12.0, 5, level(81)),
            listing("a", 13.0, 6, level(84)),
            other_currency,
            no_price,
            listing("a", 12.0, 2, level(82)),
        ];
        let rows: Vec<_> = offers(&listings)
            .iter()
            .map(|offer| {
                (
                    offer.first.seller.clone(),
                    offer.price.amount,
                    offer.count(),
                )
            })
            .collect();
        let row = |seller: &str, amount, count: Option<&str>| {
            (seller.to_owned(), amount, count.map(str::to_owned))
        };
        assert_eq!(
            rows,
            [
                row("a", 12.0, Some("×3")),
                row("b", 12.0, None),
                row("a", 13.0, None),
                row("a", 12.0, None),
            ]
        );
        let offers = offers(&listings);
        assert_eq!(offers[0].number(ITEM_LEVEL).as_deref(), Some("81–84"));
        assert_eq!(offers[1].number(ITEM_LEVEL).as_deref(), Some("84"));
        assert_eq!(offers[0].number(QUALITY), None);
        assert_eq!(offers[0].listed_at(), Some("2026-12-05T22:31:05Z"));
    }

    #[test]
    fn a_gem_without_quality_shows_in_a_row_with_one_that_has_it() {
        let gem = |quality| ListingNumbers {
            gem_level: Some(20),
            quality,
            ..ListingNumbers::default()
        };
        let listings = [
            listing("a", 5.0, 3, gem(None)),
            listing("a", 5.0, 3, gem(Some(20))),
            listing("b", 5.0, 3, gem(None)),
        ];
        let offers = offers(&listings);
        assert_eq!(offers[0].number(QUALITY).as_deref(), Some("0–20%"));
        assert_eq!(offers[1].number(QUALITY).as_deref(), Some("0%"));
    }

    #[test]
    fn stacks_do_not_add_up_because_the_price_can_be_for_one_stack() {
        let stack = |stack_size| ListingNumbers {
            stack_size: Some(stack_size),
            ..ListingNumbers::default()
        };
        let listings = [
            listing("a", 12.0, 3, stack(20)),
            listing("a", 12.0, 3, stack(5)),
        ];
        let offers = offers(&listings);
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].number(STACK).as_deref(), Some("5–20"));
        assert_eq!(offers[0].count().as_deref(), Some("×2"));
    }

    #[test]
    fn listings_without_a_seller_stay_apart() {
        let listings = [
            listing("", 12.0, 3, level(84)),
            listing("", 12.0, 3, level(84)),
        ];
        assert_eq!(offers(&listings).len(), 2);
    }
}
