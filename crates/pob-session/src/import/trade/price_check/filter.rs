//! One filter of a price check, and the first value of its minimum or maximum.

use std::borrow::Cow;

use serde_json::Value;

use super::icon::FactIcon;

/// The values that the user can change in a filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceBound {
    /// No value: the filter is only on or off.
    Fixed,
    /// The minimum.
    Min,
    /// The maximum: a lower value is better.
    Max,
    /// The minimum and the maximum.
    Both,
}

/// A filter of a price check.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceFilter {
    /// The text of the filter for the user: a mod line, or a name such as `Total life`.
    pub text: String,
    /// Whether the search uses the filter.
    pub on: bool,
    /// Whether pobrs selected the filter.
    pub selected: bool,
    /// Whether the filter is a level, a count, or a state of the item, and not one of its stats.
    pub is_fact: bool,
    /// The icon of a fact.
    pub icon: Option<FactIcon>,
    /// The values that the filter has.
    pub bound: PriceBound,
    /// The lowest value.
    pub min: Option<f64>,
    /// The highest value.
    pub max: Option<f64>,
    /// What the filter sets in the query.
    pub(super) target: FilterTarget,
}

/// What a filter sets in the query of the trade site.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum FilterTarget {
    /// The value of one of the trade stats `ids`. `invert` tells that the trade stat has the
    /// opposite word, such as `increased` for `reduced`.
    Stats { ids: Vec<String>, invert: bool },
    /// The exact value of a trade stat.
    StatValue { id: String, value: Value },
    /// The range of a property of the item.
    Property(FilterKey),
    /// The option of a property of the item, such as `true`.
    Choice(FilterKey, Cow<'static, str>),
    /// The base type of the item.
    BaseType(String),
}

/// The group and the key of a filter of the trade site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FilterKey(pub(super) &'static str, pub(super) &'static str);

impl PriceFilter {
    /// Whether the filter changes the search when it is on. A filter of a property needs a value.
    #[must_use]
    pub const fn has_effect(&self) -> bool {
        !matches!(self.target, FilterTarget::Property(_))
            || self.min.is_some()
            || self.max.is_some()
    }

    /// A filter for `value` less 10%, or for `value` and 10% more when a lower value is better.
    pub(super) fn near(
        text: impl Into<String>,
        on: bool,
        value: f64,
        lower_is_better: bool,
        target: FilterTarget,
    ) -> Self {
        let filter = Self::fixed(text, on, target);
        if lower_is_better {
            Self {
                bound: PriceBound::Max,
                max: Some(-ten_percent_less(-value)),
                ..filter
            }
        } else {
            Self {
                bound: PriceBound::Min,
                min: Some(ten_percent_less(value)),
                ..filter
            }
        }
    }

    /// A filter for at least `value`, which is a level or a count.
    pub(super) fn at_least(text: &str, on: bool, value: f64, key: FilterKey) -> Self {
        Self {
            bound: PriceBound::Min,
            min: Some(value),
            ..Self::fixed(text, on, FilterTarget::Property(key))
        }
    }

    /// The filter with the highest value `max`.
    pub(super) fn at_most(self, max: f64) -> Self {
        Self {
            bound: PriceBound::Both,
            max: Some(max),
            ..self
        }
    }

    /// A filter for exactly `value`.
    pub(super) fn exactly(
        text: impl Into<String>,
        on: bool,
        value: f64,
        target: FilterTarget,
    ) -> Self {
        Self {
            bound: PriceBound::Both,
            min: Some(value),
            max: Some(value),
            ..Self::fixed(text, on, target)
        }
    }

    /// The filter as a fact of the item.
    pub(super) fn fact(self) -> Self {
        Self {
            is_fact: true,
            ..self
        }
    }

    /// The filter with `icon`.
    pub(super) fn with_icon(self, icon: impl Into<Option<FactIcon>>) -> Self {
        Self {
            icon: icon.into(),
            ..self
        }
    }

    /// A filter without a value.
    pub(super) fn fixed(text: impl Into<String>, on: bool, target: FilterTarget) -> Self {
        Self {
            text: text.into(),
            on,
            selected: on,
            is_fact: false,
            icon: None,
            bound: PriceBound::Fixed,
            min: None,
            max: None,
            target,
        }
    }
}

/// `value` less 10%, rounded down to a whole number. A small whole number stays: +2 to the level
/// of a skill is not similar to +1. A small number with decimals keeps two of them.
fn ten_percent_less(value: f64) -> f64 {
    let less = value - value.abs() / 10.0;
    if value.abs() >= 10.0 {
        less.floor()
    } else if value.fract() == 0.0 {
        value
    } else {
        (less * 100.0).floor() / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::ten_percent_less;

    #[test]
    fn the_first_minimum_is_ten_percent_lower() {
        for (value, expected) in [
            (70.0, 63.0),
            (75.0, 67.0),
            (10.0, 9.0),
            (9.0, 9.0),
            (1.0, 1.0),
            (3.45, 3.1),
            (540.4, 486.0),
            (-20.0, -22.0),
            (-4.0, -4.0),
        ] {
            assert_eq!(
                ten_percent_less(value).total_cmp(&expected),
                std::cmp::Ordering::Equal,
                "{value}"
            );
        }
    }
}
