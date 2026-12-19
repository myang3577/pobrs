//! Configuration option help, condition sources, and preview targets.

use pob_build::{ConfigChoiceView, ConfigOptionView};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};

use super::{value_text, visible::VisibleOption};
use crate::BuildView;

const DAMAGE_TYPE: &str = "enemyDamageType";

/// The emphasis of a configuration tooltip line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipTone {
    /// Help text.
    Plain,
    /// An active condition source.
    Tip,
    /// An invalid option.
    Danger,
}

/// A line of help for a configuration option.
#[derive(Debug, PartialEq, Eq)]
pub struct TooltipLine {
    /// Display text.
    pub text: String,
    /// Display emphasis.
    pub tone: TooltipTone,
}

/// Whether the boss skill preset locks the enemy damage type.
#[must_use]
pub fn locked(option: &ConfigOptionView, preset: Option<&ConfigChoiceView>) -> bool {
    option.name == DAMAGE_TYPE && preset.is_some()
}

/// Displayed value after applying the damage type of a boss preset.
#[must_use]
pub fn shown<'a>(row: &'a VisibleOption<'_>, preset: Option<&'a ConfigChoiceView>) -> &'a str {
    if row.row.option.name == DAMAGE_TYPE
        && let Some(damage) = preset.and_then(|choice| choice.boss_damage_type.as_deref())
    {
        return damage;
    }
    &row.row.value.shown
}

/// Option help, with current life thresholds and the sources that already grant its condition.
#[must_use]
pub fn tooltip_lines(
    option: &ConfigOptionView,
    invalid: bool,
    build: &BuildView,
    choice: Option<&ConfigChoiceView>,
) -> Vec<TooltipLine> {
    let mut lines = Vec::new();
    if let Some(help) = choice
        .and_then(|choice| choice.tooltip.as_ref())
        .or(option.tooltip.as_ref())
        && !help.is_empty()
    {
        let full = build
            .stats
            .get("FullLifePercentage")
            .copied()
            .unwrap_or(100.);
        let low = build.stats.get("LowLifePercentage").copied().unwrap_or(50.);
        lines.push(TooltipLine {
            text: help
                .replace("{full_life}", &full.to_string())
                .replace("{low_life_reserved}", &(100. - low).to_string()),
            tone: TooltipTone::Plain,
        });
    }
    if let Some(sources) = build.config_condition_sources.get(&option.id)
        && !sources.is_empty()
    {
        lines.push(TooltipLine {
            text: format!("Already active from: {}", sources.join(", ")),
            tone: TooltipTone::Tip,
        });
    }
    if invalid {
        lines.push(TooltipLine {
            text: "This config option is conditional with missing source and is invalid."
                .to_owned(),
            tone: TooltipTone::Danger,
        });
    }
    lines
}

/// Value that a hover previews for a checkbox or pointed list choice.
#[must_use]
pub fn preview_value(
    row: &VisibleOption<'_>,
    shown: &str,
    pointed: Option<&ConfigChoiceView>,
) -> Option<ConfigOptionValue> {
    if row.invalid {
        return None;
    }
    if row.row.option.kind == ConfigOptionKind::Check {
        return Some(ConfigOptionValue::Bool(shown != "true"));
    }
    pointed
        .filter(|choice| value_text(&choice.value) != shown)
        .map(|choice| choice.value.clone())
}
