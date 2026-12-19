//! Socket group tooltip formatting (`SkillsTab:AddSocketGroupTooltip`).

use std::collections::HashSet;
use std::fmt::Write as _;

use gpui::{App, Div, FontWeight, div, prelude::*, px};
use pob_build::{GemCorruption, GroupGemStates};
use pob_core::skills::gem_state::{GemState, InactiveGem, SkillEffect};
use pob_workbench::views::skill_views::{GemView, SkillGroupView};
use rubigo::{Theme, Tooltip};

use crate::widgets::colors;

/// One formatted line of a socket group hover tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupTooltipLine {
    /// Item/passive/config source line.
    Source(String),
    /// Explanatory note (for example inactive weapon set).
    Note(String),
    /// Section heading (`Active Skill #1:`, `Inactive Gems:`).
    Header(String),
    /// Horizontal hairline separator.
    Separator,
    /// Gem or skill effect line with optional gem attribute color and `PoE` 2 corruption mark.
    Gem {
        /// Display text (`Name 20+1/20`).
        text: String,
        /// Gem color (`str`, `dex`, `int`).
        color: Option<String>,
        /// Corruption mark (`C`, `C+1`, `C-1`).
        corruption: Option<&'static str>,
    },
}

const fn inactive_reason(reason: InactiveGem) -> &'static str {
    match reason {
        InactiveGem::CannotApply => "(Cannot apply to any of the active skills)",
        InactiveGem::Disabled => "(Disabled)",
        InactiveGem::Superseded => "(Superseded)",
        InactiveGem::Unsupported => "(Unsupported)",
        InactiveGem::Unusable => "(Unusable)",
        InactiveGem::GroupDisabled | InactiveGem::WeaponSet => "",
    }
}

const fn corruption_mark(corruption: GemCorruption) -> Option<&'static str> {
    match corruption {
        GemCorruption::None => None,
        GemCorruption::Corrupted => Some("C"),
        GemCorruption::LevelUp => Some("C+1"),
        GemCorruption::LevelDown => Some("C-1"),
    }
}

fn level_text(name: &str, own_level: u32, eff_level: u32, own_qual: u32, eff_qual: u32) -> String {
    let mut out = format!("{name} {own_level}");
    if eff_level > own_level {
        let _ = write!(out, "+{}", eff_level - own_level);
    }
    let _ = write!(out, "/{own_qual}");
    if eff_qual > own_qual {
        let _ = write!(out, "+{}", eff_qual - own_qual);
    }
    out
}

fn effect_line(effect: &SkillEffect, group: &SkillGroupView) -> GroupTooltipLine {
    let text = level_text(
        &effect.name,
        effect.base_level,
        effect.level,
        effect.base_quality,
        effect.quality,
    );
    let corruption = effect
        .gem
        .and_then(|idx| group.gems.get(idx))
        .and_then(|gem| gem.corruption)
        .and_then(corruption_mark);
    GroupTooltipLine::Gem {
        text,
        color: effect.color.clone(),
        corruption,
    }
}

fn inactive_gem_line(gem: &GemView, state: Option<&GemState>) -> GroupTooltipLine {
    let own_level = gem.level.unwrap_or(1);
    let own_qual = gem.quality.unwrap_or(0);
    let (eff_level, eff_qual) = state.map_or((own_level, own_qual), |s| (s.level, s.quality));
    let mut text = level_text(&gem.name_spec, own_level, eff_level, own_qual, eff_qual);
    if let Some(reason) = state.and_then(|s| s.inactive) {
        let label = inactive_reason(reason);
        if !label.is_empty() {
            text.push(' ');
            text.push_str(label);
        }
    }
    GroupTooltipLine::Gem {
        text,
        color: gem.color.clone(),
        corruption: None,
    }
}

/// Builds the tooltip lines for `group` from its evaluated `states`.
#[must_use]
pub fn group_tooltip_lines(
    group: &SkillGroupView,
    states: &GroupGemStates,
) -> Vec<GroupTooltipLine> {
    if !states.explode_sources.is_empty() {
        return states
            .explode_sources
            .iter()
            .map(|name| GroupTooltipLine::Source(format!("Source: {name}")))
            .collect();
    }

    let mut raw = Vec::new();
    append_group_preamble(group, states, &mut raw);
    let shown = append_active_skills(group, states, &mut raw);
    append_inactive_gems(group, states, &shown, &mut raw);
    trim_separators(raw)
}

