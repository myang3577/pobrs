//! Lines of a gem tooltip, in the colors of upstream `colorCodes`.

use std::collections::{BTreeMap, HashSet};

use pob_data_gen::constants::SkillStatMapping;
use pob_data_gen::stat_descriptions::StatLine;

/// The color of tooltip text: an upstream color code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemTextColor {
    /// `^7`: values.
    Normal,
    /// `^x7F7F7F` and `GEMINFO`: labels and tags.
    Label,
    /// `GEM`: gem and skill names.
    Gem,
    /// `MAGIC`: bonuses and the stats that the calculation supports.
    Magic,
    /// `ENCHANTED` (`PoE` 2): alternate gem quality stats (`GemlingQuality`).
    Enchanted,
    /// `WARNING`: legacy gems and level or quality maluses.
    Warning,
    /// `UNSUPPORTED`: stats that the calculation does not support.
    Unsupported,
    /// `UNIQUE`: flavor text.
    Unique,
    /// `GEMDESCRIPTION` (`PoE` 2): the description of the skill.
    Description,
    /// `NEGATIVE`: the corruption of a gem.
    Negative,
    /// `TIP`: hints.
    Tip,
}

/// Text in one color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemTextSpan {
    /// Color of the text.
    pub color: GemTextColor,
    /// Text.
    pub text: String,
}

/// How a tooltip line shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemLineStyle {
    /// A gem, skill, or stat set name in the title font size.
    Title,
    /// A line in the body font.
    Body,
    /// A line in the italic font: flavor text, and the `PoE` 2 skill description.
    Italic,
    /// A separator between the sections. It has no text.
    Separator,
}

/// A line of a gem tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemTooltipLine {
    /// How the line shows.
    pub style: GemLineStyle,
    /// The text, in colors.
    pub spans: Vec<GemTextSpan>,
    /// Reminder texts attached to this line, shown below it in order.
    pub reminders: Vec<String>,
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
pub(super) struct Lines {
    lines: Vec<GemTooltipLine>,
    /// Reminder IDs already emitted on an earlier line of this tooltip.
    seen_reminders: HashSet<String>,
}

impl Lines {
    /// Adds a separator. Two separators in a row show as one.
    pub(super) fn separator(&mut self) {
        let last = self.lines.last().map(|line| line.style);
        if last.is_some_and(|style| style != GemLineStyle::Separator) {
            self.lines.push(GemTooltipLine {
                style: GemLineStyle::Separator,
                spans: Vec::new(),
                reminders: Vec::new(),
            });
        }
    }

    /// Adds a line of `spans`.
    pub(super) fn push(&mut self, style: GemLineStyle, spans: Vec<GemTextSpan>) {
        self.lines.push(GemTooltipLine {
            style,
            spans,
            reminders: Vec::new(),
        });
    }

    /// Adds `text` in `color`. Each line break starts a new line, as in `Tooltip:AddLine`.
    pub(super) fn text(&mut self, style: GemLineStyle, color: GemTextColor, text: &str) {
        for line in text.split('\n') {
            self.push(style, vec![span(color, line)]);
        }
    }

    /// Adds a body line of the tags of a gem, each in its own span.
    pub(super) fn tags(&mut self, tag_string: &str) {
        let mut spans = Vec::new();
        for tag in tag_string.split(", ") {
            if !spans.is_empty() {
                spans.push(span(GemTextColor::Label, ", "));
            }
            spans.push(span(GemTextColor::Label, tag));
        }
        self.push(GemLineStyle::Body, spans);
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

    /// Adds stat description lines: `color_of(stat)` for a stat that the stat map of the skill or
    /// of the game supports, else the unsupported color and note. Each unseen reminder ID of a
    /// line attaches to the last emitted line of that stat.
    pub(super) fn stats(
        &mut self,
        stat_lines: Vec<StatLine>,
        color_of: impl Fn(&str) -> GemTextColor,
        maps: [&BTreeMap<String, SkillStatMapping>; 2],
    ) {
        for line in stat_lines {
            let supported = maps.iter().any(|map| map.contains_key(&line.stat));
            let color = if supported {
                color_of(&line.stat)
            } else {
                GemTextColor::Unsupported
            };
            self.text(GemLineStyle::Body, color, &line.text);
            // Upstream adds the note to the end of the text, so only its last line has it.
            self.attach_stat_suffix(supported, line.reminders);
        }
    }

    fn attach_stat_suffix(
        &mut self,
        supported: bool,
        reminders: Vec<pob_data_gen::stat_descriptions::StatReminder>,
    ) {
        let Some(last) = self.lines.last_mut() else {
            return;
        };
        if !supported {
            last.spans.push(span(GemTextColor::Label, NOT_SUPPORTED));
        }
        for reminder in reminders {
            if self.seen_reminders.insert(reminder.id) {
                last.reminders.push(reminder.text);
            }
        }
    }

    /// The lines without a separator at the end.
    pub(super) fn finish(mut self) -> Vec<GemTooltipLine> {
        if self
            .lines
            .last()
            .is_some_and(|line| line.style == GemLineStyle::Separator)
        {
            self.lines.pop();
        }
        self.lines
    }
}
