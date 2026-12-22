//! What the lines and the title of a `PoE` 1 unique item allow it to roll: the tags of its
//! `Cannot roll …` lines (`restrictTag` and `restrictDamageType` of upstream
//! `ItemClass:GetModSpawnWeight`), and the bases of a rare-like unique (`validBases` of
//! `ItemClass:CanHaveMod`).

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::ParsedItem;

/// The damage types that `Cannot roll Modifiers of Non-<type> Damage Types` can name.
const DAMAGE_TYPES: [&str; 5] = ["fire", "cold", "lightning", "chaos", "physical"];

/// The modifier rules of an item. The default rules allow every modifier of the item's base.
#[derive(Debug, Clone, Default)]
pub(super) struct ModRules {
    cannot_roll: Vec<String>,
    only_damage: Vec<String>,
    valid_bases: Option<Vec<Vec<String>>>,
}

impl ModRules {
    /// The rules of a `PoE` 1 item.
    pub(super) fn of_poe1(item: &ParsedItem, data: &GameDataBundle) -> Self {
        let valid_bases = item
            .title
            .as_ref()
            .and_then(|title| data.unique_valid_bases.get(&title.to_lowercase()))
            .cloned();
        Self {
            cannot_roll: item.cannot_roll_tags.clone(),
            only_damage: item.only_damage_types.clone(),
            valid_bases,
        }
    }

    /// Whether the lines of the item allow a modifier with `mod_tags`.
    pub(super) fn allows(&self, mod_tags: &[String]) -> bool {
        let restricted = |tag: &String| {
            self.cannot_roll.contains(tag)
                || (!self.only_damage.is_empty()
                    && DAMAGE_TYPES.contains(&tag.as_str())
                    && !self.only_damage.contains(tag))
        };
        !mod_tags.iter().any(restricted)
    }

    /// The spawn tags of each base whose modifiers the item can have instead of the modifiers of
    /// its own base. `None` when the item has the modifiers of its own base.
    pub(super) fn valid_bases(&self) -> Option<&[Vec<String>]> {
        self.valid_bases.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use pob_poe1::item::ParsedItem;

    use super::ModRules;

    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|&tag| tag.to_owned()).collect()
    }

    #[test]
    fn cannot_roll_lines_exclude_the_tags_that_they_name() -> Result<(), Box<dyn std::error::Error>>
    {
        let game_data = crate::tests::game_data(pob_core::Game::Poe1)?;
        let data = &game_data.data;
        let parser = game_data.poe1_parser()?;
        let wand = ParsedItem::parse(
            "Rarity: UNIQUE\nPlain Wand\nDriftwood Wand\nCannot roll Caster Modifiers",
            parser,
        );
        let rules = ModRules::of_poe1(&wand, data);
        assert!(!rules.allows(&tags(&["caster", "damage"])));
        assert!(rules.allows(&tags(&["attack", "damage"])));
        let ring = ParsedItem::parse(
            "Rarity: UNIQUE\nCold Band\nIron Ring\n{tags:resistance}Cannot roll Modifiers of Non-Cold Damage Types",
            parser,
        );
        let rules = ModRules::of_poe1(&ring, data);
        assert!(rules.allows(&tags(&["elemental", "cold", "damage"])));
        assert!(!rules.allows(&tags(&["elemental", "fire", "damage"])));
        assert!(rules.allows(&tags(&["life"])));
        // A line that the user turned off does not restrict the item.
        let off = ParsedItem::parse(
            "Rarity: UNIQUE\nPlain Wand\nDriftwood Wand\n{disabled}Cannot roll Caster Modifiers",
            parser,
        );
        assert!(ModRules::of_poe1(&off, data).allows(&tags(&["caster"])));
        Ok(())
    }
}
