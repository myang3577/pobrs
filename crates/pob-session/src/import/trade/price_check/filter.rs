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
    /// The slider of the minimum, or of the maximum when a lower value is better.
    pub slider: Option<PriceSlider>,
    /// What the filter sets in the query.
    pub(super) target: FilterTarget,
    /// Trade stat keys without their type prefix (such as `stat_3299347043`) covered by a pseudo
    /// total.
    pub(super) covered: Vec<String>,
}

/// The values of the slider of a filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceSlider {
    /// The value at the left end.
    pub min: f64,
    /// The value at the right end.
    pub max: f64,
    /// The distance between two values.
    pub step: f64,
}

impl PriceSlider {
    /// The slider from `min` to `max` with steps of 1 / `scale`. `None` when it has only one value.
    fn new(min: f64, max: f64, scale: f64) -> Option<Self> {
        let min = (min * scale - 1e-6).ceil() / scale;
        let max = (max * scale + 1e-6).floor() / scale;
        (min < max).then_some(Self {
            min,
            max,
            step: 1.0 / scale,
        })
    }
}

/// The scale that makes a whole number of `value`: 1, 10, or 100. A fraction below 1 needs small
/// steps.
fn scale_of(value: f64) -> f64 {
    let is_whole = |scale: f64| {
        let scaled = value * scale;
        (scaled - scaled.round()).abs() < 1e-6
    };
    if is_whole(1.0) {
        1.0
    } else if is_whole(10.0) && value.abs() > 1.0 {
        10.0
    } else {
        100.0
    }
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
    /// The range of a property whose query value is `scale` times the shown value, rounded to a
    /// whole number.
    ScaledProperty(FilterKey, f64),
    /// The option of a property of the item, such as `true`.
    Choice(FilterKey, Cow<'static, str>),
    /// The base type of the item.
    BaseType(String),
    /// The number of duplicates of the trade stats `ids`, which fill `slots` mods of the item.
    Duplicates { ids: Vec<String>, slots: u32 },
}

/// The group and the key of a filter of the trade site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FilterKey(pub(super) &'static str, pub(super) &'static str);

impl PriceFilter {
    /// Whether the filter changes the search when it is on. A filter of a property or of a number
    /// of duplicates needs a value.
    #[must_use]
    pub const fn has_effect(&self) -> bool {
        !matches!(
            self.target,
            FilterTarget::Property(_)
                | FilterTarget::ScaledProperty(..)
                | FilterTarget::Duplicates { .. }
        ) || self.min.is_some()
            || self.max.is_some()
    }

    /// Whether the slider changes the minimum. It changes the maximum when a lower value is better.
    #[must_use]
    pub const fn slides_minimum(&self) -> bool {
        matches!(self.bound, PriceBound::Min)
    }

    /// A filter for at least `value`, or for at most `value` when a lower value is better. The
    /// slider goes to values that are up to 50% worse.
    pub(super) fn as_good_as(
        text: impl Into<String>,
        on: bool,
        value: f64,
        lower_is_better: bool,
        target: FilterTarget,
    ) -> Self {
        Self::ranged(text, on, value, lower_is_better, target, None)
    }

    /// Like [`Self::as_good_as`], keeping two decimals in the value and in the slider, also when
    /// the item has a whole number or a number from 10.
    pub(super) fn with_decimals(
        text: impl Into<String>,
        on: bool,
        value: f64,
        lower_is_better: bool,
        target: FilterTarget,
    ) -> Self {
        Self::ranged(text, on, value, lower_is_better, target, Some(100.0))
    }

    fn ranged(
        text: impl Into<String>,
        on: bool,
        value: f64,
        lower_is_better: bool,
        target: FilterTarget,
        fixed_scale: Option<f64>,
    ) -> Self {
        let filter = Self::fixed(text, on, target);
        let half = value.abs() / 2.0;
        let value_scale = fixed_scale.unwrap_or_else(|| short_scale(value));
        if lower_is_better {
            let value = -round_down(-value, value_scale) + 0.0;
            let scale = fixed_scale.unwrap_or_else(|| scale_of(value));
            Self {
                bound: PriceBound::Max,
                max: Some(value),
                slider: PriceSlider::new(value, value + half, scale),
                ..filter
            }
        } else {
            let value = round_down(value, value_scale) + 0.0;
            let scale = fixed_scale.unwrap_or_else(|| scale_of(value));
            Self {
                bound: PriceBound::Min,
                min: Some(value),
                slider: PriceSlider::new(value - half, value, scale),
                ..filter
            }
        }
    }

    /// The filter with a slider for the values that a unique item can have. The value of the item
    /// can be outside of `rolls`, for example after a corruption.
    pub(super) fn with_rolls(self, (low, high): (f64, f64)) -> Self {
        let Some(value) = self.min.or(self.max) else {
            return self;
        };
        let scale = [low, high, value].map(scale_of).into_iter();
        let scale = scale.fold(1.0, f64::max);
        Self {
            slider: PriceSlider::new(low.min(value), high.max(value), scale),
            ..self
        }
    }

    /// A filter for at least `count` mods, with a slider from one.
    pub(super) fn count(
        text: impl Into<String>,
        on: bool,
        count: u32,
        target: FilterTarget,
    ) -> Self {
        let count = f64::from(count);
        Self {
            bound: PriceBound::Min,
            min: Some(count),
            slider: PriceSlider::new(1.0, count, 1.0),
            ..Self::fixed(text, on, target)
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

    /// The filter as a fact of the item, which has no slider.
    pub(super) fn fact(self) -> Self {
        Self {
            is_fact: true,
            slider: None,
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

    /// The filter with the trade stat keys (without their type prefix) that its total covers.
    pub(super) fn covering(self, covered: Vec<String>) -> Self {
        Self { covered, ..self }
    }

    /// Whether this filter searches for the trade stat `stat` (such as `explicit.stat_3299347043`),
    /// either directly or through the covered stats of a total.
    pub(super) fn matches_stat(&self, game: pob_core::Game, stat: &str) -> bool {
        let suffix = stat_key(stat);
        if self.covered.iter().any(|covered| covered == suffix) {
            return true;
        }
        match &self.target {
            FilterTarget::Stats { ids, .. } | FilterTarget::Duplicates { ids, .. } => {
                ids.iter().any(|id| matches_stat_id(game, id, stat))
            }
            FilterTarget::StatValue { id, .. } => matches_stat_id(game, id, stat),
            FilterTarget::Property(_)
            | FilterTarget::ScaledProperty(..)
            | FilterTarget::Choice(..)
            | FilterTarget::BaseType(_) => false,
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
            slider: None,
            target,
            covered: Vec::new(),
        }
    }
}

/// The stat key after the first `.` and before any `|` option suffix.
fn stat_key(stat: &str) -> &str {
    let key = stat.split_once('.').map_or(stat, |(_, key)| key);
    key.split_once('|').map_or(key, |(key, _)| key)
}

/// Whether a search for `filter_id` matches a listed mod with trade stat `stat`.
fn matches_stat_id(game: pob_core::Game, filter_id: &str, stat: &str) -> bool {
    if filter_id == stat {
        return true;
    }
    let (Some((filter_kind, filter_key)), Some((stat_kind, stat_key))) =
        (filter_id.split_once('.'), stat.split_once('.'))
    else {
        return false;
    };
    let filter_key = if stat_key.contains('|') {
        filter_key
    } else {
        filter_key
            .split_once('|')
            .map_or(filter_key, |(key, _)| key)
    };
    if filter_key != stat_key {
        return false;
    }
    if filter_kind == stat_kind {
        return true;
    }
    // On the trade site, an explicit stat filter also matches fractured and mutated mods, and in
    // `PoE` 2 also crafted and desecrated mods.
    filter_kind == "explicit"
        && match game {
            pob_core::Game::Poe1 => matches!(stat_kind, "fractured" | "mutated"),
            pob_core::Game::Poe2 => {
                matches!(
                    stat_kind,
                    "fractured" | "crafted" | "desecrated" | "mutated"
                )
            }
        }
}

/// The scale that makes `value` fit in its field: a small number keeps two decimals, a number
/// from 10 keeps one, and a number from 100 has none.
fn short_scale(value: f64) -> f64 {
    match value.abs() {
        100.0.. => 1.0,
        10.0.. => 10.0,
        _ => 100.0,
    }
}

/// `value`, rounded down to a multiple of `1 / scale`.
fn round_down(value: f64, scale: f64) -> f64 {
    (value * scale + 1e-6).floor() / scale
}

#[cfg(test)]
mod tests {
    use super::{FilterKey, FilterTarget, PriceFilter, PriceSlider};

    fn filter(value: f64, lower_is_better: bool) -> PriceFilter {
        let target = FilterTarget::Property(FilterKey("group", "key"));
        PriceFilter::as_good_as("", true, value, lower_is_better, target)
    }

    const fn slider(min: f64, max: f64, step: f64) -> PriceSlider {
        PriceSlider { min, max, step }
    }

    #[test]
    fn the_first_minimum_is_the_value_of_the_item() {
        for (value, min, slider) in [
            (70.0, 70.0, Some(slider(35.0, 70.0, 1.0))),
            (75.0, 75.0, Some(slider(38.0, 75.0, 1.0))),
            (1.0, 1.0, None),
            (2.0, 2.0, Some(slider(1.0, 2.0, 1.0))),
            (1.15, 1.15, Some(slider(0.58, 1.15, 0.01))),
            (0.1, 0.1, Some(slider(0.05, 0.1, 0.01))),
            (12.5, 12.5, Some(slider(6.3, 12.5, 0.1))),
            (540.36, 540.0, Some(slider(270.0, 540.0, 1.0))),
            (-20.0, -20.0, Some(slider(-30.0, -20.0, 1.0))),
            (0.0, 0.0, None),
        ] {
            let found = filter(value, false);
            assert_eq!((found.min, found.max), (Some(min), None), "{value}");
            assert_eq!(found.slider, slider, "{value}");
        }
    }

    #[test]
    fn a_value_that_is_better_when_lower_is_the_maximum() {
        let found = filter(11.0, true);
        assert_eq!((found.min, found.max), (None, Some(11.0)));
        assert_eq!(found.slider, Some(slider(11.0, 16.0, 1.0)));
        assert_eq!(filter(540.36, true).max, Some(541.0));
    }

    #[test]
    fn a_property_with_decimals_keeps_two_decimals_and_small_steps() {
        let with_decimals = |value, lower_is_better| {
            let target = FilterTarget::Property(FilterKey("group", "key"));
            PriceFilter::with_decimals("", true, value, lower_is_better, target)
        };
        let speed = with_decimals(1.0, false);
        assert_eq!(speed.slider, Some(slider(0.5, 1.0, 0.01)));
        let time = with_decimals(1.0, true);
        assert_eq!(time.slider, Some(slider(1.0, 1.5, 0.01)));
        let crit = with_decimals(15.95, false);
        assert_eq!(crit.min, Some(15.95));
        assert_eq!(crit.slider, Some(slider(7.98, 15.95, 0.01)));
        let slow = with_decimals(10.556, true);
        assert_eq!(slow.max, Some(10.56));
        assert_eq!(slow.slider, Some(slider(10.56, 15.83, 0.01)));
        // Other filters still round a number from 10 to one decimal.
        assert_eq!(filter(15.95, false).min, Some(15.9));
    }

    #[test]
    fn a_slider_has_each_roll_and_the_value_of_the_item() {
        let rolls = |value, rolls| filter(value, false).with_rolls(rolls).slider;
        assert_eq!(rolls(39.0, (25.0, 50.0)), Some(slider(25.0, 50.0, 1.0)));
        assert_eq!(rolls(55.0, (25.0, 50.0)), Some(slider(25.0, 55.0, 1.0)));
        assert_eq!(rolls(2.0, (1.4, 2.0)), Some(slider(1.4, 2.0, 0.1)));
        assert_eq!(rolls(2.0, (2.0, 2.0)), None);
    }
}
