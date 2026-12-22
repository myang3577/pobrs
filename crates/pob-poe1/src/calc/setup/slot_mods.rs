//! Slot-specific changes of item modifiers: hand conditions, socketed-in slots, and slot numbers.

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModValue, SocketedInTag};

/// Whether a modifier of a weapon only applies to attacks with it (`Item.lua`, "Convert accuracy,
/// L/MGoH and PAD Leech modifiers to local").
fn applies_to_hand(m: &Mod) -> bool {
    let keywords = m.keyword_flags.is_empty() || m.keyword_flags == KeywordFlags::ATTACK;
    match m.name.as_str() {
        "Accuracy" => m.flags.is_empty() && keywords && m.tags.is_empty(),
        "ImpaleChance" => m.flags != ModFlags::SPELL && keywords && m.tags.is_empty(),
        "LifeOnHit" | "ManaOnHit" | "PhysicalDamageLifeLeech" | "PhysicalDamageManaLeech" => {
            m.flags == ModFlags::ATTACK && keywords && m.tags.is_empty()
        }
        "PoisonChance" | "BleedChance" => {
            let critical = matches!(
                &m.tags[..],
                [ModTag::Condition { var, .. }] if var == "CriticalStrike"
            );
            m.flags != ModFlags::SPELL && (m.tags.is_empty() || critical)
        }
        _ => false,
    }
}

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
            let is_hand_attack_percent = m.tags.iter().any(|t| matches!(t, ModTag::PercentStat(_)))
                && m.tags.iter().any(|t| {
                    matches!(
                        t,
                        ModTag::SkillType {
                            skill_type,
                            neg: false
                        } if *skill_type == crate::calc::skill_type_id("Attack")
                    )
                });
            if applies_to_hand(&m) || is_hand_attack_percent {
                m.with_tag(ModTag::condition(condition))
            } else {
                m
            }
        })
        .collect()
}

/// Replaces the placeholders for the slot of the item in `text`.
fn fill_text(text: &mut String, slot: &str) {
    if text.contains('{') {
        let other = if slot.ends_with('2') { "1" } else { "2" };
        *text = text
            .replace("{SlotName}", slot)
            .replace("{OtherSlotNum}", other);
    }
}

fn fill_tag(tag: &mut ModTag, slot: &str) {
    match tag {
        ModTag::SocketedIn(SocketedInTag { slot_name, .. }) => {
            slot_name.get_or_insert_with(|| slot.to_owned());
        }
        ModTag::Condition { var, .. } => fill_text(var, slot),
        ModTag::Multiplier(tag) => fill_text(&mut tag.var, slot),
        ModTag::MultiplierThreshold(tag) => fill_text(&mut tag.var, slot),
        ModTag::ItemCondition(tag) => fill_text(&mut tag.item_slot, slot),
        _ => {}
    }
}

/// Names the slot of the item in the tags that refer to it (`BuildModListForSlotNum`).
pub(in crate::calc) fn fill_slot(slot: &str, mut mods: Vec<Mod>) -> Vec<Mod> {
    for m in &mut mods {
        m.tags.iter_mut().for_each(|tag| fill_tag(tag, slot));
        // Local to the item: `getMatchingSocketQuality` reads it for the gems of this slot.
        if m.name == "SocketAlwaysMatches" {
            m.tags.push(ModTag::SlotName {
                slot_name: slot.to_owned(),
                neg: false,
            });
        }
        // The supports of this slot also support the skills of the target slot (`mod.sourceSlot`).
        if m.name == "LinkedSupport"
            && let ModValue::ListEntry(fields) = &mut m.value
        {
            fields.insert("sourceSlot".to_owned(), ModValue::from(slot));
        }
    }
    mods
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
    use pob_core::mod_db::{ItemConditionTag, ModType};

    use super::*;

    #[test]
    fn tags_name_the_slot_of_the_item() {
        let other_ring = |item_slot: &str| {
            ModTag::ItemCondition(ItemConditionTag {
                item_slot: item_slot.to_owned(),
                ..ItemConditionTag::default()
            })
        };
        let mods = vec![
            Mod::flag("Eye").with_tag(ModTag::condition("HaveGhastlyEyeJewelIn{SlotName}")),
            Mod::flag("Ring").with_tag(other_ring("Ring {OtherSlotNum}")),
        ];
        let filled = fill_slot("Ring 2", mods);
        let expected = ModTag::condition("HaveGhastlyEyeJewelInRing 2");
        assert_eq!(filled[0].tags, [expected]);
        assert_eq!(filled[1].tags, [other_ring("Ring 1")]);
    }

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
