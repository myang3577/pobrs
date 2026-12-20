//! Lines of the stat sidebar.

use pob_core::mod_db::ModQuery;
use serde::{Deserialize, Deserializer};

use super::{NumberFormat, OutputCondition, StatCondition, StatText};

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
    Function(StatText),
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
    pub cond_func: Option<StatCondition>,
    /// Gives a warning for the build.
    pub warn_func: Option<StatText>,
    /// Shows the value in red when `warn_func` gives a warning.
    #[serde(default)]
    pub warn_color: bool,
    /// Text in parentheses after the value.
    pub suffix: Option<StatSuffix>,
    /// Whether the suffix shows.
    pub suffix_cond_func: Option<StatCondition>,
    /// Output name of the amount over the cap.
    pub over_cap_stat: Option<String>,
    /// Whether the amount over the cap shows (`PoE` 1).
    pub over_cap_stat_cond_func: Option<StatCondition>,
    /// Shows the change of the stat in percent too.
    #[serde(default)]
    pub comp_percent: bool,
    /// A decrease is an improvement.
    #[serde(default)]
    pub lower_is_better: bool,
    /// What the value measures.
    #[serde(default)]
    pub scale: ValueScale,
    /// Breakdown name, if it is not the output name. An empty name has no breakdown.
    pub breakdown: Option<String>,
    /// The modifiers of the names `modNames`, of every type and source. The breakdown also shows
    /// the Calcs cells of these names, or lists the modifiers without a calculated breakdown. An
    /// empty name matches no modifier.
    #[serde(default, rename = "mod_names", deserialize_with = "mod_names")]
    pub mods: Option<ModQuery>,
    /// Labels of the parts of the Calcs cells that the breakdown does not show
    /// (`ignoredSections`).
    #[serde(default)]
    pub ignored_sections: Vec<String>,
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
    /// Whether the row shows.
    pub cond_func: OutputCondition,
}

/// The query of the modifiers of `modNames`, which upstream passes as a table
/// (`{ modName = modNames }`).
fn mod_names<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<ModQuery>, D::Error> {
    let names = Vec::deserialize(deserializer)?;
    Ok(Some(ModQuery {
        names,
        is_list: true,
        mod_type: None,
        cfg: None,
        enemy: false,
        actor: None,
        source: None,
    }))
}
