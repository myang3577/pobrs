//! The client tables that every part of the `PoE 2` Atlas reads, and their lookups.

use std::collections::HashMap;

use pob_core::item::escape_ggg_string;
use pob_game_files::{DatRow, DatTable};

use crate::assets::game_files::{OpenInstall, key, read_table, text};
use crate::extract::AtlasStatText;
use crate::extract::sanitise_text;
use crate::extract::tables::col_uint;

/// What holds the stats: the client describes the options of choice nodes with more files.
#[derive(Clone, Copy)]
pub(super) enum StatHolder {
    /// A node or an Atlas Master keystone.
    Passive,
    /// An option of a choice node.
    ChoiceOption,
}

pub(super) struct Tables {
    pub(super) skills: DatTable,
    stats: DatTable,
    strings: DatTable,
    /// `PassiveSkills` row by `PassiveSkillNodeId`. `None` for an ID that several rows have.
    by_node_id: HashMap<u32, Option<usize>>,
    /// The `PassiveSkills` rows of the options of each `PassiveSkillVariantTypes` row, in table
    /// order.
    variant_options: HashMap<usize, Vec<usize>>,
    stat_text: AtlasStatText,
}

impl Tables {
    pub(super) fn read(install: &OpenInstall) -> Result<Self, String> {
        let skills = read_table(install, "PassiveSkills")?;
        let mut by_node_id: HashMap<u32, Option<usize>> = HashMap::new();
        for row in skills.rows() {
            let id = col_uint(row, "PassiveSkillNodeId")?;
            by_node_id
                .entry(id)
                .and_modify(|found| *found = None)
                .or_insert(Some(row.index()));
        }
        let mut variant_options: HashMap<usize, Vec<usize>> = HashMap::new();
        for row in read_table(install, "PassiveSkillVariants")?.rows() {
            if let (Some(variant_type), Some(option)) = (key(row, "Type")?, key(row, "Variant")?) {
                variant_options
                    .entry(variant_type)
                    .or_default()
                    .push(option);
            }
        }
        Ok(Self {
            skills,
            variant_options,
            stats: read_table(install, "Stats")?,
            strings: read_table(install, "ClientStrings")?,
            by_node_id,
            stat_text: AtlasStatText::load(&install.files)?,
        })
    }

    /// The `PassiveSkills` row of the graph node `node_id`.
    pub(super) fn skill(&self, node_id: u32) -> Result<DatRow<'_>, String> {
        match self.by_node_id.get(&node_id) {
            Some(Some(index)) => self
                .skills
                .row(*index)
                .ok_or_else(|| format!("PassiveSkills has no row {index}")),
            Some(None) => Err(format!("several PassiveSkills rows have node ID {node_id}")),
            None => Err(format!("PassiveSkills has no row for node {node_id}")),
        }
    }

    /// The `PassiveSkills` rows of the options of the `PassiveSkillVariantTypes` row
    /// `variant_type`.
    pub(super) fn variant_options(&self, variant_type: usize) -> Result<Vec<DatRow<'_>>, String> {
        let options = self
            .variant_options
            .get(&variant_type)
            .ok_or_else(|| format!("PassiveSkillVariants has no options of type {variant_type}"))?;
        options
            .iter()
            .map(|&index| {
                self.skills
                    .row(index)
                    .ok_or_else(|| format!("PassiveSkills has no row {index}"))
            })
            .collect()
    }

    /// The text of the `ClientStrings` row `key`.
    pub(super) fn client_string(&self, key: usize) -> Result<String, String> {
        let row = self
            .strings
            .row(key)
            .ok_or_else(|| format!("ClientStrings has no row {key}"))?;
        text(row, "Text")
    }

    /// The stat lines of the `Stats` rows `stat_keys` with their `values`, in description order.
    pub(super) fn stat_lines(
        &self,
        holder: StatHolder,
        stat_keys: &[usize],
        values: &[i32],
    ) -> Result<Vec<String>, String> {
        let stats = self.stats(stat_keys, values)?;
        let lines = match holder {
            StatHolder::Passive => self.stat_text.describe(&stats),
            StatHolder::ChoiceOption => self.stat_text.describe_option(&stats),
        };
        Ok(lines.iter().map(|line| clean_text(line)).collect())
    }

    fn stats(&self, stat_keys: &[usize], values: &[i32]) -> Result<Vec<(String, i32)>, String> {
        if stat_keys.len() > values.len() {
            return Err(format!(
                "{} stats have only {} values",
                stat_keys.len(),
                values.len()
            ));
        }
        stat_keys
            .iter()
            .zip(values)
            .map(|(&key, &value)| {
                let row = self
                    .stats
                    .row(key)
                    .ok_or_else(|| format!("Stats has no row {key}"))?;
                Ok((text(row, "Id")?, value))
            })
            .collect()
    }
}

/// Removes GGG markup (`<tag>{text}` and `[Link|text]`) from client text.
pub(super) fn clean_text(text: &str) -> String {
    sanitise_text(&escape_ggg_string(text.trim()))
}

/// The lines of a client text with line breaks, without markup and without empty lines.
pub(super) fn text_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(clean_text)
        .filter(|line| !line.is_empty())
        .collect()
}
