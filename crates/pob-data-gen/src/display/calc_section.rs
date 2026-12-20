//! Sections of the Calcs tab.

use pob_core::mod_db::{ModQuery, ModType, SKILL_CONTEXTS};
use serde::Deserialize;

use super::{CalcText, TextPart, required_list};

/// A section of the Calcs tab.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalcSection {
    /// Upstream id, such as `HitDamage`.
    pub id: String,
    /// Width in columns.
    pub width: u32,
    /// Column group: 1 is offense, 2 is pools, and 3 is defense.
    pub group: u32,
    /// Color name of the header.
    pub color: String,
    /// Parts of the section. The conditions of the first part apply to the section.
    #[serde(deserialize_with = "required_list")]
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
#[serde(try_from = "SubSectionFields")]
pub struct CalcSubSection {
    /// Header.
    pub label: String,
    /// Summary next to the header.
    pub extra: Option<CalcText>,
    /// Whether it starts collapsed.
    pub default_collapsed: bool,
    /// Fixed width in pixels of each value column in this sub-section (`colWidth`).
    pub col_width: Option<u32>,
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
#[serde(try_from = "CellFields")]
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
#[serde(try_from = "EntryFields")]
pub struct CalcEntry {
    /// Header.
    pub label: Option<String>,
    /// Breakdown name, such as `Life` or `MainHand.Speed`.
    pub breakdown: Option<String>,
    /// Modifiers to list.
    pub mods: Option<ModQuery>,
    /// Whether the slots table of the breakdown shows only the armor items and their base
    /// (`gearOnly`).
    pub gear_only: bool,
    /// Whether the sidebar breakdowns skip the cell of the entry and use a later cell
    /// (`skipSideBarIndex`).
    pub skip_side_bar_index: bool,
    /// When it shows.
    pub condition: DisplayCondition,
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
        #[serde(default)]
        col_width: Option<u32>,
        /// The color of the header of the section applies.
        #[serde(rename = "color")]
        _color: Option<String>,
        rows: Vec<CalcRow>,
    }
}

impl TryFrom<SubSectionFields> for CalcSubSection {
    type Error = String;

    fn try_from(mut fields: SubSectionFields) -> Result<Self, String> {
        fields
            .extra
            .as_ref()
            .map_or(Ok(()), |text| check_modifiers(text, &[]))?;
        Ok(Self {
            condition: fields.take_condition(),
            label: fields.label,
            extra: fields.extra,
            default_collapsed: fields.default_collapsed,
            col_width: fields.col_width,
            rows: fields.rows,
        })
    }
}

/// Checks that the modifiers that a text totals are those of entries.
fn check_modifiers(text: &CalcText, entries: &[CalcEntry]) -> Result<(), String> {
    for part in &text.0 {
        let TextPart::Mods { entries: named, .. } = part else {
            continue;
        };
        for &index in named {
            if entries.get(index).is_none_or(|entry| entry.mods.is_none()) {
                return Err(format!("no modifiers in entry {} of a cell", index + 1));
            }
        }
    }
    Ok(())
}

with_condition! {
    struct RowFields {
        label: Option<String>,
        color: Option<String>,
        #[serde(deserialize_with = "required_list")]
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

impl TryFrom<CellFields> for CalcCell {
    type Error = String;

    fn try_from(mut fields: CellFields) -> Result<Self, String> {
        fields
            .format
            .as_ref()
            .map_or(Ok(()), |text| check_modifiers(text, &fields.entries))?;
        Ok(Self {
            condition: fields.take_condition(),
            format: fields.format,
            entries: fields.entries,
        })
    }
}

with_condition! {
    struct EntryFields {
        label: Option<String>,
        breakdown: Option<String>,
        mod_name: Option<Vec<String>>,
        #[serde(default)]
        mod_name_is_list: Option<bool>,
        mod_type: Option<ModType>,
        cfg: Option<String>,
        #[serde(default)]
        enemy: bool,
        actor: Option<String>,
        mod_source: Option<String>,
        gear_only: bool,
        skip_side_bar_index: bool,
    }
}

impl TryFrom<EntryFields> for CalcEntry {
    type Error = String;

    fn try_from(mut fields: EntryFields) -> Result<Self, String> {
        let condition = fields.take_condition();
        let EntryFields {
            label,
            breakdown,
            mod_name,
            mod_name_is_list,
            mod_type,
            cfg,
            enemy,
            actor,
            mod_source,
            gear_only,
            skip_side_bar_index,
            ..
        } = fields;
        if breakdown.is_none() && mod_name.as_ref().is_none_or(Vec::is_empty) {
            return Err("an entry without a breakdown and without modifiers".to_owned());
        }
        if let Some(name) = &cfg
            && !SKILL_CONTEXTS.contains(&name.as_str())
        {
            return Err(format!("unknown skill context {name:?}"));
        }
        Ok(Self {
            label,
            breakdown,
            mods: mod_name.map(|names| {
                let is_list = mod_name_is_list.unwrap_or(names.len() > 1);
                ModQuery {
                    names,
                    is_list,
                    mod_type,
                    cfg,
                    enemy,
                    actor,
                    source: mod_source,
                }
            }),
            gear_only,
            skip_side_bar_index,
            condition,
        })
    }
}
