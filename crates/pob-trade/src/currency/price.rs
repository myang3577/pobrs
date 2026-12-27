//! A price in the currencies that players use for prices.

use pob_core::Game;

/// Base type of a Chaos Orb.
pub(super) const CHAOS: &str = "Metadata/Items/Currency/CurrencyRerollRare";
/// Base type of an Exalted Orb.
pub(super) const EXALTED: &str = "Metadata/Items/Currency/CurrencyAddModToRare";
/// Base type of a Divine Orb.
pub(super) const DIVINE: &str = "Metadata/Items/Currency/CurrencyModValues";

/// A currency that players use for prices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PriceCurrency {
    /// Chaos Orbs, for the small prices of `PoE` 1.
    Chaos,
    /// Exalted Orbs, for the small prices of `PoE` 2.
    Exalted,
    /// Divine Orbs, for the large prices of both games.
    Divine,
}

impl PriceCurrency {
    /// The currency of the small prices of `game`.
    #[must_use]
    pub const fn small(game: Game) -> Self {
        match game {
            Game::Poe1 => Self::Chaos,
            Game::Poe2 => Self::Exalted,
        }
    }

    /// The short trade ID, which is also the ID of poe.ninja.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Chaos => "chaos",
            Self::Exalted => "exalted",
            Self::Divine => "divine",
        }
    }

    /// The base type ID.
    pub(super) const fn base_type(self) -> &'static str {
        match self {
            Self::Chaos => CHAOS,
            Self::Exalted => EXALTED,
            Self::Divine => DIVINE,
        }
    }
}

/// A price in one currency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrencyPrice {
    /// Number of currency items, not rounded.
    pub amount: f64,
    /// The currency.
    pub currency: PriceCurrency,
}

impl CurrencyPrice {
    /// The better of two amounts of the same price: `divines` from one Divine Orb up, else `small`
    /// in the small currency of `game`. `None` when no amount is known.
    #[must_use]
    pub fn readable(game: Game, small: Option<f64>, divines: Option<f64>) -> Option<Self> {
        let in_divines = divines.map(|amount| Self {
            amount,
            currency: PriceCurrency::Divine,
        });
        let in_small = small.map(|amount| Self {
            amount,
            currency: PriceCurrency::small(game),
        });
        in_divines
            .filter(|price| price.amount >= 1.0)
            .or(in_small)
            .or(in_divines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_price(price: Option<CurrencyPrice>, amount: f64, currency: PriceCurrency) {
        assert_eq!(price, Some(CurrencyPrice { amount, currency }));
    }

    #[test]
    fn a_price_is_in_divine_orbs_from_one_divine_orb_up() {
        let poe1 = |small, divines| CurrencyPrice::readable(Game::Poe1, small, divines);
        assert_price(poe1(Some(203.6), Some(1.0)), 1.0, PriceCurrency::Divine);
        assert_price(poe1(Some(203.0), Some(0.99)), 203.0, PriceCurrency::Chaos);
        let poe2 = CurrencyPrice::readable(Game::Poe2, Some(8.0), Some(0.02));
        assert_price(poe2, 8.0, PriceCurrency::Exalted);
    }

    #[test]
    fn a_price_with_one_known_amount_has_this_amount() {
        let poe1 = |small, divines| CurrencyPrice::readable(Game::Poe1, small, divines);
        assert_price(poe1(Some(611.0), None), 611.0, PriceCurrency::Chaos);
        assert_price(poe1(None, Some(0.005)), 0.005, PriceCurrency::Divine);
        assert_eq!(poe1(None, None), None);
    }
}
