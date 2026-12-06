//! Slot-specific changes of item modifiers: hand conditions, socketed-in slots, and slot numbers.

use pob_core::mod_db::{Mod, ModTag, SocketedInTag};

/// Weapon accuracy and weapon-local attack scaling only apply to that hand (`MainHandAttack`,
/// `OffHandAttack`).
pub(in crate::calc) fn hand_conditions(slot: &str, mods: Vec<Mod>) -> Vec<Mod> {
    let condition = match slot {
        "Weapon 1" => "MainHandAttack",
        "Weapon 2" => "OffHandAttack",
        _ => return mods,
    };
    mods.into_iter()
        .map(|mut m| {
            for tag in &mut m.tags {
                if let ModTag::Condition { var, .. } = tag
                    && var == "{Hand}Attack"
                {
                    condition.clone_into(var);
                }
            }
            let is_hand_accuracy = m.name == "Accuracy"
                && m.flags.is_empty()
                && m.keyword_flags.is_empty()
                && m.tags.is_empty();
            let is_hand_attack_percent = m.tags.iter().any(|t| matches!(t, ModTag::PercentStat(_)))
                && m.tags.iter().any(|t| {
                    matches!(
                        t,
                        ModTag::SkillType {
                            skill_type: 1,
                            neg: false
                        }
                    )
                });
            if is_hand_accuracy || is_hand_attack_percent {
                m.with_tag(ModTag::condition(condition))
            } else {
                m
            }
        })
        .collect()
}

pub(in crate::calc) fn fill_socketed_in(slot: &str, mods: Vec<Mod>) -> Vec<Mod> {
    mods.into_iter()
        .map(|mut m| {
            for tag in &mut m.tags {
                if let ModTag::SocketedIn(SocketedInTag { slot_name, .. }) = tag
                    && slot_name.is_none()
                {
                    *slot_name = Some(slot.to_owned());
                } else if let ModTag::Multiplier(mult) = tag
                    && mult.var.contains("{SlotName}")
                {
                    mult.var = mult.var.replace("{SlotName}", slot);
                }
            }
            // Local to the item: `getMatchingSocketQuality` reads it for the gems of this slot.
            if m.name == "SocketAlwaysMatches" {
                m.tags.push(ModTag::SlotName {
                    slot_name: slot.to_owned(),
                    neg: false,
                });
            }
            m
        })
        .collect()
}

/// Slot number that `BuildModListForSlotNum` builds for an item (`Item.lua:2733-2744`). Only
/// weapons (not shields or quivers) and rings have slot numbers; other items have none.
fn slot_number(slot: &str, is_weapon: bool) -> Option<u32> {
    match slot {
        "Weapon 1" | "Ring 1" => Some(1),
        "Weapon 2" | "Ring 2" => Some(2),
        "Ring 3" => Some(3),
        _ => None,
    }
    .filter(|_| is_weapon || slot.starts_with("Ring"))
}

/// Drops the modifiers that name another slot number: "Left ring slot:" lines only apply in
/// `Ring 1` and "Right ring slot:" lines only in `Ring 2`. Items without a slot number drop all
/// slot number modifiers (`Item.lua:2268`).
pub(in crate::calc) fn keep_slot_number(slot: &str, is_weapon: bool, mods: Vec<Mod>) -> Vec<Mod> {
    let slot_num = slot_number(slot, is_weapon);
    mods.into_iter()
        .filter(|m| {
            m.tags
                .iter()
                .all(|tag| !matches!(tag, ModTag::SlotNumber { num } if Some(*num) != slot_num))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::ModType;

    use super::*;

    #[test]
    fn slot_number_lines_apply_only_in_their_slot() {
        let left = Mod::number("EnergyShield", ModType::Base, 300.0)
            .with_tag(ModTag::SlotNumber { num: 1 });
        let plain = Mod::number("Life", ModType::Base, 10.0);
        let mods = vec![left, plain];
        assert_eq!(keep_slot_number("Ring 1", false, mods.clone()).len(), 2);
        assert_eq!(keep_slot_number("Weapon 1", true, mods.clone()).len(), 2);
        for (slot, is_weapon) in [("Ring 2", false), ("Ring 3", false), ("Weapon 2", true)] {
            let kept = keep_slot_number(slot, is_weapon, mods.clone());
            assert_eq!(kept.len(), 1, "{slot}");
            assert_eq!(kept[0].name, "Life");
        }
    }

    #[test]
    fn slot_number_lines_drop_on_items_without_slot_number() {
        let right =
            Mod::number("Life", ModType::Base, 10.0).with_tag(ModTag::SlotNumber { num: 2 });
        let ring3 =
            Mod::number("Mana", ModType::Base, 10.0).with_tag(ModTag::SlotNumber { num: 3 });
        for (slot, is_weapon) in [
            ("Weapon 2", false),
            ("Body Armour", false),
            ("Helmet", false),
        ] {
            assert!(
                keep_slot_number(slot, is_weapon, vec![right.clone()]).is_empty(),
                "{slot}"
            );
        }
        assert_eq!(keep_slot_number("Ring 3", false, vec![ring3]).len(), 1);
    }
}
