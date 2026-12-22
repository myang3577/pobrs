//! Tags of item modifiers that depend on the slot of the item (`Item:BuildModListForSlotNum`).

use pob_core::mod_db::{Mod, ModTag};

/// Puts the slot in the tags of `modifier`. Returns `None` for a modifier of another slot number.
pub(super) fn resolve(mut modifier: Mod, slot: &str) -> Option<Mod> {
    let number = super::base_weapon_slot_name(slot)
        .chars()
        .next_back()
        .and_then(|last| last.to_digit(10))
        .unwrap_or(1);
    let hand = if number == 1 { "MainHand" } else { "OffHand" };
    for tag in &mut modifier.tags {
        let text = match tag {
            ModTag::SlotNumber { num } if *num != number => return None,
            ModTag::Condition { var, .. } => var,
            ModTag::Multiplier(tag) => {
                // The player wears the item.
                tag.actor.take_if(|actor| actor == "player");
                &mut tag.var
            }
            ModTag::MultiplierThreshold(tag) => &mut tag.var,
            ModTag::ItemCondition(tag) => &mut tag.item_slot,
            ModTag::SlotName { slot_name, .. } => slot_name,
            ModTag::SocketedIn(tag) => match &mut tag.slot_name {
                Some(name) => name,
                None => continue,
            },
            _ => continue,
        };
        if text.contains('{') {
            *text = text.replace("{SlotName}", slot).replace("{Hand}", hand);
        }
    }
    modifier
        .tags
        .retain(|tag| !matches!(tag, ModTag::SlotNumber { .. }));
    Some(modifier)
}

#[cfg(test)]
mod tests {
    use super::resolve;
    use pob_core::mod_db::ModTag;

    #[test]
    fn slot_tags_name_the_hand_and_the_slot() {
        let parser = crate::mod_parser::ModParser::empty();
        let modifiers = parser
            .parse_mod("10% increased Damage with this Weapon")
            .mods;
        let tags: Vec<_> = modifiers
            .into_iter()
            .filter_map(|modifier| resolve(modifier, "Weapon 2"))
            .flat_map(|modifier| modifier.tags)
            .collect();
        assert!(
            tags.contains(&ModTag::condition("OffHandAttack")),
            "{tags:?}"
        );
    }

    #[test]
    fn hand_damage_resolves_before_local_modifiers() -> Result<(), String> {
        let parser = crate::mod_parser::ModParser::empty();
        for (line, matching, other) in [
            (
                "Adds 270 to 315 Cold Damage in Main Hand",
                "Weapon 1",
                "Weapon 2",
            ),
            (
                "Adds 270 to 315 Cold Damage in Off Hand",
                "Weapon 2",
                "Weapon 1",
            ),
        ] {
            for modifier in parser.parse_mod(line).mods {
                assert!(resolve(modifier.clone(), other).is_none());
                for slot in [
                    matching.to_owned(),
                    format!("{matching} Swap"),
                    format!("{matching} Set 3"),
                ] {
                    let resolved = resolve(modifier.clone(), &slot).ok_or("matching hand")?;
                    assert_eq!(resolved.tags, []);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_modifier_of_another_slot_number_is_dropped() {
        let parser = crate::mod_parser::ModParser::empty();
        let line = "Can't use other Rings";
        let names = |slot| -> Vec<String> {
            let modifiers = parser.parse_mod(line).mods;
            let kept = modifiers.into_iter().filter_map(|m| resolve(m, slot));
            kept.map(|m| m.name).collect()
        };
        assert_eq!(names("Ring 1"), ["CanNotUseRightRing"]);
        assert_eq!(names("Ring 2"), ["CanNotUseLeftRing"]);
    }
}
