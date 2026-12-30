//! Stat description scopes of skills (`Data/StatDescriptions`) and the game-neutral part of
//! upstream `Modules/StatDescriber.lua`. Each game gives its own value functions.

mod reminders;
mod series;
mod text;
mod transforms;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use self::reminders::{ReminderText, StatReminder};
pub use self::series::StatSeries;
pub use self::transforms::{apply_common_transform, floor_places, round_places};

/// The stat description scopes that skills use, with their parent scopes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatDescriptions {
    /// Scopes by name, for example `skill_stat_descriptions`.
    pub scopes: BTreeMap<String, StatDescriptionScope>,
    /// Names that value functions such as `fishing_hook_type` show for a value of 1, 2, and so
    /// on (`PoE` 1 `Data/StatDescriptionFormatters.lua` and `Data/PearlSupports.lua`).
    pub value_names: BTreeMap<String, Vec<String>>,
    /// Texts of the reminder IDs that the variants refer to, by `ReminderText` ID. Upstream
    /// ignores `reminderstring`, so its exports have none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reminder_texts: BTreeMap<String, ReminderText>,
}

/// A stat description file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatDescriptionScope {
    /// The scope that describes the stats that this scope does not describe.
    pub parent: Option<String>,
    /// Descriptions in file order.
    pub descriptions: Vec<StatDescription>,
    /// Position in [`Self::descriptions`] of the description of each stat.
    pub stat_index: BTreeMap<String, usize>,
}

/// The description of one or more stats.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatDescription {
    /// The stats, in the order of the `{0}`, `{1}`, ... placeholders.
    pub stats: Vec<String>,
    /// Texts for value ranges. The first variant whose limits match describes the stats.
    pub variants: Vec<StatDescriptionVariant>,
}

/// A text of a description for a range of values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatDescriptionVariant {
    /// The limit of each stat value.
    pub limits: Vec<StatLimit>,
    /// Text with placeholders such as `{0}` and `{0:+d}`.
    pub text: String,
    /// Value functions that change a value before it shows, in order.
    pub transforms: Vec<StatTransform>,
    /// Whether the variant describes gem quality only (`gem_quality`).
    pub gem_quality: bool,
    /// The `ReminderText` IDs of the `reminderstring` directives, in file order. Upstream ignores
    /// them, so its exports have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminder_ids: Vec<String>,
}

/// The values that a variant describes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StatLimit {
    /// Every value but this one (`{ "!", value }`).
    Not {
        /// The value that does not match.
        not: f64,
    },
    /// Values from the minimum to the maximum. `None` is no limit (`#`).
    Range(Option<f64>, Option<f64>),
}

impl StatLimit {
    fn matches(self, value: f64) -> bool {
        match self {
            Self::Not { not } => value.partial_cmp(&not) != Some(std::cmp::Ordering::Equal),
            Self::Range(min, max) => {
                min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
            }
        }
    }
}

/// A value function of a variant, for example `negate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatTransform {
    /// Upstream function name.
    pub name: String,
    /// Position of the stat in [`StatDescription::stats`].
    pub stat: usize,
}

/// How a number shows in a description (`string.format` specifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberFormat {
    /// `%d`: the number without its fraction.
    Integer,
    /// `%g`: six significant digits.
    General,
    /// `%.2f`: two decimal places.
    TwoPlaces,
}

/// A stat value that a description shows.
#[derive(Debug, Clone, PartialEq)]
pub enum StatValue {
    /// A number in a format.
    Number(f64, NumberFormat),
    /// A name, for example of a support gem.
    Text(String),
}

impl StatValue {
    /// Sets the value to `f(value)` in `format`. A text value does not change.
    pub fn map(&mut self, format: Option<NumberFormat>, f: impl FnOnce(f64) -> f64) {
        if let Self::Number(value, old) = self {
            *self = Self::Number(f(*value), format.unwrap_or(*old));
        }
    }

    /// The number of the value. `None` for a text value.
    #[must_use]
    pub const fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value, _) => Some(*value),
            Self::Text(_) => None,
        }
    }
}

/// Options for [`StatDescriptions::describe`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DescribeOptions {
    /// Whether variants for gem quality (`gem_quality`) may match.
    pub quality: bool,
    /// Whether reminders use the Ruthless text when one exists.
    pub ruthless: bool,
}

/// A line that a description gives, and the stat that it describes (`lineMap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatLine {
    /// Text of the line. It can contain line breaks.
    pub text: String,
    /// The last stat of the description that has a value.
    pub stat: String,
    /// Resolved reminders of the winning variant, in file order.
    pub reminders: Vec<StatReminder>,
}

/// A description that describes stats, with its position for the sort.
pub(super) struct Found<'a> {
    depth: usize,
    order: usize,
    pub(super) description: &'a StatDescription,
}

impl StatDescriptions {
    /// The scope `name` and its parents, the scope first.
    pub(super) fn scope_list(&self, name: &str) -> Vec<&StatDescriptionScope> {
        let mut list = Vec::new();
        let mut next = Some(name);
        while let Some(scope) = next.and_then(|name| self.scopes.get(name)) {
            list.push(scope);
            next = scope.parent.as_deref();
        }
        list
    }

