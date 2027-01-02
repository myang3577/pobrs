//! The order of the rated listings of a search (`TradeQuery:SortFetchResults`).

use crate::{TradeListing, TradePrice};

/// How the results of a search are sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TradeSortMode {
    /// The highest change of the weighted stats first.
    #[default]
    StatValue,
    /// The highest change of the weighted stats for the price first.
    StatValuePrice,
    /// The lowest price first.
    Price,
    /// The order of the trade site: the highest weighted sum first.
    Weight,
}

/// How much a higher price lowers the value of a listing: prices spread much more than ratings.
const PRICE_FACTOR: f64 = 0.1;

impl TradeSortMode {
    /// The modes, in the order of the drop-down.
    pub const ALL: [Self; 4] = [
        Self::StatValue,
        Self::StatValuePrice,
        Self::Price,
        Self::Weight,
    ];

    /// The name of the mode for the user.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StatValue => "Highest stat value",
            Self::StatValuePrice => "Stat value / price",
            Self::Price => "Lowest price",
            Self::Weight => "Highest weighted sum",
        }
    }

    /// Whether the mode compares prices, which needs the currency rates.
    #[must_use]
    pub const fn uses_prices(self) -> bool {
        matches!(self, Self::StatValuePrice | Self::Price)
    }
}

/// The indexes of `listings` in the order of `mode`. `weights` has the rating of each listing,
/// and `divines` converts a price to Divine Orbs. A sort by price returns `None` when a listing
/// has no price that `divines` converts.
#[must_use]
pub fn sort_listings(
    mode: TradeSortMode,
    listings: &[TradeListing],
    weights: &[f64],
    divines: impl Fn(&TradePrice) -> Option<f64>,
) -> Option<Vec<usize>> {
    let mut order: Vec<usize> = (0..listings.len().min(weights.len())).collect();
    let prices: Vec<f64> = if mode.uses_prices() {
        listings
            .iter()
            .map(|listing| listing.price.as_ref().and_then(&divines))
            .collect::<Option<_>>()?
    } else {
        Vec::new()
    };
    match mode {
        TradeSortMode::Weight => {}
        TradeSortMode::StatValue => order.sort_by(|&a, &b| weights[b].total_cmp(&weights[a])),
        TradeSortMode::StatValuePrice => {
            // A small penalty for a high price keeps good items over cheap bad ones.
            let value = |index: usize| weights[index] - PRICE_FACTOR * prices[index].log10();
            order.sort_by(|&a, &b| value(b).total_cmp(&value(a)));
        }
        TradeSortMode::Price => order.sort_by(|&a, &b| prices[a].total_cmp(&prices[b])),
    }
    Some(order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ListedItem, ListingNumbers};

    fn listing(amount: Option<f64>) -> TradeListing {
        TradeListing {
            id: String::new(),
            item_text: String::new(),
            item: ListedItem::default(),
            numbers: ListingNumbers::default(),
            price: amount.map(|amount| TradePrice {
                amount,
                currency: "divine".to_owned(),
                kind: "~price".to_owned(),
            }),
            listed_at: None,
            whisper: None,
            seller: String::new(),
            weight: 0.0,
        }
    }

    #[test]
    fn sorts_by_stat_value_price_and_trade_order() {
        let listings = [
            listing(Some(100.0)),
            listing(Some(1.0)),
            listing(Some(10.0)),
        ];
        let weights = [1.3, 1.0, 1.25];
        let divines = |price: &TradePrice| Some(price.amount);
        let sorted = |mode| sort_listings(mode, &listings, &weights, divines);
        assert_eq!(sorted(TradeSortMode::Weight), Some(vec![0, 1, 2]));
        assert_eq!(sorted(TradeSortMode::StatValue), Some(vec![0, 2, 1]));
        assert_eq!(sorted(TradeSortMode::Price), Some(vec![1, 2, 0]));
        // 1.3 - 0.2, 1.0 - 0, 1.25 - 0.1.
        assert_eq!(sorted(TradeSortMode::StatValuePrice), Some(vec![2, 0, 1]));
    }

    #[test]
    fn a_price_sort_needs_a_rate_for_each_price() {
        let listings = [listing(Some(1.0)), listing(None)];
        let found = sort_listings(TradeSortMode::Price, &listings, &[1.0, 1.0], |price| {
            Some(price.amount)
        });
        assert_eq!(found, None);
        let found = sort_listings(TradeSortMode::StatValue, &listings, &[1.0, 2.0], |_| None);
        assert_eq!(found, Some(vec![1, 0]));
    }
}
