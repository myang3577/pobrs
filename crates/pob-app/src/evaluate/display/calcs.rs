//! Sections of the Calcs tab (`CalcsTab.lua` and `CalcSectionControl.lua`).

use std::borrow::Cow;
use std::collections::HashMap;

use pob_core::Game;
use pob_core::breakdown::{CalcBreakdown, gear_only};
use pob_core::build_xml::calcs_subsection_id;
use pob_core::mod_db::{ModQuery, ModQueryResult, ModType};
use pob_data_gen::display::{
    CalcCell, CalcEntry, CalcRow, CalcSection, CalcSubSection, CalcText, DisplayCondition,
    DisplayData, LuaOutput, LuaValue, NumberFormat, TextPart, group_thousands,
};

use super::actor::{Actor, MINION_PREFIX};
use super::breakdown_index::sidebar_breakdown_label;
use super::labels::display_label;

/// A section of the Calcs tab with at least one row.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcSectionView {
    /// Upstream id, such as `HitDamage`.
    pub id: String,
    /// Width in columns.
    pub width: u32,
    /// Column group: 1 is offense, 2 is pools, and 3 is defense.
    pub group: u32,
    /// Upstream color name.
    pub color: String,
    /// Parts of the section.
    pub sub_sections: Vec<CalcSubSectionView>,
}

/// A part of a section.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcSubSectionView {
    /// ID in the section: the header without the characters that are not letters or digits.
    pub id: String,
    /// Header.
    pub label: String,
    /// Summary next to the header.
    pub extra: Vec<TextSpan>,
    /// Whether it is collapsed: the state of the build, or the default of the sub-section.
    pub collapsed: bool,
    /// Fixed width in pixels of each value column (`colWidth`), when set in upstream.
    pub col_width: Option<u32>,
    /// Rows.
    pub rows: Vec<CalcRowView>,
}

/// A row of a section.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcRowView {
    /// Label. A header row has none.
    pub label: Option<String>,
    /// Upstream color name of the label.
    pub color: Option<String>,
    /// Cells.
    pub cells: Vec<CalcCellView>,
}

/// A cell of a row.
#[derive(Debug, Clone, PartialEq)]
pub struct CalcCellView {
    /// Text.
    pub text: Vec<TextSpan>,
    /// Id of the cell, if it has a breakdown.
    pub id: Option<String>,
}

/// Text in one color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    /// Text.
    pub text: String,
    /// Upstream color name.
    pub color: Option<String>,
}

/// The lists of effects that have a breakdown: its name, which is also the id of the list of the
/// player, and the label of the list (`CalcsTab.lua:141-143`). The id of the list of the minion
/// has the prefix `Minion.`, as its text output.
const EFFECT_LISTS: [(&str, &str); 2] = [
    ("SkillBuffs", "Aura and Buff Skills"),
    ("SkillDebuffs", "Curses and Debuffs"),
];

/// A part of the breakdown of a cell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CellPart<'a> {
    /// Header.
    pub(crate) label: Option<&'a str>,
    /// Breakdown that the calculation made, or its view of the armor items alone.
    pub(crate) breakdown: Option<Cow<'a, CalcBreakdown>>,
    /// Modifiers that show.
    pub(crate) mods: Option<&'a ModQueryResult>,
    /// Explicit modifier type of the query, when specified (`sectionData.modType`).
    pub(crate) explicit_mod_type: Option<ModType>,
    /// Whether the query covers multiple stat names (`type(sectionData.modName) == "table"`).
    pub(crate) multi_stat: bool,
}

/// A cell with a breakdown.
pub(crate) struct CellBreakdown<'a> {
    /// Name of the row or the section.
    pub(crate) label: &'a str,
    /// Parts of the breakdown.
    pub(crate) parts: Vec<CellPart<'a>>,
}

/// The sections of one actor.
pub(crate) struct CalcSections<'a> {
    pub(super) game: Game,
    pub(super) actor: Actor<'a>,
    pub(super) player: Actor<'a>,
    pub(super) minion: Option<Actor<'a>>,
    pub(super) mods: HashMap<&'a ModQuery, &'a ModQueryResult>,
}

impl<'a> CalcSections<'a> {
    /// The sections that have a row.
    pub(crate) fn view(&self, data: &'a DisplayData) -> Vec<CalcSectionView> {
        data.calc_sections
            .iter()
            .enumerate()
            .filter_map(|(index, section)| self.section(index, section))
            .collect()
    }

    /// Whether the skill has a minion.
    pub(crate) const fn has_minion(&self) -> bool {
        self.minion.is_some()
    }

    /// The actor and the list of effects of the id `id`: `SkillBuffs` of the player, or
    /// `Minion.SkillBuffs` of the minion.
    fn effect_list(&self, id: &str) -> Option<(Actor<'a>, &'static (&'static str, &'static str))> {
        let (actor, name) = match id.strip_prefix(MINION_PREFIX) {
            Some(name) => (self.minion?, name),
            None => (self.player, id),
        };
        let list = EFFECT_LISTS.iter().find(|(list, _)| *list == name)?;
        Some((actor, list))
    }

