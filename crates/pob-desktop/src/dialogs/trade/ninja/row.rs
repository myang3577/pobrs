//! The row with the price of an item on poe.ninja.

use gpui::{App, Div, FontWeight, Role, SharedString, Stateful, Window, div, prelude::*, px};
use pob_format::localize_number;
use pob_session::poe_ninja::prices::NinjaPrice;
use rubigo::{FocusableRow, Icon, IconName, Theme};

use super::graph::price_graph;
use crate::assets::item_art::render_item_art_thumb;
use crate::widgets::form::muted;

/// A price of poe.ninja with the art of its currency.
#[derive(Debug, Clone)]
pub(crate) struct NinjaFound {
    pub(crate) price: NinjaPrice,
    pub(crate) art: Option<SharedString>,
}

/// The price of poe.ninja, each state in one line.
#[derive(Debug, Clone)]
pub(crate) enum Ninja {
    Loading,
    Found(NinjaFound),
    Absent,
}

/// A price with the decimals that matter: a small average has more of them.
pub(crate) fn amount(amount: f64) -> String {
    let decimals = match amount {
        100.0.. => 1,
        1.0.. => 2,
        0.01.. => 3,
        _ => 5,
    };
    let text = format!("{amount:.decimals$}");
    localize_number(text.trim_end_matches('0').trim_end_matches('.'))
}

/// A change of a price in percent, such as `-13% in 7 days`. `None` when the price is the same.
fn change(percent: f64) -> Option<String> {
    let text = format!("{percent:+.0}");
    let is_same = matches!(text.as_str(), "+0" | "-0");
    (!is_same).then(|| format!("{}% in 7 days", localize_number(&text)))
}

fn small(text: impl Into<SharedString>, cx: &App) -> Div {
    muted(text, cx).text_size(Theme::get(cx).text.small)
}

/// The number, the art, and the name of the price that a user looks for first.
pub(crate) fn large_price(
    (number, currency): (f64, &str),
    art: Option<&SharedString>,
    window: &Window,
    cx: &mut App,
) -> Div {
    let art = art.and_then(|path| render_item_art_thumb(path, 30., window, cx));
    let number = div()
        .font_weight(FontWeight::SEMIBOLD)
        .font_family(Theme::get(cx).text.heading_family.clone())
        .text_size(px(22.))
        .child(amount(number));
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(number)
        .children(art)
        .child(small(currency.to_owned(), cx))
}

impl Ninja {
    /// The height of the row. It is the same in each state, so that the parts below do not move
    /// when the price comes.
    pub(crate) const HEIGHT: f32 = 44.;

    /// Puts the price in `row`. A click on it opens the page of the item.
    pub(crate) fn render(
        &self,
        row: Stateful<Div>,
        window: &Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let row = row
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(Self::HEIGHT));
        let source = small("poe.ninja", cx);
        match self {
            Self::Loading => {
                let text = small("Loading…", cx);
                let text = text.debug_selector(|| "price-ninja-loading".to_owned());
                row.child(text).child(source)
            }
            Self::Absent => row.child(small("No price available", cx)).child(source),
            Self::Found(found) => found.render(row, source, window, cx),
        }
    }
}

impl NinjaFound {
    fn render(
        &self,
        row: Stateful<Div>,
        source: Div,
        window: &Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let found = &self.price;
        let currency = found.price.currency.id();
        let label = format!(
            "{} {currency} on poe.ninja, opens its page",
            amount(found.price.amount)
        );
        let price = large_price(
            (found.price.amount, currency),
            self.art.as_ref(),
            window,
            cx,
        );
        let page = found.page.clone();
        let theme = Theme::get(cx);
        let icon = Icon::new(IconName::ExternalLink).size(px(12.));
        let source = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(source)
            .child(icon.color(theme.colors.text_muted));
        row.role(Role::Link)
            .aria_label(label)
            .focusable_row(theme)
            .cursor_pointer()
            .hover(|row| row.bg(theme.colors.raised))
            .on_click(move |_, _, cx| cx.open_url(&page))
            .child(price)
            .children(price_graph(&found.trend, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .children(found.change().and_then(change))
                    .child(source),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{amount, change};

    #[test]
    fn numbers_are_short() {
        assert_eq!(
            [amount(12.0), amount(0.5), amount(200.0)],
            ["12", "0.5", "200"]
        );
        assert_eq!([amount(203.63), amount(0.0042)], ["203.6", "0.0042"]);
        assert_eq!(change(-13.26).as_deref(), Some("-13% in 7 days"));
        assert_eq!(change(44.0).as_deref(), Some("+44% in 7 days"));
        assert_eq!(change(-0.2), None);
    }
}
