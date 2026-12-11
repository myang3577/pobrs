//! Foulborn modifiers of unique items (`Item.lua`, `mutatedLines` and `MutateMod`).

use pob_data_gen::game_data::{FoulbornModDef, GameDataBundle};
use pob_poe2::item::parse_mod_line;
use serde::{Deserialize, Serialize};

use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::AppError;

const PREFIX: &str = "Foulborn ";

/// A modifier of a unique item that has a Foulborn form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoulbornMod {
    /// Text of the normal modifier.
    pub original: String,
    /// Text of the Foulborn modifier.
    pub mutated: String,
    /// Whether the item has the Foulborn modifier.
    pub active: bool,
}

/// A change of one modifier of `ItemCraftState::foulborn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoulbornPatch {
    /// Zero-based index of the modifier.
    pub index: usize,
    /// Whether the item gets the Foulborn modifier.
    pub active: bool,
}

/// A Foulborn modifier that fits the lines of an item.
struct Found<'a> {
    def: &'a FoulbornModDef,
    active: bool,
    /// Positions of the lines of the modifier in the item text.
    lines: Vec<usize>,
}

impl CraftText {
    /// The modifiers of the item that have a Foulborn form.
    pub(super) fn foulborn_mods(&self, data: Option<&GameDataBundle>) -> Vec<FoulbornMod> {
        self.find_foulborn(data)
            .into_iter()
            .map(|found| FoulbornMod {
                original: found.def.original.join(" "),
                mutated: found.def.mutated.join(" "),
                active: found.active,
            })
            .collect()
    }

    /// Swaps a modifier with its Foulborn form and renames the item.
    pub(super) fn set_foulborn(
        &mut self,
        patch: FoulbornPatch,
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
        let found = self.find_foulborn(data);
        let Some(Found { def, active, lines }) = found.get(patch.index) else {
            return Err(invalid(format!("no Foulborn modifier {}", patch.index)));
        };
        if *active == patch.active {
            return Ok(());
        }
        let (def, lines) = ((*def).clone(), lines.clone());
        let Some((&first, rest)) = lines.split_first() else {
            return Ok(());
        };
        let mut tags = variant_tags(self.text_at(first));
        if patch.active {
            tags.push_str("{mutated}");
        }
        let target = if patch.active {
            def.mutated
        } else {
            def.original
        };
        for line in rest.iter().rev() {
            self.remove_line(*line);
        }
        for (offset, text) in target.into_iter().enumerate() {
            let text = format!("{tags}{text}");
            if offset == 0 {
                self.replace_line(first, text);
            } else {
                self.insert_line(first + offset, text);
            }
        }
        self.rename_foulborn()
    }

    /// A unique with a Foulborn modifier has the prefix in its name.
    fn rename_foulborn(&mut self) -> Result<(), AppError> {
        let is_foulborn = self
            .source_lines()
            .any(|(index, _)| self.text_at(index).contains("{mutated}"));
        let name = plain_name(&self.properties.name).to_owned();
        let name = if is_foulborn {
            format!("{PREFIX}{name}")
        } else {
            name
        };
        self.edit_identity(&ItemCraftPatch {
            name: Some(name),
            ..ItemCraftPatch::default()
        })
    }

    fn find_foulborn<'a>(&self, data: Option<&'a GameDataBundle>) -> Vec<Found<'a>> {
        let Some(data) =
            data.filter(|_| matches!(self.properties.rarity.as_str(), "UNIQUE" | "RELIC"))
        else {
            return Vec::new();
        };
        let name = plain_name(&self.properties.name);
        let lines: Vec<_> = self
            .active_explicit_lines()
            .map(|index| (index, normalized(&parse_mod_line(self.text_at(index)).line)))
            .collect();
        data.foulborn
            .iter()
            .filter(|def| def.unique == name)
            .filter_map(|def| {
                let find = |side: &[String], active| {
                    let lines = matching_lines(&[side.join(" ")], &lines)
                        .or_else(|| matching_lines(side, &lines))?;
                    Some(Found { def, active, lines })
                };
                find(&def.original, false).or_else(|| find(&def.mutated, true))
            })
            .collect()
    }
}

/// The positions of the lines that have the texts of a modifier.
fn matching_lines(texts: &[String], lines: &[(usize, String)]) -> Option<Vec<usize>> {
    texts
        .iter()
        .map(|text| {
            let text = normalized(text);
            let found = lines.iter().find(|(_, line)| *line == text)?;
            Some(found.0)
        })
        .collect()
}

fn plain_name(name: &str) -> &str {
    match name.get(..PREFIX.len()) {
        Some(prefix) if prefix.eq_ignore_ascii_case(PREFIX) => &name[PREFIX.len()..],
        _ => name,
    }
}

/// The annotations that tie a line to the variants of an item.
fn variant_tags(line: &str) -> String {
    line.split_inclusive('}')
        .map_while(|part| part.strip_prefix('{').map(|_| part))
        .filter(|tag| {
            ["{variant:", "{version:", "{group:"]
                .iter()
                .any(|name| tag.starts_with(name))
        })
        .collect()
}

/// A line with `#` in place of each number and range (`normaliseModLine`).
fn normalized(line: &str) -> String {
    let mut text = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_ascii_digit() {
            text.push(c);
            continue;
        }
        text.push('#');
        while chars
            .next_if(|next| next.is_ascii_digit() || *next == '.')
            .is_some()
        {}
    }
    text.replace("(#-#)", "#")
        .replace("(-#-#)", "#")
        .to_lowercase()
}