    /// The breakdown of the cell with the id `id`, or of the list of effects with the id `id`. The
    /// list belongs to the actor that its id names, not to the shown actor: the Calcs comparison
    /// shows the lists of the player when it shows the minion (`DrawSkillBreakdownPanel`).
    pub(crate) fn cell_breakdown(
        &self,
        data: &'a DisplayData,
        id: &str,
    ) -> Option<CellBreakdown<'a>> {
        if let Some((actor, &(name, label))) = self.effect_list(id) {
            let part = CellPart {
                label: None,
                breakdown: actor.breakdown(name).map(Cow::Borrowed),
                mods: None,
                explicit_mod_type: None,
                multi_stat: true,
            };
            return Some(CellBreakdown {
                label,
                parts: vec![part],
            });
        }
        let path: Vec<usize> = id
            .split('.')
            .map(|part| part.parse().ok())
            .collect::<Option<_>>()?;
        let &[section, sub, row, cell] = path.as_slice() else {
            return None;
        };
        let sub = data.calc_sections.get(section)?.sub_sections.get(sub)?;
        let row = sub.rows.get(row)?;
        let cell = row.cells.get(cell)?;
        Some(CellBreakdown {
            label: display_label(row.label.as_deref().unwrap_or(&sub.label)),
            parts: self.parts(cell),
        })
    }

    /// Single-part breakdown of `key` directly from the actor, when no Calcs cell indexes it
    /// (`Build.lua` `GetSidebarBreakdown` fallback).
    pub(crate) fn direct_breakdown(
        &self,
        data: &'a DisplayData,
        key: &'a str,
        show_minion: bool,
    ) -> Option<CellBreakdown<'a>> {
        let breakdown = self.actor.breakdown(key)?;
        let label = sidebar_breakdown_label(data, show_minion, key).unwrap_or(key);
        Some(CellBreakdown {
            label: display_label(label),
            parts: vec![CellPart {
                label: None,
                breakdown: Some(Cow::Borrowed(breakdown)),
                mods: None,
                explicit_mod_type: None,
                multi_stat: true,
            }],
        })
    }

    /// Whether the actor and its skill meet a condition (`CalcsTab:CheckFlag`).
    fn meets(&self, condition: &DisplayCondition) -> bool {
        let skill = self.actor.skill;
        let flag = |name: &String| skill.has_flag(name);
        let data = |name: &String| skill.data.contains(name);
        condition.flag.as_ref().is_none_or(flag)
            && condition.flag_list.iter().all(flag)
            && condition
                .player_flag
                .as_ref()
                .is_none_or(|name| self.player.skill.has_flag(name))
            && !condition.not_flag.as_ref().is_some_and(flag)
            && !condition.not_flag_list.iter().any(flag)
            && condition.skill_data.as_ref().is_none_or(data)
            && !condition.not_skill_data.as_ref().is_some_and(data)
            && condition
                .have_output
                .as_ref()
                .is_none_or(|name| self.has_output(name))
    }

    fn has_output(&self, name: &str) -> bool {
        match self.actor.get(name) {
            LuaValue::Number(value) => value != 0.0,
            value => value.is_truthy(),
        }
    }

    /// Checks only `flag` and `not_flag` of the first subsection (`CalcSectionControl:28-30,115`).
    fn meets_card_flags(&self, condition: &DisplayCondition) -> bool {
        let skill = self.actor.skill;
        condition
            .flag
            .as_ref()
            .is_none_or(|name| skill.has_flag(name))
            && !condition
                .not_flag
                .as_ref()
                .is_some_and(|name| skill.has_flag(name))
    }

    fn section(&self, index: usize, section: &'a CalcSection) -> Option<CalcSectionView> {
        let first = section.sub_sections.first()?;
        if !self.meets_card_flags(&first.condition) {
            return None;
        }
        let sub_sections: Vec<_> = section
            .sub_sections
            .iter()
            .enumerate()
            .map(|(sub_index, sub)| self.sub_section(&format!("{index}.{sub_index}"), sub))
            .collect();
        let has_enabled_row = sub_sections.iter().any(|sub| !sub.rows.is_empty());
        has_enabled_row.then(|| CalcSectionView {
            id: section.id.clone(),
            width: section.width,
            group: section.group,
            color: section.color.clone(),
            sub_sections,
        })
    }

    fn sub_section(&self, path: &str, sub: &'a CalcSubSection) -> CalcSubSectionView {
        let rows: Vec<_> = sub
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.meets(&row.condition))
            .map(|(index, row)| self.row(&format!("{path}.{index}"), row))
            .collect();
        CalcSubSectionView {
            id: calcs_subsection_id(&sub.label),
            label: display_label(&sub.label).to_owned(),
            extra: sub
                .extra
                .as_ref()
                .map_or_default(|text| self.spans(text, &[])),
            collapsed: sub.default_collapsed,
            col_width: sub.col_width,
            rows,
        }
    }

    fn row(&self, path: &str, row: &'a CalcRow) -> CalcRowView {
        CalcRowView {
            label: row.label.as_deref().map(display_label).map(str::to_owned),
            color: row.color.clone(),
            cells: row
                .cells
                .iter()
                .enumerate()
                .map(|(index, cell)| self.cell(&format!("{path}.{index}"), cell))
                .collect(),
        }
    }

    fn cell(&self, path: &str, cell: &'a CalcCell) -> CalcCellView {
        let text = cell
            .format
            .as_ref()
            .filter(|_| self.meets(&cell.condition))
            .map_or_default(|text| self.spans(text, &cell.entries));
        let has_breakdown = !text.is_empty() && !self.parts(cell).is_empty();
        CalcCellView {
            text,
            id: has_breakdown.then(|| path.to_owned()),
        }
    }

    /// The parts of the breakdown of a cell that have something to show.
    fn parts(&self, cell: &'a CalcCell) -> Vec<CellPart<'a>> {
        cell.entries
            .iter()
            .filter(|entry| self.meets(&entry.condition))
            .map(|entry| self.part(entry))
            .filter(|part| part.breakdown.is_some() || part.mods.is_some())
            .collect()
    }

    fn part(&self, entry: &'a CalcEntry) -> CellPart<'a> {
        let breakdown = entry
            .breakdown
            .as_deref()
            .and_then(|name| self.actor.breakdown(name));
        let breakdown = if entry.gear_only {
            breakdown
                .map(|b| gear_only(b, self.game == Game::Poe1))
                .filter(|breakdown| !breakdown.is_empty())
                .map(Cow::Owned)
        } else {
            breakdown.map(Cow::Borrowed)
        };
        let mods = entry
            .mods
            .as_ref()
            .filter(|_| entry.breakdown.is_none())
            .and_then(|query| self.mods.get(query).copied())
            .filter(|result| !result.entries.is_empty());
        let explicit_mod_type = entry.mods.as_ref().and_then(|query| query.mod_type);
        let multi_stat = entry.mods.as_ref().is_some_and(|query| query.is_list);
        CellPart {
            label: entry.label.as_deref().map(display_label),
            breakdown,
            mods,
            explicit_mod_type,
            multi_stat,
        }
    }

    /// The text of a cell or of a summary (`CalcSectionControl:FormatStr`).
    fn spans(&self, text: &CalcText, entries: &[CalcEntry]) -> Vec<TextSpan> {
        let mut spans: Vec<TextSpan> = Vec::new();
        let mut color: Option<String> = None;
        for part in &text.0 {
            let text = match part {
                TextPart::Color(name) => {
                    color = (name != "NORMAL").then(|| name.clone());
                    continue;
                }
                TextPart::Text(text) => text.clone(),
                TextPart::Output { name, places } => self.output_text(name, *places),
                TextPart::Mods {
                    places,
                    entries: indexes,
                } => self.mods_text(*places, indexes, entries),
            };
            match spans.last_mut() {
                Some(last) if last.color == color => last.text.push_str(&text),
                _ => spans.push(TextSpan {
                    text,
                    color: color.clone(),
                }),
            }
        }
        spans.retain(|span| !span.text.is_empty());
        spans
    }

    fn output_text(&self, name: &str, places: Option<usize>) -> String {
        match (self.actor.get(name), places) {
            (LuaValue::Number(value), Some(places)) => rounded(value, places),
            (_, Some(places)) => rounded(0.0, places),
            (LuaValue::Number(value), None) => value.to_string(),
            (value, None) => without_colors(&value.into_text().unwrap_or_default()),
        }
    }

    /// The total of the modifiers of some entries. Factors multiply, and other values add.
    fn mods_text(&self, places: usize, indexes: &[usize], entries: &[CalcEntry]) -> String {
        let queries = indexes
            .iter()
            .filter_map(|&index| entries.get(index)?.mods.as_ref());
        let is_more = queries
            .clone()
            .next()
            .is_some_and(|query| query.mod_type == Some(ModType::More));
        let totals = queries
            .filter_map(|query| self.mods.get(query))
            .map(|result| result.total);
        let total = if is_more {
            (totals.product::<f64>() - 1.0) * 100.0
        } else {
            totals.sum()
        };
        rounded(total, places)
    }
}

/// Removes the color escapes (`^xRRGGBB` and `^7`) of a text output.
fn without_colors(text: &str) -> String {
    let mut parts = text.split('^');
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let length = if part.starts_with('x') { 7 } else { 1 };
        plain.push_str(part.get(length..).unwrap_or_default());
    }
    plain
}

/// Rounds a number to at most `places` decimal places (`CalcSectionControl:FormatVal`).
fn rounded(value: f64, places: usize) -> String {
    let scale = 10_f64.powi(i32::try_from(places).unwrap_or(0));
    let nearest = if value.is_finite() {
        (value * scale + 0.5).floor() / scale
    } else {
        value
    };
    NumberFormat::try_from(format!(".{places}f")).map_or_else(
        |_| group_thousands(&nearest.to_string()),
        |format| format.format(nearest, true),
    )
}