fn append_group_preamble(
    group: &SkillGroupView,
    states: &GroupGemStates,
    out: &mut Vec<GroupTooltipLine>,
) {
    if group.enabled
        && states
            .gems
            .iter()
            .any(|state| state.inactive == Some(InactiveGem::WeaponSet))
    {
        out.push(GroupTooltipLine::Note(
            "Note: this group is disabled because it is socketed in the inactive weapon set."
                .to_owned(),
        ));
    }
    if let Some(source) = &group.granted_by {
        out.push(GroupTooltipLine::Source(format!("Source: {}", source.name)));
        out.push(GroupTooltipLine::Separator);
    } else if group.source.as_deref() == Some("Config") {
        out.push(GroupTooltipLine::Source(
            "Source: Custom Modifiers".to_owned(),
        ));
        out.push(GroupTooltipLine::Separator);
    }
}

fn append_active_skills(
    group: &SkillGroupView,
    states: &GroupGemStates,
    out: &mut Vec<GroupTooltipLine>,
) -> HashSet<usize> {
    let mut shown = HashSet::new();
    for (pos, skill) in states.active_skills.iter().enumerate() {
        let number = pos + 1;
        out.push(GroupTooltipLine::Separator);
        out.push(GroupTooltipLine::Header(format!("Active Skill #{number}:")));
        for effect in &skill.effects {
            if let Some(gem_idx) = effect.gem {
                shown.insert(gem_idx);
            }
            out.push(effect_line(effect, group));
        }
        if let Some(minion) = &skill.minion {
            out.push(GroupTooltipLine::Separator);
            out.push(GroupTooltipLine::Header(format!(
                "Active Skill #{number}'s Main Minion Skill:"
            )));
            out.push(effect_line(minion, group));
        }
    }
    shown
}

fn append_inactive_gems(
    group: &SkillGroupView,
    states: &GroupGemStates,
    shown: &HashSet<usize>,
    out: &mut Vec<GroupTooltipLine>,
) {
    let inactive: Vec<_> = group
        .gems
        .iter()
        .enumerate()
        .filter(|(idx, _)| !shown.contains(idx))
        .map(|(idx, gem)| inactive_gem_line(gem, states.gems.get(idx)))
        .collect();
    if !inactive.is_empty() {
        out.push(GroupTooltipLine::Separator);
        out.push(GroupTooltipLine::Header("Inactive Gems:".to_owned()));
        out.extend(inactive);
    }
}

fn trim_separators(raw: Vec<GroupTooltipLine>) -> Vec<GroupTooltipLine> {
    let mut drawn: Vec<GroupTooltipLine> = Vec::with_capacity(raw.len());
    for line in raw {
        let is_sep = matches!(line, GroupTooltipLine::Separator);
        if !is_sep
            || (!drawn.is_empty() && !matches!(drawn.last(), Some(GroupTooltipLine::Separator)))
        {
            drawn.push(line);
        }
    }
    if matches!(drawn.last(), Some(GroupTooltipLine::Separator)) {
        drawn.pop();
    }
    drawn
}

/// Renders a socket group tooltip card from `lines`.
#[must_use]
pub fn render_group_tooltip(lines: &[GroupTooltipLine], cx: &App) -> Div {
    let theme = Theme::get(cx);
    let mut body = div().flex().flex_col().gap(px(2.));
    for line in lines {
        body = match line {
            GroupTooltipLine::Separator => {
                body.child(div().h(px(1.)).my(px(2.)).bg(theme.colors.hairline))
            }
            GroupTooltipLine::Source(text) | GroupTooltipLine::Note(text) => body.child(
                div()
                    .text_color(theme.colors.text_muted)
                    .child(text.clone()),
            ),
            GroupTooltipLine::Header(text) => body.child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child(text.clone()),
            ),
            GroupTooltipLine::Gem {
                text,
                color,
                corruption,
            } => {
                let gem_col = colors::gem_color(color.as_deref(), theme.colors.text);
                body.child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(div().text_color(gem_col).child(text.clone()))
                        .when_some(*corruption, |row, mark| {
                            row.child(div().text_color(colors::stat_negative()).child(mark))
                        }),
                )
            }
        };
    }
    div().child(Tooltip::new().child(body))
}
