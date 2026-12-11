//! Sections of the Calcs tab.

use pob_core::mod_db::ModType;
use serde::Deserialize;

use super::{CalcText, TextPart};

/// A section of the Calcs tab.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalcSection {
    /// Upstream id, such as `HitDamage`.
    pub id: String,
    /// Width in columns.
    pub width: u32,
    /// Column group: 1 is offence, 2 is pools, and 3 is defence.
    pub group: u32,
    /// Color name of the header.
    pub color: String,
    /// Parts of the section. The conditions of the first part apply to the section.
    pub sub_sections: Vec<CalcSubSection>,
}

/// When a section, a row, a cell, or a breakdown entry shows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DisplayCondition {
    /// Skill flag of the skill.
    pub flag: Option<String>,
    /// Skill flags of the skill.
    #[serde(default)]
    pub flag_list: Vec<String>,
    /// Skill flag of the skill of the player.
    pub player_flag: Option<String>,
    /// Skill flag that the skill must not have.
    pub not_flag: Option<String>,
    /// Skill flags that the skill must not have.
    #[serde(default)]
    pub not_flag_list: Vec<String>,
    /// Skill data of the skill.
    pub skill_data: Option<String>,
    /// Skill data that the skill must not have.
    pub not_skill_data: Option<String>,
    /// Output that must not be zero.
    pub have_output: Option<String>,
}

/// A part of a section that collapses on its own.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "SubSectionFields")]
pub struct CalcSubSection {
    /// Header.
    pub label: String,
    /// Summary next to the header.
    pub extra: Option<CalcText>,
    /// Whether it starts collapsed.
    pub default_collapsed: bool,
    /// When it shows.
    pub condition: DisplayCondition,
    /// Rows.
    pub rows: Vec<CalcRow>,
}

/// A row of a section.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "RowFields")]
pub struct CalcRow {
    /// Label. A header row has none.
    pub label: Option<String>,
    /// Color name of the label.
    pub color: Option<String>,
    /// When it shows.
    pub condition: DisplayCondition,
    /// Cells.
    pub cells: Vec<CalcCell>,
}

/// A cell of a row.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "CellFields")]
pub struct CalcCell {
    /// Text. An empty cell has none.
    pub format: Option<CalcText>,
    /// When the text shows.
    pub condition: DisplayCondition,
    /// What the breakdown of the cell shows.
    pub entries: Vec<CalcEntry>,
}

/// A part of the breakdown of a cell.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "EntryFields")]
pub struct CalcEntry {
    /// Header.
    pub label: Option<String>,
    /// Breakdown name, such as `Life` or `MainHand.Speed`.
    pub breakdown: Option<String>,
    /// Modifiers to list.
    pub mods: Option<ModQuery>,
    /// When it shows.
    pub condition: DisplayCondition,
}

/// A query for modifiers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModQuery {
    /// Modifier names.
    pub names: Vec<String>,
    /// Modifier type. `None` is every type.
    pub mod_type: Option<ModType>,
    /// Context of the skill, such as `skill`, `weapon1`, or `poison`. `None` reads the modifiers
    /// of the actor.
    pub cfg: Option<String>,
    /// Reads the modifiers of the enemy.
    pub enemy: bool,
    /// Actor of the query.
    pub actor: Option<String>,
    /// Source type of the modifiers, such as `Item`.
    pub source: Option<String>,
}

impl CalcCell {
    /// The entries whose totals the text shows.
    pub fn total_entries(&self) -> impl Iterator<Item = &CalcEntry> {
        self.format
            .iter()
            .flat_map(|text| &text.0)
            .filter_map(|part| match part {
                TextPart::Mods { entries, .. } => Some(entries),
                _ => None,
            })
            .flatten()
            .filter_map(|&index| self.entries.get(index))
    }
}

/// The condition fields, which upstream writes next to the other fields. `serde` cannot flatten
/// a struct and deny unknown fields.
macro_rules! with_condition {
    ($(#[$meta:meta])* struct $name:ident { $($(#[$field_meta:meta])* $field:ident: $ty:ty,)* }) => {
        $(#[$meta])*
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name {
            $($(#[$field_meta])* $field: $ty,)*
            flag: Option<String>,
            #[serde(default)]
            flag_list: Vec<String>,
            player_flag: Option<String>,
            not_flag: Option<String>,
            #[serde(default)]
            not_flag_list: Vec<String>,
            skill_data: Option<String>,
            not_skill_data: Option<String>,
            have_output: Option<String>,
        }

        impl $name {
            fn take_condition(&mut self) -> DisplayCondition {
                DisplayCondition {
                    flag: self.flag.take(),
                    flag_list: std::mem::take(&mut self.flag_list),
                    player_flag: self.player_flag.take(),
                    not_flag: self.not_flag.take(),
                    not_flag_list: std::mem::take(&mut self.not_flag_list),
                    skill_data: self.skill_data.take(),
                    not_skill_data: self.not_skill_data.take(),
                    have_output: self.have_output.take(),
                }
            }
        }
    };
}

with_condition! {
    struct SubSectionFields {
        label: String,
        extra: Option<CalcText>,
        default_collapsed: bool,
        /// The color of the header of the section applies.
        #[serde(rename = "color")]
        _color: Option<String>,
        rows: Vec<CalcRow>,
    }
}

impl From<SubSectionFields> for CalcSubSection {
    fn from(mut fields: SubSectionFields) -> Self {
        Self {
            condition: fields.take_condition(),
            label: fields.label,
            extra: fields.extra,
            default_collapsed: fields.default_collapsed,
            rows: fields.rows,
        }
    }
}

with_condition! {
    struct RowFields {
        label: Option<String>,
        color: Option<String>,
        cells: Vec<CalcCell>,
    }
}

impl From<RowFields> for CalcRow {
    fn from(mut fields: RowFields) -> Self {
        Self {
            condition: fields.take_condition(),
            label: fields.label,
            color: fields.color,
            cells: fields.cells,
        }
    }
}

with_condition! {
    struct CellFields {
        format: Option<CalcText>,
        entries: Vec<CalcEntry>,
    }
}

impl From<CellFields> for CalcCell {
    fn from(mut fields: CellFields) -> Self {
        Self {
            condition: fields.take_condition(),
            format: fields.format,
            entries: fields.entries,
        }
    }
}

with_condition! {
    struct EntryFields {
        label: Option<String>,
        breakdown: Option<String>,
        mod_name: Option<Vec<String>>,
        mod_type: Option<ModType>,
        cfg: Option<String>,
        #[serde(default)]
        enemy: bool,
        actor: Option<String>,
        mod_source: Option<String>,
    }
}

impl From<EntryFields> for CalcEntry {
    fn from(mut fields: EntryFields) -> Self {
        let condition = fields.take_condition();
        let EntryFields {
            label,
            breakdown,
            mod_name,
            mod_type,
            cfg,
            enemy,
            actor,
            mod_source,
            ..
        } = fields;
        Self {
            label,
            breakdown,
            mods: mod_name.map(|names| ModQuery {
                names,
                mod_type,
                cfg,
                enemy,
                actor,
                source: mod_source,
            }),
            condition,
        }
    }
}