    /// Finds the description of `stat` in `list`, in the most specific scope that defines it.
    pub(super) fn find_in_scopes<'a>(
        list: &[&'a StatDescriptionScope],
        stat: &str,
    ) -> Option<Found<'a>> {
        let (depth, scope, order) = list
            .iter()
            .enumerate()
            .find_map(|(depth, scope)| Some((depth, scope, *scope.stat_index.get(stat)?)))?;
        let description = scope.descriptions.get(order)?;
        (!description.variants.is_empty()).then_some(Found {
            depth,
            order,
            description,
        })
    }

    /// Sorts `found` into the display order of [`Self::describe`]: parent scopes first, then
    /// declaration order within each scope.
    pub(super) fn sort_found<'a>(found: BTreeMap<&str, Found<'a>>) -> Vec<Found<'a>> {
        let mut ordered: Vec<Found<'a>> = found.into_values().collect();
        ordered.sort_by(|a, b| b.depth.cmp(&a.depth).then(a.order.cmp(&b.order)));
        ordered
    }

    /// Inserts descriptions of all non-zero stats in `stats` into `found`, keyed by each
    /// description's first stat.
    pub(super) fn collect_found<'a>(
        list: &[&'a StatDescriptionScope],
        stats: &BTreeMap<String, f64>,
        found: &mut BTreeMap<&'a str, Found<'a>>,
    ) {
        for (stat, _) in stats.iter().filter(|(_, value)| **value != 0.0) {
            if let Some(entry) = Self::find_in_scopes(list, stat)
                && let Some(first) = entry.description.stats.first()
            {
                found.insert(first, entry);
            }
        }
    }

    /// Describes `stats` with the scope `scope` (upstream `describeStats`). `options` controls
    /// gem quality variant matching and Ruthless reminder wording. `transform` applies a value
    /// function of the game.
    pub fn describe(
        &self,
        stats: &BTreeMap<String, f64>,
        scope: &str,
        options: DescribeOptions,
        transform: impl Fn(&str, &mut StatValue),
    ) -> Vec<StatLine> {
        let list = self.scope_list(scope);
        let mut found: BTreeMap<&str, Found<'_>> = BTreeMap::new();
        Self::collect_found(&list, stats, &mut found);
        Self::sort_found(found)
            .into_iter()
            .flat_map(|found| describe_one(self, found.description, stats, options, &transform))
            .collect()
    }
}

/// The first variant of `description` whose limits match `numbers`.
pub(super) fn matched_variant<'a>(
    description: &'a StatDescription,
    numbers: &[f64],
    options: DescribeOptions,
) -> Option<&'a StatDescriptionVariant> {
    description.variants.iter().find(|variant| {
        (options.quality || !variant.gem_quality)
            && variant
                .limits
                .iter()
                .enumerate()
                .all(|(index, limit)| limit.matches(numbers.get(index).copied().unwrap_or(0.0)))
    })
}

/// Applies `variant.transforms` to `numbers` using the game's `transform` function.
pub(super) fn transformed_values(
    variant: &StatDescriptionVariant,
    numbers: &[f64],
    transform: &impl Fn(&str, &mut StatValue),
) -> Vec<StatValue> {
    let mut values: Vec<StatValue> = numbers
        .iter()
        .map(|&value| StatValue::Number(value, NumberFormat::Integer))
        .collect();
    for step in &variant.transforms {
        if let Some(value) = values.get_mut(step.stat) {
            transform(&step.name, value);
        }
    }
    values
}

/// The lines of one description, or none when no variant matches.
fn describe_one(
    descriptions: &StatDescriptions,
    description: &StatDescription,
    stats: &BTreeMap<String, f64>,
    options: DescribeOptions,
    transform: &impl Fn(&str, &mut StatValue),
) -> Vec<StatLine> {
    let mut stat = None;
    let numbers: Vec<f64> = description
        .stats
        .iter()
        .map(|name| {
            let value = stats.get(name).copied();
            if value.is_some() {
                stat = Some(name);
            }
            value.unwrap_or(0.0)
        })
        .collect();
    let Some(stat) = stat else {
        return Vec::new();
    };
    let Some(variant) = matched_variant(description, &numbers, options) else {
        return Vec::new();
    };
    let values = transformed_values(variant, &numbers, transform);
    let reminders: Vec<StatReminder> = descriptions
        .reminders(variant, options.ruthless)
        .map(|(id, text)| StatReminder {
            id: id.to_owned(),
            text: text.to_owned(),
        })
        .collect();
    let mut lines: Vec<StatLine> = text::lines(&variant.text, &values)
        .into_iter()
        .map(|text| StatLine {
            text,
            stat: stat.clone(),
            reminders: Vec::new(),
        })
        .collect();
    if let Some(last) = lines.last_mut() {
        last.reminders = reminders;
    }
    lines
}

#[cfg(test)]
mod tests;
