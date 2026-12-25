//! Modifiers that also apply to another stat, and conversion of damage.

use pob_core::mod_db::{ModFlags, ModTag};

use crate::mod_parser::modifiers::{base, capitalize, enemy, flag, max, pascal_case};
use crate::mod_parser::special::captured::convert_damage_of_skills;
use crate::mod_parser::tags::{
    TagFields, condition, multiplier, per_stat, percent_stat, skill_type,
};

special_lines! {
    pub(in crate::mod_parser) static CONVERSION |c| {
        "increases and reductions to minion damage also affects? you" => [
            flag("MinionDamageAppliesToPlayer"),
            max("ImprovedMinionDamageAppliesToPlayer", 100.0),
        ],
        "increases and reductions to minion damage also affects? you at (%d+)%% of their value" => [
            flag("MinionDamageAppliesToPlayer"),
            max("ImprovedMinionDamageAppliesToPlayer", c.num(1)),
        ],
        "increases and reductions to minion damage also affect dominating blow and absolution at (%d+)%% of their value" => [
            flag("MinionDamageAppliesToPlayer")
                .with_tag(ModTag::skill_name(&["Dominating Blow", "Absolution"])),
            max("ImprovedMinionDamageAppliesToPlayer", c.num(1))
                .with_tag(ModTag::skill_name(&["Dominating Blow", "Absolution"])),
        ],
        "increases and reductions to companion damage also apply to you" => [
            flag("CompanionDamageAppliesToPlayer"),
        ],
        "increases and reductions to mana regeneration rate also apply to rage regeneration rate" => [
            flag("ManaRegenAppliesToRageRegen"),
        ],
        "increases and reductions to minion attack speed also affects? you" => [
            flag("MinionAttackSpeedAppliesToPlayer"),
            max("ImprovedMinionAttackSpeedAppliesToPlayer", 100.0),
        ],
        "increases and reductions to cast speed apply to attack speed at (%d+)%% of their value" => [
            flag("CastSpeedAppliesToAttacks"),
            max("ImprovedCastSpeedAppliesToAttacks", c.num(1)),
        ],
        "increases and reductions to cast speed apply to attack speed" => [
            flag("CastSpeedAppliesToAttacks"),
            max("ImprovedCastSpeedAppliesToAttacks", 100.0),
        ],
        "increases and reductions to spell damage also apply to attacks" => [
            flag("SpellDamageAppliesToAttacks"),
            max("ImprovedSpellDamageAppliesToAttacks", 100.0),
        ],
        "increases and reductions to spell damage also apply to attacks at (%d+)%% of their value" => [
            flag("SpellDamageAppliesToAttacks"),
            max("ImprovedSpellDamageAppliesToAttacks", c.num(1)),
        ],
        "increases and reductions to spell damage also apply to attacks while wielding a wand" => [
            flag("SpellDamageAppliesToAttacks").with_tag(condition("UsingWand")),
            max("ImprovedSpellDamageAppliesToAttacks", 100.0).with_tag(condition("UsingWand")),
        ],
        "increases and reductions to maximum mana also apply to shock effect at (%d+)%% of their value" => [
            flag("ManaAppliesToShockEffect"),
            max("ImprovedManaAppliesToShockEffect", c.num(1)),
        ],
        "modifiers to claw damage also apply to unarmed" => [flag("ClawDamageAppliesToUnarmed")],
        "modifiers to claw damage also apply to unarmed attack damage" => [
            flag("ClawDamageAppliesToUnarmed"),
        ],
        "modifiers to claw damage also apply to unarmed attack damage with melee skills" => [
            flag("ClawDamageAppliesToUnarmed"),
        ],
        "modifiers to claw attack speed also apply to unarmed" => [
            flag("ClawAttackSpeedAppliesToUnarmed"),
        ],
        "modifiers to claw attack speed also apply to unarmed attack speed" => [
            flag("ClawAttackSpeedAppliesToUnarmed"),
        ],
        "modifiers to claw attack speed also apply to unarmed attack speed with melee skills" => [
            flag("ClawAttackSpeedAppliesToUnarmed"),
        ],
        "modifiers to claw critical hit chance also apply to unarmed" => [
            flag("ClawCritChanceAppliesToUnarmed"),
        ],
        "modifiers to claw critical hit chance also apply to unarmed attack critical hit chance" => [
            flag("ClawCritChanceAppliesToUnarmed"),
        ],
        "modifiers to claw critical hit chance also apply to unarmed critical hit chance with melee skills" => [
            flag("ClawCritChanceAppliesToUnarmed"),
        ],
        "increases and reductions to light radius also apply to accuracy" => [
            flag("LightRadiusAppliesToAccuracy"),
        ],
        "increases and reductions to light radius also apply to area of effect at (%d+)%% of their value" => [
            base("LightRadiusAppliesToAreaOfEffect", c.num(1)),
        ],
        "increases and reductions to light radius also apply to ignite magnitude" => [
            flag("LightRadiusAppliesToIgniteMagnitude"),
        ],
        "increases and reductions to light radius also apply to damage" => [
            flag("LightRadiusAppliesToDamage"),
        ],
        "increases and reductions to cast speed also apply to trap throwing speed" => [
            flag("CastSpeedAppliesToTrapThrowingSpeed"),
        ],
        "spells have %+([%d%.]+) seconds? to total cast time" => [
            base("TotalCastTime", c.num(1)).with_flags(ModFlags::SPELL),
        ],
        "increases and reductions to armour also apply to energy shield recharge rate at (%d+)%% of their value" => [
            flag("ArmourAppliesToEnergyShieldRecharge"),
            max("ImprovedArmourAppliesToEnergyShieldRecharge", c.num(1)),
        ],
        "increases and reductions to projectile speed also apply to damage with bows" => [
            flag("ProjectileSpeedAppliesToBowDamage"),
        ],
        "increases and reductions to mana regeneration rate also apply to energy shield recharge rate" => [
            flag("ManaRegenAppliesToEnergyShieldRecharge"),
        ],
        "modifiers to maximum (%a+) resistance also [ga][rp][ap][nl][ty] ?t?o? maximum (%a+) and (%a+) resistances?" => [
            base(&format!("{}MaxResConvertTo{}", capitalize(c.text(1)), capitalize(c.text(2))), 100.0),
            base(&format!("{}MaxResConvertTo{}", capitalize(c.text(1)), capitalize(c.text(3))), 100.0),
        ],
        "modifiers to (%a+) resistance also [ga][rp][ap][nl][ty] ?t?o? (%a+) and (%a+) resistances? at (%d+)%% of their value" => [
            base(&format!("{}ResConvertTo{}", capitalize(c.text(1)), capitalize(c.text(2))), c.num(4)),
            base(&format!("{}ResConvertTo{}", capitalize(c.text(1)), capitalize(c.text(3))), c.num(4)),
        ],
        "gain (%d+)%% of bow physical damage as extra damage of each element" => [
            base("PhysicalDamageGainAsLightning", c.num(1)).with_flags(ModFlags::BOW),
            base("PhysicalDamageGainAsCold", c.num(1)).with_flags(ModFlags::BOW),
            base("PhysicalDamageGainAsFire", c.num(1)).with_flags(ModFlags::BOW),
        ],
        "gain (%d+)%% of weapon physical damage as extra damage of each element" => [
            base("PhysicalDamageGainAsLightning", c.num(1)).with_flags(ModFlags::WEAPON),
            base("PhysicalDamageGainAsCold", c.num(1)).with_flags(ModFlags::WEAPON),
            base("PhysicalDamageGainAsFire", c.num(1)).with_flags(ModFlags::WEAPON),
        ],
        // Upstream reads the conditions of these modifiers as their flags, so they have none.
        "attacks with this weapon gain (%d+)%% of physical damage as extra damage of each element" => [
            base("PhysicalDamageGainAsLightning", c.num(1)),
            base("PhysicalDamageGainAsCold", c.num(1)),
            base("PhysicalDamageGainAsFire", c.num(1)),
        ],
        "gain (%d+)%% of physical damage as extra (%a+) damage per (%a+) socketed" => [
            base(&format!("PhysicalDamageGainAs{}", capitalize(c.text(2))), c.num(1))
                .with_tag(multiplier(&format!("{}SocketedIn{{SlotName}}", capitalize(c.text(3))))),
        ],
        "gain (%d+)%% of physical damage as each damage types per (%a+) socketed" => [
            base("PhysicalDamageGainAsPhysical", c.num(1))
                .with_tag(multiplier(&format!("{}SocketedIn{{SlotName}}", capitalize(c.text(2))))),
            base("PhysicalDamageGainAsLightning", c.num(1))
                .with_tag(multiplier(&format!("{}SocketedIn{{SlotName}}", capitalize(c.text(2))))),
            base("PhysicalDamageGainAsCold", c.num(1))
                .with_tag(multiplier(&format!("{}SocketedIn{{SlotName}}", capitalize(c.text(2))))),
            base("PhysicalDamageGainAsFire", c.num(1))
                .with_tag(multiplier(&format!("{}SocketedIn{{SlotName}}", capitalize(c.text(2))))),
            base("PhysicalDamageGainAsChaos", c.num(1))
                .with_tag(multiplier(&format!("{}SocketedIn{{SlotName}}", capitalize(c.text(2))))),
        ],
        "gain (%d+)%% of physical damage as extra damage of each element per spirit charge" => [
            base("PhysicalDamageGainAsLightning", c.num(1)).with_tag(multiplier("SpiritCharge")),
            base("PhysicalDamageGainAsCold", c.num(1)).with_tag(multiplier("SpiritCharge")),
            base("PhysicalDamageGainAsFire", c.num(1)).with_tag(multiplier("SpiritCharge")),
        ],
        "gain (%d+)%% of damage as extra damage of all elements" => [
            base("DamageGainAsLightning", c.num(1)),
            base("DamageGainAsCold", c.num(1)),
            base("DamageGainAsFire", c.num(1)),
        ],
        "attacks with this weapon have added (%a+) damage equal to (%d+)%% to (%d+)%% of maximum (%a+)" => [
            base(&format!("{}Min", capitalize(c.text(1))), 1.0)
                .with_tag(percent_stat("Mana", c.num(2)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
            base(&format!("{}Max", capitalize(c.text(1))), 1.0)
                .with_tag(percent_stat("Mana", c.num(3)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "convert (%d+)%% of (%a+) damage of (%a+) skills to (%a+) damage" => {
            convert_damage_of_skills(c)
        },
        "gain (%d+)%% of weapon physical damage as extra damage of an? r?a?n?d?o?m? ?element" => [
            base("PhysicalDamageGainAsRandom", c.num(1)).with_flags(ModFlags::WEAPON),
        ],
        "gain (%d+)%% of physical damage as extra damage of a random element" => [
            base("PhysicalDamageGainAsRandom", c.num(1)),
        ],
        "(%d+)%% chance for hits to deal (%d+)%% of physical damage as extra damage of a random element" => [
            base("PhysicalDamageGainAsRandom", c.num(1) * c.num(2) / 100.0),
        ],
        "gain (%d+)%% of physical damage as a random element if you've cast (.-) in the past (%d+) seconds" => [
            base("PhysicalDamageGainAsRandom", c.num(1))
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(2))))),
        ],
        "gain (%d+)%% of physical damage as extra damage of a random element while you are ignited" => [
            base("PhysicalDamageGainAsRandom", c.num(1)).with_tag(condition("Ignited")),
        ],
        "(%d+)%% of physical damage from hits with this weapon is converted to a random element" => [
            base("PhysicalDamageConvertToRandom", c.num(1)),
        ],
        "(%d+)%% of physical damage converted to a random element" => [
            base("PhysicalDamageConvertToRandom", c.num(1)),
        ],
        "nearby enemies convert (%d+)%% of their (%a+) damage to (%a+)" => [
            enemy(&base(&format!("{}DamageConvertTo{}", capitalize(c.text(2)), capitalize(c.text(3))), c.num(1))),
        ],
        "enemies ignited by you have (%d+)%% of (%a+) damage they deal converted to (%a+)" => [
            enemy(&base(&format!("{}DamageConvertTo{}", capitalize(c.text(2)), capitalize(c.text(3))), c.num(1)).with_tag(condition("Ignited"))),
        ],
        "enemies shocked by you have (%d+)%% of (%a+) damage they deal converted to (%a+)" => [
            enemy(&base(&format!("{}DamageConvertTo{}", capitalize(c.text(2)), capitalize(c.text(3))), c.num(1)).with_tag(condition("Shocked"))),
        ],
        "shield crush and spectral shield throw do not gain added physical damage based on armour or evasion on shield" => [
            flag("Condition:ShieldThrowCrushNoArmourEvasion")
                .with_tag(ModTag::skill_name(&["Spectral Shield Throw", "Shield Crush"])),
        ],
        "shield crush and spectral shield throw gains (%d+) to (%d+) added lightning damage per (%d+) energy shield on shield" => [
            base("LightningMin", c.num(1))
                .with_tag(condition("OffHandAttack"))
                .with_tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(3)))
                .with_tag(ModTag::skill_name(&["Spectral Shield Throw", "Shield Crush"])),
            base("LightningMax", c.num(2))
                .with_tag(condition("OffHandAttack"))
                .with_tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(3)))
                .with_tag(ModTag::skill_name(&["Spectral Shield Throw", "Shield Crush"])),
        ],
        "(%d+)%% of shield crush and spectral shield throw physical damage converted to lightning damage" => [
            base("SkillPhysicalDamageConvertToLightning", c.num(1))
                .with_tag(ModTag::skill_name(&["Spectral Shield Throw", "Shield Crush"])),
        ],
        "(%d+)%% of exsanguinate and reap physical damage converted to fire damage" => [
            base("SkillPhysicalDamageConvertToFire", c.num(1))
                .with_tag(ModTag::skill_name(&["Exsanguinate", "Reap"])),
        ],
        "%-(%d+)%% of toxic rain physical damage converted to chaos damage" => [
            base("SkillPhysicalDamageConvertToChaos", -c.num(1))
                .with_tag(ModTag::skill_name(&["Toxic Rain"])),
        ],
        "cobra lash and venom gyre have %-(%d+)%% of physical damage converted to chaos damage" => [
            base("SkillPhysicalDamageConvertToChaos", -c.num(1))
                .with_tag(ModTag::skill_name(&["Cobra Lash", "Venom Gyre"])),
        ],
        "(%d+)%% of consecrated path and purifying flame fire damage converted to chaos damage" => [
            base("SkillFireDamageConvertToChaos", c.num(1))
                .with_tag(ModTag::skill_name(&["Consecrated Path", "Purifying Flame"])),
        ],
        "(%d+)%% of manabond and stormbind lightning damage converted to cold damage" => [
            base("SkillLightningDamageConvertToCold", c.num(1))
                .with_tag(ModTag::skill_name(&["Manabond", "Stormbind"])),
        ],
        "exsanguinate debuffs deal fire damage per second instead of physical damage per second" => [
            flag("Condition:ExsanguinateDebuffIsFireDamage")
                .with_tag(ModTag::skill_name(&["Exsanguinate"])),
        ],
        "reap debuffs deal fire damage per second instead of physical damage per second" => [
            flag("Condition:ReapDebuffIsFireDamage").with_tag(ModTag::skill_name(&["Reap"])),
        ],
        "convert (%d+)%% of requirements to (%a+)" => [
            flag("AttributeRequirementsConverted"),
            base(&format!("AttributeRequirementsConvertedTo{}", capitalize(c.text(2))), c.num(1)),
        ],
    }
}
