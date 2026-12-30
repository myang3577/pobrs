//! The Wildwood Empowerments (`PoE` 2): what an equipped charm gives while a unique item turns the
//! charms into empowerments.

use pob_build::{GameData, UniqueItemOption};

use super::entries::{unique_key, uniques_with_line};
use super::{DatabaseCategory, DetailSection};

/// The modifier line that turns the charms into empowerments.
const GRANT: &str = "Grants Wildwood Empowerment Bonuses based on your Charms";

/// The empowerment of the charm `name`, a base or a unique item. Empty for another item.
pub(super) fn empowerment(game_data: &GameData, name: &str) -> Vec<String> {
    let empowerments = &game_data.data.charm_empowerments;
    empowerments
        .get(&name.to_lowercase())
        .cloned()
        .unwrap_or_default()
}

/// The empowerment of the charm `name`, and the uniques that a player needs for it.
pub(super) fn sections(
    game_data: &GameData,
    uniques: &[UniqueItemOption],
    name: &str,
) -> Vec<DetailSection> {
    let Some(lines) = DetailSection::lines("Wildwood Empowerment", empowerment(game_data, name))
    else {
        return Vec::new();
    };
    let uniques = uniques_with_line(uniques, GRANT).map(|unique| {
        let item = &unique.item;
        (unique_key(&item.name, &item.base_name), item.name.clone())
    });
    let granting = DetailSection::links(
        "Uniques that grant Wildwood Empowerments",
        DatabaseCategory::Uniques,
        uniques,
    );
    std::iter::once(lines).chain(granting).collect()
}
