//! Phrases that depend on slots and equipment.

use pob_core::mod_db::{ItemConditionTag, ItemScope, ModTag};

use crate::mod_parser::part::{Part, part};
use crate::mod_parser::skill_type::ATTACK;
use crate::mod_parser::tag::{
    any_cond, cond, mult_at_least, mult_at_most, skill_type, slot_number, stat_at_least,
};
use crate::mod_parser::text::title;

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static EQUIPMENT: &[PartEntry] = &[
    // Slot conditions
    ("when in main hand", |_| part().tag(slot_number(1))),
    ("whi?l?en? in off hand", |_| part().tag(slot_number(2))),
    ("in main hand", |_| part().tag(slot_number(1))),
    ("in off hand", |_| part().tag(slot_number(2))),
    ("w?i?t?h? main hand", |_| {
        part().tag(cond("MainHandAttack")).tag(skill_type(ATTACK))
    }),
    ("w?i?t?h? off ?hand", |_| {
        part().tag(cond("OffHandAttack")).tag(skill_type(ATTACK))
    }),
    (
        "[fi]?[rn]?[of]?[ml]?[ i]?[hc]?[it]?[te]?[sd]? ? with this weapon",
        |_| part().tag(cond("{Hand}Attack")).tag(skill_type(ATTACK)),
    ),
    (
        "if your o[tp][hp][eo][rs]i?t?e? ring is a shaper item",
        |_| {
            part().tag(ModTag::ItemCondition(ItemConditionTag {
                item_slot: "Ring {OtherSlotNum}".to_owned(),
                shaper_cond: Some(true),
                ..ItemConditionTag::default()
            }))
        },
    ),
    (
        "if your o[tp][hp][eo][rs]i?t?e? ring is an elder item",
        |_| {
            part().tag(ModTag::ItemCondition(ItemConditionTag {
                item_slot: "Ring {OtherSlotNum}".to_owned(),
                elder_cond: Some(true),
                ..ItemConditionTag::default()
            }))
        },
    ),
    ("if you have a (%a+) (%a+) in (%a+) slot", |c| {
        part().tag(cond(&format!(
            "{}ItemIn{} {}",
            title(c.text(1)),
            title(c.text(2)),
            if c.text(3) == "right" { 2 } else { 1 }
        )))
    }),
    ("of skills supported by spellslinger", |_| {
        part().tag(cond("SupportedBySpellslinger"))
    }),
    // Equipment conditions
    ("while holding a (%w+)", |c| {
        part().tag(any_cond(&[&format!("Using{}", title(c.text(1)))]))
    }),
    ("while holding a (%w+) or (%w+)", |c| {
        part().tag(any_cond(&[
            &format!("Using{}", title(c.text(1))),
            &format!("Using{}", title(c.text(2))),
        ]))
    }),
    ("while holding a fishing rod", |_| {
        part().tag(cond("UsingFishing"))
    }),
    ("while your off hand is empty", |_| {
        part().tag(cond("OffHandIsEmpty"))
    }),
    ("with shields", |_| part().tag(cond("UsingShield"))),
    ("while dual wielding", |_| part().tag(cond("DualWielding"))),
    ("while dual wielding claws", |_| {
        part().tag(cond("DualWieldingClaws"))
    }),
    ("while dual wielding or holding a shield", |_| {
        part().tag(any_cond(&["DualWielding", "UsingShield"]))
    }),
    ("while wielding an axe", |_| part().tag(cond("UsingAxe"))),
    ("while wielding an axe or sword", |_| {
        part().tag(any_cond(&["UsingAxe", "UsingSword"]))
    }),
    ("while wielding a bow", |_| part().tag(cond("UsingBow"))),
    ("while wielding a claw", |_| part().tag(cond("UsingClaw"))),
    ("while wielding a dagger", |_| {
        part().tag(cond("UsingDagger"))
    }),
    ("while wielding a claw or dagger", |_| {
        part().tag(any_cond(&["UsingClaw", "UsingDagger"]))
    }),
    ("while wielding a mace", |_| part().tag(cond("UsingMace"))),
    ("while wielding a mace or sceptre", |_| {
        part().tag(cond("UsingMace"))
    }),
    ("while wielding a mace, sceptre or staff", |_| {
        part().tag(any_cond(&["UsingMace", "UsingStaff"]))
    }),
    ("while wielding a staff", |_| part().tag(cond("UsingStaff"))),
    ("while wielding a sword", |_| part().tag(cond("UsingSword"))),
    ("while wielding a melee weapon", |_| {
        part().tag(cond("UsingMeleeWeapon"))
    }),
    ("while wielding a one handed weapon", |_| {
        part().tag(cond("UsingOneHandedWeapon"))
    }),
    ("while wielding a two handed weapon", |_| {
        part().tag(cond("UsingTwoHandedWeapon"))
    }),
    ("while wielding a two handed melee weapon", |_| {
        part()
            .tag(cond("UsingTwoHandedWeapon"))
            .tag(cond("UsingMeleeWeapon"))
    }),
    ("while wielding a wand", |_| part().tag(cond("UsingWand"))),
    ("while wielding two different weapon types", |_| {
        part().tag(cond("WieldingDifferentWeaponTypes"))
    }),
    ("while unarmed", |_| part().tag(cond("Unarmed"))),
    ("while you are unencumbered", |_| {
        part().tag(cond("Unencumbered"))
    }),
    ("equipped bow", |_| part().tag(cond("UsingBow"))),
    ("if equipped ([%a%s]+) has an ([%a%s]+) modifier", |c| {
        part().tag(ModTag::ItemCondition(ItemConditionTag {
            item_slot: c.text(1).to_owned(),
            search_cond: Some(c.text(2).to_owned()),
            ..ItemConditionTag::default()
        }))
    }),
    (
        "if both equipped ([%a%s]+) have a?n? ?([%a%s]+) modifiers?",
        |c| both_slots(c.text(1), c.text(2)),
    ),
    (
        "if both equipped left and right ([%a%s]+) have a?n? ?([%a%s]+) modifiers?",
        |c| both_slots(c.text(1), c.text(2)),
    ),
    ("if your equipped staff has a red and blue socket", |_| {
        part()
            .tag(mult_at_least("RedSocketInWeapon 1", 1.0))
            .tag(mult_at_least("BlueSocketInWeapon 1", 1.0))
            .tag(cond("UsingStaff"))
    }),
    (
        "if there are no ([%a%s]+) modifiers on equipped ([%a%s]+)",
        |c| {
            part().tag(ModTag::ItemCondition(ItemConditionTag {
                item_slot: c.text(2).to_owned(),
                search_cond: Some(c.text(1).to_owned()),
                neg: true,
                ..ItemConditionTag::default()
            }))
        },
    ),
    (
        "if there are no (%a+) modifiers on other equipped items",
        |c| {
            part().tag(ModTag::ItemCondition(ItemConditionTag {
                item_slot: "{SlotName}".to_owned(),
                scope: ItemScope::All,
                search_cond: Some(c.text(1).to_owned()),
                exclude_self: true,
                neg: true,
                ..ItemConditionTag::default()
            }))
        },
    ),
    ("if corrupted", |_| {
        part().tag(ModTag::ItemCondition(ItemConditionTag {
            item_slot: "{SlotName}".to_owned(),
            corrupted_cond: Some(true),
            ..ItemConditionTag::default()
        }))
    }),
    ("with a normal item equipped", |_| {
        part().tag(mult_at_least("NormalItem", 1.0))
    }),
    ("with a magic item equipped", |_| {
        part().tag(mult_at_least("MagicItem", 1.0))
    }),
    ("with a rare item equipped", |_| {
        part().tag(mult_at_least("RareItem", 1.0))
    }),
    ("with a unique item equipped", |_| {
        part().tag(mult_at_least("UniqueItem", 1.0))
    }),
    ("if you wear no corrupted items", |_| {
        part().tag(mult_at_most("CorruptedItem", 0.0))
    }),
    ("if no worn items are corrupted", |_| {
        part().tag(mult_at_most("CorruptedItem", 0.0))
    }),
    ("if no equipped items are corrupted", |_| {
        part().tag(mult_at_most("CorruptedItem", 0.0))
    }),
    ("if all worn items are corrupted", |_| {
        part().tag(mult_at_most("NonCorruptedItem", 0.0))
    }),
    ("if all equipped items are corrupted", |_| {
        part().tag(mult_at_most("NonCorruptedItem", 0.0))
    }),
    (
        "if equipped shield has at least (%d+)%% chance to block",
        |c| part().tag(stat_at_least("ShieldBlockChance", c.num(1))),
    ),
    (
        "if you have (%d+) primordial items socketed or equipped",
        |c| part().tag(mult_at_least("PrimordialItem", c.num(1))),
    ),
    (
        "if equipped helmet, body armour, gloves, and boots all have armour",
        |_| {
            part()
                .tag(stat_at_least("ArmourOnHelmet", 1.0))
                .tag(stat_at_least("ArmourOnBody Armour", 1.0))
                .tag(stat_at_least("ArmourOnGloves", 1.0))
                .tag(stat_at_least("ArmourOnBoots", 1.0))
        },
    ),
    (
        "if equipped helmet, body armour, gloves, and boots all have evasion rating",
        |_| {
            part()
                .tag(stat_at_least("EvasionOnHelmet", 1.0))
                .tag(stat_at_least("EvasionOnBody Armour", 1.0))
                .tag(stat_at_least("EvasionOnGloves", 1.0))
                .tag(stat_at_least("EvasionOnBoots", 1.0))
        },
    ),
];

/// Both items of a pair have a modifier with this text. `slots` is the plural of the slot name.
fn both_slots(slots: &str, modifier: &str) -> Part {
    part().tag(ModTag::ItemCondition(ItemConditionTag {
        item_slot: slots[..slots.len().saturating_sub(1)].to_owned(),
        scope: ItemScope::BothSlots,
        search_cond: Some(modifier.to_owned()),
        ..ItemConditionTag::default()
    }))
}
