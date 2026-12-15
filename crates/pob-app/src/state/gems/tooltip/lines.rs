//! Lines of a gem tooltip, in the colors of upstream `colorCodes`.

use std::collections::BTreeMap;

use pob_data_gen::constants::SkillStatMapping;
use pob_data_gen::stat_descriptions::StatLine;
use serde::{Deserialize, Serialize};

/// The color of tooltip text: an upstream color code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemTextColor {
    /// `^7`: values.
    Normal,
    /// `^x7F7F7F` and `GEMINFO`: labels and tags.
    Label,
    /// `GEM`: gem and skill names.
    Gem,
    /// `MAGIC`: bonuses and the stats that the calculation supports.
    Magic,
    /// `WARNING`: legacy gems and level or quality maluses.
    Warning,
    /// `UNSUPPORTED`: stats that the calculation does not support.
    Unsupported,
    /// `UNIQUE`: flavour text.
    Unique,
    /// `GEMDESCRIPTION` (`PoE` 2): the description of the skill.
    Description,
    /// `NEGATIVE`: the corruption of a gem.
    Negative,
    /// `TIP`: hints.
    Tip,
}

/// Text in one color.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemTextSpan {
    /// Color of the text.
    pub color: GemTextColor,
    /// Text.
    pub text: String,
}

/// How a tooltip line shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemLineStyle {
    /// A gem, skill, or stat set name in the title font size.
    Title,
    /// A line in the body font.
    Body,
    /// A line in the italic font: flavour text, and the `PoE` 2 skill description.
    Italic,
    /// A separator between the sections. It has no text.
    Separator,
}

/// A line of a gem tooltip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemTooltipLine {
    /// How the line shows.
    pub style: GemLineStyle,
    /// The text, in colors.
    pub spans: Vec<GemTextSpan>,
}

/// A span of `text` in `color`.
pub(super) fn span(color: GemTextColor, text: impl Into<String>) -> GemTextSpan {
    GemTextSpan {
        color,
        text: text.into(),
    }
}

/// Upstream `main.notSupportedTooltipText`, which follows an unsupported stat line.
const NOT_SUPPORTED: &str = " (Not supported in PoB yet)";

/// The lines of a tooltip, as upstream `Tooltip:AddLine` and `Tooltip:AddSeparator` add them.
#[derive(Default)]
pub(super) struct Lines(Vec<GemTooltipLine>);

impl Lines {
    /// Adds a separator. Two separators in a row show as one.
    pub(super) fn separator(&mut self) {
        let last = self.0.last().map(|line| line.style);
        if last.is_some_and(|style| style != GemLineStyle::Separator) {
            self.0.push(GemTooltipLine {
                style: GemLineStyle::Separator,
                spans: Vec::new(),
            });
        }
    }

    /// Adds a line of `spans`.
    pub(super) fn push(&mut self, style: GemLineStyle, spans: Vec<GemTextSpan>) {
        self.0.push(GemTooltipLine { style, spans });
    }

    /// Adds `text` in `color`. Each line break starts a new line, as in `Tooltip:AddLine`.
    pub(super) fn text(&mut self, style: GemLineStyle, color: GemTextColor, text: &str) {
        for line in text.split('\n') {
            self.push(style, vec![span(color, line)]);
        }
    }

    /// Adds a body line of a label and its value, such as `Cast Time: 1.00 sec`.
    pub(super) fn labeled(&mut self, label: &str, value: impl Into<String>) {
        self.push(
            GemLineStyle::Body,
            vec![
                span(GemTextColor::Label, label),
                span(GemTextColor::Normal, value),
            ],
        );
    }

    /// Adds stat description lines: `color` for a stat that the stat map of the skill or of the
    /// game supports, else the unsupported color and note.
    pub(super) fn stats(
        &mut self,
        stat_lines: Vec<StatLine>,
        color: GemTextColor,
        maps: [&BTreeMap<String, SkillStatMapping>; 2],
    ) {
        for line in stat_lines {
            let supported = maps.iter().any(|map| map.contains_key(&line.stat));
            let color = if supported {
                color
            } else {
                GemTextColor::Unsupported
            };
            self.text(GemLineStyle::Body, color, &line.text);
            // Upstream adds the note to the end of the text, so only its last line has it.
            if !supported && let Some(last) = self.0.last_mut() {
                last.spans.push(span(GemTextColor::Label, NOT_SUPPORTED));
            }
        }
    }

    /// The lines without a separator at the end.
    pub(super) fn finish(mut self) -> Vec<GemTooltipLine> {
        if self
            .0
            .last()
            .is_some_and(|line| line.style == GemLineStyle::Separator)
        {
            self.0.pop();
        }
        self.0
    }
}
