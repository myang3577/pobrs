//! Lines of the stat sidebar.

use serde::Deserialize;

use super::{LuaFunction, NumberFormat};

/// One line of the sidebar.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayLine {
    /// Space between two groups of lines.
    Gap,
    /// A stat.
    Stat(Box<DisplayStat>),
    /// A stat that only comparisons show.
    Comparison(Box<DisplayStat>),
    /// A stat with a fixed note in place of its usual format.
    Note(DisplayNote),
}

/// Text in parentheses after a value.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum StatSuffix {
    /// Fixed text.
    Text(String),
    /// A function of the value and the output. No text means no suffix.
    Function(LuaFunction),
}

/// What a stat value measures.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueScale {
    /// The value shows as it is.
    #[default]
    Plain,
    /// A fraction that shows as a percentage.
    Percent,
    /// A multiplier that shows as a change in percent.
    Modifier,
}

impl ValueScale {
    /// Factor from a difference of two values to the difference that shows.
    #[must_use]
    pub const fn factor(self) -> f64 {
        match self {
            Self::Plain => 1.0,
            Self::Percent | Self::Modifier => 100.0,
        }
    }

    /// The number that shows for `value`.
    #[must_use]
    pub fn apply(self, value: f64) -> f64 {
        match self {
            Self::Plain => value,
            Self::Percent => value * 100.0,
            Self::Modifier => value * 100.0 - 100.0,
        }
    }
}

/// A stat of the sidebar. Without a condition, it shows when its value is not zero.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayStat {
    /// Output name, such as `Life`.
    pub stat: String,
    /// Name in the output table `stat`, such as `Accuracy` of `MainHand`.
    pub child_stat: Option<String>,
    /// Label.
    pub label: String,
    /// Number format. The list of skills in Full DPS has none.
    pub fmt: Option<NumberFormat>,
    /// Color name of the label.
    pub color: Option<String>,
    /// Skill flag that the main skill must have.
    pub flag: Option<String>,
    /// Skill flag that the main skill must not have.
    pub not_flag: Option<String>,
    /// Whether the row shows.
    pub cond_func: Option<LuaFunction>,
    /// Gives a warning for the build.
    pub warn_func: Option<LuaFunction>,
    /// Shows the value in red when `warn_func` gives a warning.
    #[serde(default)]
    pub warn_color: bool,
    /// Text in parentheses after the value.
    pub suffix: Option<StatSuffix>,
    /// Whether the suffix shows.
    pub suffix_cond_func: Option<LuaFunction>,
    /// Output name of the amount over the cap.
    pub over_cap_stat: Option<String>,
    /// Whether the amount over the cap shows. Upstream does not read it.
    pub over_cap_stat_cond_func: Option<LuaFunction>,
    /// Shows the change of the stat in percent too.
    #[serde(default)]
    pub comp_percent: bool,
    /// A decrease is an improvement.
    #[serde(default)]
    pub lower_is_better: bool,
    /// What the value measures.
    #[serde(default)]
    pub scale: ValueScale,
    /// Breakdown name, if it is not the output name.
    pub breakdown: Option<String>,
}

/// A stat with a fixed note, such as `75% (Immune)`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayNote {
    /// Label.
    pub label: String,
    /// Output name of the value.
    pub label_stat: String,
    /// Note after the value.
    pub val: String,
    /// Color name of the label.
    pub color: Option<String>,
    /// Whether the row shows. The only argument is the output.
    pub cond_func: LuaFunction,
}
