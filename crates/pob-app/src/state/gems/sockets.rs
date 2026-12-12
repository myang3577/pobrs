//! Optimise Sockets of the Skills tab (`PoE` 1): rebuilds the sockets of the item that a skill
//! group is socketed in from the gems of the groups in its slot (`SkillsTab.lua`,
//! `optimiseSockets`).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::{ItemBases, ParsedItem, SocketColor};

use super::{gem_skill, gem_spec_color};
use crate::state::edit::{active_skill_set_ref, not_found};
use crate::state::items::{active_item_set_ref, update_equipped_item_in_doc};
use crate::{AppError, AppState};

/// The socket letter of a gem color: `R`, `G`, `B`, or `W` for a gem without one color.
fn socket_letter(color: Option<&str>) -> char {
    match color {
        Some("str") => 'R',
        Some("dex") => 'G',
        Some("int") => 'B',
        _ => 'W',
    }
}

/// The `Sockets:` value: one linked group for each skill group in `slot`, a socket for each gem
/// of the game data up to `max_sockets`, then each abyssal socket alone.
fn sockets_value(
    data: &GameDataBundle,
    groups: &[SkillGroup],
    slot: &str,
    (mut max_sockets, abyssal): (usize, usize),
) -> String {
    let mut links: Vec<String> = Vec::new();
    for group in groups
        .iter()
        .filter(|group| group.slot.as_deref() == Some(slot))
    {
        let mut sockets = Vec::new();
        for gem in &group.gems {
            if max_sockets > 0 && gem_skill(data, gem).is_some() {
                sockets.push(socket_letter(gem_spec_color(data, gem)).to_string());
                max_sockets -= 1;
            }
        }
        if !sockets.is_empty() {
            links.push(sockets.join("-"));
        }
    }
    links.extend(std::iter::repeat_n("A".to_owned(), abyssal));
    links.join(" ")
}

/// `text` with the `Sockets:` line set to `value`. An item without the line gets it before its
/// level requirement or implicit count, as upstream writes it.
fn with_sockets_line(text: &str, value: &str) -> String {
    let line = format!("Sockets: {value}");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if let Some(existing) = lines
        .iter_mut()
        .find(|l| l.trim_start().starts_with("Sockets:"))
    {
        *existing = line;
    } else {
        let at = lines
            .iter()
            .position(|l| l.starts_with("LevelReq:") || l.starts_with("Implicits:"))
            .unwrap_or(lines.len());
        lines.insert(at, line);
    }
    lines.join("\n")
}

/// The slot of the group and the new text of the item in it.
fn optimised_item(
    doc: &BuildDocument,
    data: &GameDataBundle,
    group_index: usize,
) -> Result<(String, String), AppError> {
    let groups = active_skill_set_ref(doc).map_or(&[][..], |set| &set.groups);
    let group = groups
        .get(group_index)
        .ok_or_else(|| not_found(format_args!("skill group {group_index}")))?;
    let slot = group
        .slot
        .clone()
        .ok_or_else(|| AppError::InvalidInput("the skill group has no slot".to_owned()))?;
    let item = active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|each| each.name == slot))
        .and_then(|assigned| doc.items.iter().find(|item| item.id == assigned.item_id))
        .ok_or_else(|| not_found(format_args!("equipped item in slot {slot}")))?;
    let parsed = ParsedItem::parse_with(&item.text, &ItemBases::from_bundle(data));
    let limit = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name))
        .and_then(|base| base.socket_limit)
        .ok_or_else(|| AppError::InvalidInput("the item cannot have sockets".to_owned()))?;
    let sockets = parsed.sockets.iter().flat_map(|link| &link.sockets);
    let abyssal = sockets.filter(|color| **color == SocketColor::A).count();
    let max_sockets = usize::try_from(limit).unwrap_or(0).saturating_sub(abyssal);
    let value = sockets_value(data, groups, &slot, (max_sockets, abyssal));
    Ok((slot, with_sockets_line(&item.text, &value)))
}

impl AppState {
    /// Rebuilds the sockets of the item that the group at `group_index` of the active skill set
    /// is socketed in, to match the groups in its slot (Optimise Sockets, `PoE` 1).
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 1 build with loaded game data is imported, the group does not
    /// exist or has no slot, no item is equipped in the slot, or its base cannot have sockets.
    pub fn optimise_sockets(&mut self, group_index: usize) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            if doc.game != Game::Poe1 {
                return Err(AppError::InvalidInput(
                    "only PoE 1 items have linked sockets".to_owned(),
                ));
            }
            let bundle = state
                .bundle(doc.game)
                .ok_or(AppError::BundleNotLoaded(doc.game))?;
            let (slot, text) = optimised_item(doc, &bundle.data, group_index)?;
            update_equipped_item_in_doc(state.active_build_mut()?, &slot, &text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::with_sockets_line;

    #[test]
    fn replaces_or_adds_the_sockets_line() {
        let text = "Rarity: RARE\nDoom Shell\nAstral Plate\nSockets: R R\nImplicits: 0";
        assert_eq!(
            with_sockets_line(text, "R-G-B A"),
            "Rarity: RARE\nDoom Shell\nAstral Plate\nSockets: R-G-B A\nImplicits: 0"
        );
        let bare = "Rarity: NORMAL\nIron Hat\nImplicits: 0";
        assert_eq!(
            with_sockets_line(bare, "B"),
            "Rarity: NORMAL\nIron Hat\nSockets: B\nImplicits: 0"
        );
    }
}
