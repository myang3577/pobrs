//! Conditions of slots and equipment.

use pob_core::mod_db::{ItemScope, ModFlags};

use super::item_in_side_slot;
use crate::mod_parser::modifiers::capitalize;
use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{
    TagFields, any_condition, at_least, condition, item_condition, skill_type, slot_number,
    stat_at_least,
};

phrases! {
    pub(in crate::mod_parser) static EQUIPMENT |c| {
        "when in main hand" => Scope::default().tag(slot_number(1)),
        "when in off hand" => Scope::default().tag(slot_number(2)),
        "in main hand" => Scope::default().tag(slot_number(1)),
        "in off hand" => Scope::default().tag(slot_number(2)),
        "w?i?t?h? main hand" =>
            Scope::default().tag(condition("MainHandAttack")).tag(skill_type("Attack")),
        "w?i?t?h? off hand" =>
            Scope::default().tag(condition("OffHandAttack")).tag(skill_type("Attack")),
        "with this weapon" => Scope::default()
            .flags(ModFlags::WEAPON)
            .tag(condition("{Hand}Attack"))
            .tag(skill_type("NonWeaponAttack").negated()),
        "hits with this weapon" => Scope::default()
            .flags(ModFlags::WEAPON)
            .tag(condition("{Hand}Attack"))
            .tag(skill_type("NonWeaponAttack").negated()),
        "inflicted with this weapon" => Scope::default()
            .flags(ModFlags::WEAPON)
            .tag(condition("{Hand}Attack"))
            .tag(skill_type("NonWeaponAttack").negated()),
        "from hits with this weapon" => Scope::default()
            .flags(ModFlags::WEAPON)
            .tag(condition("{Hand}Attack"))
            .tag(skill_type("NonWeaponAttack").negated()),
        "if you have a (%a+) (%a+) in (%a+) slot" => Scope::default().tag(item_in_side_slot(c)),
        "of skills supported by spellslinger" =>
            Scope::default().tag(condition("SupportedBySpellslinger")),
        "while holding a (%w+)" =>
            Scope::default().tag(any_condition(&[&format!("Using{}", capitalize(c.text(1)))])),
        "while holding a (%w+) or (%w+)" => Scope::default()
            .tag(any_condition(&[&format!("Using{}", capitalize(c.text(1))), &format!("Using{}", capitalize(c.text(2)))])),
        "while off hand is empty" => Scope::default().tag(condition("OffHandIsEmpty")),
        "with shields" => Scope::default().tag(condition("UsingShield")),
        "while dual wielding" => Scope::default().tag(condition("DualWielding")),
        "while dual wielding claws" => Scope::default().tag(condition("DualWieldingClaws")),
        "while dual wielding or holding a shield" =>
            Scope::default().tag(any_condition(&["DualWielding", "UsingShield"])),
        "while wielding an axe" => Scope::default().tag(condition("UsingAxe")),
        "while wielding an axe or sword" =>
            Scope::default().tag(any_condition(&["UsingAxe", "UsingSword"])),
        "while wielding a bow" => Scope::default().tag(condition("UsingBow")),
        "while wielding a claw" => Scope::default().tag(condition("UsingClaw")),
        "while wielding a dagger" => Scope::default().tag(condition("UsingDagger")),
        "while wielding a claw or dagger" =>
            Scope::default().tag(any_condition(&["UsingClaw", "UsingDagger"])),
        "while wielding a mace" => Scope::default().tag(condition("UsingMace")),
        "while wielding a staff" => Scope::default().tag(condition("UsingStaff")),
        "while wielding a quarterstaff" => Scope::default().tag(condition("UsingQuarterstaff")),
        "while wielding a sword" => Scope::default().tag(condition("UsingSword")),
        "while wielding a melee weapon" => Scope::default().tag(condition("UsingMeleeWeapon")),
        "while wielding a one handed weapon" =>
            Scope::default().tag(condition("UsingOneHandedWeapon")),
        "while wielding a two handed weapon" =>
            Scope::default().tag(condition("UsingTwoHandedWeapon")),
        "while wielding a two handed melee weapon" => Scope::default()
            .tag(condition("UsingTwoHandedWeapon"))
            .tag(condition("UsingMeleeWeapon")),
        "while wielding a wand" => Scope::default().tag(condition("UsingWand")),
        "while wielding a martial weapon" => Scope::default().tag(condition("UsingMartialWeapon")),
        "while wielding two different weapon types" =>
            Scope::default().tag(condition("WieldingDifferentWeaponTypes")),
        "while unarmed" => Scope::default().tag(condition("Unarmed")),
        "while you are unencumbered" => Scope::default().tag(condition("Unencumbered")),
        "while surrounded" => Scope::default().tag(condition("Surrounded")),
        "equipped bow" => Scope::default().tag(condition("UsingBow")),
        "if equipped ([%a%s]+) has an ([%a%s]+) modifier" =>
            Scope::default().tag(item_condition(c.text(1)).search(c.text(2))),
        "if both equipped ([%a%s]+) have a?n? ?([%a%s]+) modifiers?" => Scope::default()
            .tag(item_condition(c.text(1).trim_end_matches('s')).search(c.text(2)).scope(ItemScope::BothSlots)),
        "if there are no ([%a%s]+) modifiers on equipped ([%a%s]+)" =>
            Scope::default().tag(item_condition(c.text(2)).search(c.text(1)).negated()),
        "if there are no (%a+) modifiers on other equipped items" => Scope::default()
            .tag(item_condition("{SlotName}").search(c.text(1)).scope(ItemScope::All).excluding_self().negated()),
        "if corrupted" => Scope::default().tag(item_condition("{SlotName}").corrupted()),
        "with a normal item equipped" => Scope::default().tag(at_least("NormalItem", 1.0)),
        "with a magic item equipped" => Scope::default().tag(at_least("MagicItem", 1.0)),
        "with a rare item equipped" => Scope::default().tag(at_least("RareItem", 1.0)),
        "with a unique item equipped" => Scope::default().tag(at_least("UniqueItem", 1.0)),
        "if you wear no corrupted items" =>
            Scope::default().tag(at_least("CorruptedItem", 0.0).upper()),
        "if no worn items are corrupted" =>
            Scope::default().tag(at_least("CorruptedItem", 0.0).upper()),
        "if no equipped items are corrupted" =>
            Scope::default().tag(at_least("CorruptedItem", 0.0).upper()),
        "if all worn items are corrupted" =>
            Scope::default().tag(at_least("NonCorruptedItem", 0.0).upper()),
        "if all equipped items are corrupted" =>
            Scope::default().tag(at_least("NonCorruptedItem", 0.0).upper()),
        "if equipped shield has at least (%d+)%% chance to block" =>
            Scope::default().tag(stat_at_least("ShieldBlockChance", c.num(1))),
        "if you have (%d+) primordial items socketed or equipped" =>
            Scope::default().tag(at_least("PrimordialItem", c.num(1))),
        "if equipped helmet, body armour, gloves, and boots all have armour" => Scope::default()
            .tag(stat_at_least("ArmourOnHelmet", 1.0))
            .tag(stat_at_least("ArmourOnBody Armour", 1.0))
            .tag(stat_at_least("ArmourOnGloves", 1.0))
            .tag(stat_at_least("ArmourOnBoots", 1.0)),
        "if equipped helmet, body armour, gloves, and boots all have evasion rating" =>
            Scope::default()
                .tag(stat_at_least("EvasionOnHelmet", 1.0))
                .tag(stat_at_least("EvasionOnBody Armour", 1.0))
                .tag(stat_at_least("EvasionOnGloves", 1.0))
                .tag(stat_at_least("EvasionOnBoots", 1.0)),
    }
}
