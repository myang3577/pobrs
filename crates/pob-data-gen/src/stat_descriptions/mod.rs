//! Stat description scopes of skills (`Data/StatDescriptions`) and the game-neutral part of
//! upstream `Modules/StatDescriber.lua`. Each game gives its own value functions.

mod reminders;
mod text;
mod transforms;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use self::reminders::{ReminderText, StatReminder};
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
struct Found<'a> {
    depth: usize,
    order: usize,
    description: &'a StatDescription,
}

impl StatDescriptions {
    /// The scope `name` and its parents, the scope first.
    fn scope_list(&self, name: &str) -> Vec<&StatDescriptionScope> {
        let mut list = Vec::new();
        let mut next = Some(name);
        while let Some(scope) = next.and_then(|name| self.scopes.get(name)) {
            list.push(scope);
            next = scope.parent.as_deref();
        }
        list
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
        for (stat, _) in stats.iter().filter(|(_, value)| **value != 0.0) {
            let Some((depth, scope, order)) = list
                .iter()
                .enumerate()
                .find_map(|(depth, scope)| Some((depth, scope, *scope.stat_index.get(stat)?)))
            else {
                continue;
            };
            let Some(description) = scope.descriptions.get(order) else {
                continue;
            };
            if let Some(first) = description.stats.first()
                && !description.variants.is_empty()
            {
                found.insert(
                    first,
                    Found {
                        depth,
                        order,
                        description,
                    },
                );
            }
        }
        let mut ordered: Vec<Found<'_>> = found.into_values().collect();
        ordered.sort_by(|a, b| b.depth.cmp(&a.depth).then(a.order.cmp(&b.order)));
        ordered
            .into_iter()
            .flat_map(|found| describe_one(self, found.description, stats, options, &transform))
            .collect()
    }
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
    let variant = description.variants.iter().find(|variant| {
        (options.quality || !variant.gem_quality)
            && variant
                .limits
                .iter()
                .enumerate()
                .all(|(index, limit)| limit.matches(numbers.get(index).copied().unwrap_or(0.0)))
    });
    let Some(variant) = variant else {
        return Vec::new();
    };
    let mut values: Vec<StatValue> = numbers
        .into_iter()
        .map(|value| StatValue::Number(value, NumberFormat::Integer))
        .collect();
    for step in &variant.transforms {
        if let Some(value) = values.get_mut(step.stat) {
            transform(&step.name, value);
        }
    }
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
