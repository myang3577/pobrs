//! `PoE` 1 Viscera items for the Wickerman slots, with the rules of upstream
//! `Export/Scripts/viscera.lua` that write `Data/Viscera.lua`.

use std::fmt::Write as _;

use pob_core::Game;

use super::ModText;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_str, index_by_str};

const MOD_PREFIX: &str = "VisceraMod";

/// The item text of each Viscera modifier, in `Mods` order.
pub(super) fn extract(install: &OpenInstall, text: &ModText) -> Result<Vec<String>, String> {
    let bases = read_table(install, "BaseItemTypes")?;
    let base_by_id = index_by_str(&bases, "Id")?;
    let mut items = Vec::new();
    for row in text.mods().rows() {
        if !col_str(row, "Id")?.starts_with(MOD_PREFIX) {
            continue;
        }
        let described = text.describe(Game::Poe1, row.index())?;
        let family = described
            .family
            .first()
            .ok_or_else(|| format!("{} has no family", described.id))?;
        let base_id = format!("Metadata/Items/Viscera/Viscera{}", base_suffix(family));
        let base = base_by_id
            .get(&base_id)
            .and_then(|&index| bases.row(index))
            .ok_or_else(|| format!("no base item {base_id} for {}", described.id))?;
        let base_name = col_str(base, "Name")?;
        let size = described.tags.iter().find_map(|tag| match tag.as_str() {
            "viscera_low" => Some("Lesser "),
            "viscera_high" => Some("Greater "),
            _ => None,
        });
        let digits = described.id.len()
            - described
                .id
                .trim_end_matches(|ch: char| ch.is_ascii_digit())
                .len();
        let numeral = &described.id[described.id.len() - digits..];
        let mut item = format!("{}{base_name}", size.unwrap_or(""));
        if !numeral.is_empty() {
            item.push(' ');
            item.push_str(numeral);
        }
        item.push('\n');
        item.push_str(&base_name);
        let _ = write!(item, "\nImplicits: {}", described.lines.len());
        for line in &described.lines {
            item.push('\n');
            item.push_str(line);
        }
        item.push('\n');
        items.push(item);
    }
    Ok(items)
}

/// The end of the base item ID that a Viscera modifier family names.
fn base_suffix(family: &str) -> String {
    let family = family.strip_prefix(MOD_PREFIX).unwrap_or(family);
    let family = family.strip_prefix("Viscera").unwrap_or(family);
    family.replace(' ', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_base_of_a_family() {
        assert_eq!(base_suffix("VisceraModScorchedArm"), "ScorchedArm");
        assert_eq!(base_suffix("Viscera Severed Rhoa Head"), "SeveredRhoaHead");
    }
}
