//! Prices of currency and base items.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::method::Cost;

/// The price of each item by `BaseItemTypes.Id`, all in one unit that the user picks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Prices(pub BTreeMap<String, f64>);

impl Prices {
    /// The price of an item, or `None` when it is not known. A negative price is not a price.
    #[must_use]
    pub fn get(&self, base_id: &str) -> Option<f64> {
        self.0
            .get(base_id)
            .copied()
            .filter(|price| price.is_finite() && *price >= 0.0)
    }
}

/// The average result of a method that the player repeats until it succeeds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpectedCost {
    /// Uses of the method.
    pub attempts: f64,
    /// Price of these uses, or `None` when a price is missing.
    pub cost: Option<f64>,
    /// The items without a price.
    pub missing_prices: BTreeSet<String>,
}

/// The average attempts and cost until a method that costs `cost` and succeeds with `chance` (0 to
/// 1) has its first success. `None` when it cannot succeed.
///
/// Each attempt must have the same chance, so the method must replace the result of the last one.
#[must_use]
pub fn expected_cost(chance: f64, cost: &[Cost], prices: &Prices) -> Option<ExpectedCost> {
    if chance.is_nan() || chance <= 0.0 {
        return None;
    }
    let attempts = 1.0 / chance;
    let mut missing_prices = BTreeSet::new();
    let mut total = 0.0;
    for line in cost {
        match prices.get(&line.base_id) {
            Some(price) => total += price * f64::from(line.count),
            None => {
                missing_prices.insert(line.base_id.clone());
            }
        }
    }
    Some(ExpectedCost {
        attempts,
        cost: missing_prices.is_empty().then_some(total * attempts),
        missing_prices,
    })
}
