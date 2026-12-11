//! Damage conversion.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, max};
use crate::mod_parser::skill_type::RETALIATION;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::converted;
use crate::mod_parser::tag::{
    TagFields, cond, mult, mult_at_least, per_stat, skill, skill_exact, skill_type, skills,
    skills_exact, socketed_in,
};
use crate::mod_parser::text::{pascal, title};

pub(super) static CONVERSION: &[Special] = &[
    // Conversion
    (
        "increases and reductions to minion damage also affects? you",
        |_| vec![flag("MinionDamageAppliesToPlayer")],
    ),
    (
        "increases and reductions to minion damage also affects? you at (%d+)%% of their value",
        |c| {
            vec![
                flag("MinionDamageAppliesToPlayer"),
                max("ImprovedMinionDamageAppliesToPlayer", c.num(1)),
            ]
        },
    ),
    (
        "increases and reductions to minion damage also affect dominating blow and absolution at (%d+)%% of their value",
        |c| {
            vec![
                flag("MinionDamageAppliesToPlayer").tag(skills(&["Dominating Blow", "Absolution"])),
                max("ImprovedMinionDamageAppliesToPlayer", c.num(1))
                    .tag(skills(&["Dominating Blow", "Absolution"])),
            ]
        },
    ),
    (
        "increases and reductions to minion attack speed also affects? you",
        |_| vec![flag("MinionAttackSpeedAppliesToPlayer")],
    ),
    (
        "increases and reductions to minion cast speed also affects? you",
        |_| vec![flag("MinionCastSpeedAppliesToPlayer")],
    ),
    (
        "increases and reductions to minion maximum life also apply to you at (%d+)%% of their value",
        |c| {
            vec![
                flag("MinionLifeAppliesToPlayer"),
                max("ImprovedMinionLifeAppliesToPlayer", c.num(1)),
            ]
        },
    ),
    (
        "increases and reductions to cast speed apply to attack speed at (%d+)%% of their value",
        |c| {
            vec![
                flag("CastSpeedAppliesToAttacks"),
                max("ImprovedCastSpeedAppliesToAttacks", c.num(1)),
            ]
        },
    ),
    (
        "increases and reductions to cast speed apply to attack speed",
        |_| vec![flag("CastSpeedAppliesToAttacks")],
    ),
    (
        "increases and reductions to spell damage also apply to attacks",
        |_| vec![flag("SpellDamageAppliesToAttacks")],
    ),
    (
        "increases and reductions to your evasion rating also apply to your spell damage",
        |_| vec![flag("EvasionAppliesToSpellDamage")],
    ),
    ("arcane might", |_| {
        vec![flag("SpellDamageAppliesToAttacks")]
    }),
    ("(%d+)%% arcane might", |c| {
        vec![
            flag("SpellDamageAppliesToAttacks"),
            max("ImprovedSpellDamageAppliesToAttacks", c.num(1)),
        ]
    }),
    ("attacks have (%d+)%% arcane might", |c| {
        vec![
            flag("SpellDamageAppliesToAttacks"),
            max("ImprovedSpellDamageAppliesToAttacks", c.num(1)),
        ]
    }),
    (
        "attacks have (%d+)%% arcane might while wielding a wand",
        |c| {
            vec![
                flag("SpellDamageAppliesToAttacks").tag(cond("UsingWand")),
                max("ImprovedSpellDamageAppliesToAttacks", c.num(1)).tag(cond("UsingWand")),
            ]
        },
    ),
    ("retaliation skills have (%d+)%% arcane might", |c| {
        vec![
            flag("SpellDamageAppliesToAttacks").tag(skill_type(RETALIATION)),
            max("ImprovedSpellDamageAppliesToAttacks", c.num(1)).tag(skill_type(RETALIATION)),
        ]
    }),
    ("attacks have arcane might while wielding a wand", |_| {
        vec![flag("SpellDamageAppliesToAttacks").tag(cond("UsingWand"))]
    }),
    (
        "increases and reductions to spell damage also apply to attacks at (%d+)%% of their value",
        |c| {
            vec![
                flag("SpellDamageAppliesToAttacks"),
                max("ImprovedSpellDamageAppliesToAttacks", c.num(1)),
            ]
        },
    ),
    (
        "increases and reductions to spell damage also apply to attack damage with retaliation skills at (%d+)%% of their value",
        |c| {
            vec![
                flag("SpellDamageAppliesToAttacks").tag(skill_type(RETALIATION)),
                max("ImprovedSpellDamageAppliesToAttacks", c.num(1)).tag(skill_type(RETALIATION)),
            ]
        },
    ),
    (
        "increases and reductions to spell damage also apply to attacks while wielding a wand",
        |_| vec![flag("SpellDamageAppliesToAttacks").tag(cond("UsingWand"))],
    ),
    (
        "increases and reductions to maximum mana also apply to shock effect at (%d+)%% of their value",
        |c| {
            vec![
                flag("ManaAppliesToShockEffect"),
                max("ImprovedManaAppliesToShockEffect", c.num(1)),
            ]
        },
    ),
    (
        "increases and reductions to (%a+) damage also apply to effect of auras from (%a+) skills at (%d+)%% of their value, up to a maximum of (%d+)%%",
        |c| {
            vec![
                flag(&format!(
                    "{}DamageAppliesTo{}AuraEffect",
                    title(c.text(1)),
                    title(c.text(2))
                )),
                base(
                    &format!(
                        "Improved{}DamageAppliesTo{}AuraEffect",
                        title(c.text(1)),
                        title(c.text(2))
                    ),
                    c.num(3),
                ),
                max(
                    &format!(
                        "{}DamageAppliesTo{}AuraEffectLimit",
                        title(c.text(1)),
                        title(c.text(2))
                    ),
                    c.num(4),
                ),
            ]
        },
    ),
    ("modifiers to claw damage also apply to unarmed", |_| {
        vec![flag("ClawDamageAppliesToUnarmed")]
    }),
    (
        "modifiers to claw damage also apply to unarmed attack damage",
        |_| vec![flag("ClawDamageAppliesToUnarmed")],
    ),
    (
        "modifiers to claw damage also apply to unarmed attack damage with melee skills",
        |_| vec![flag("ClawDamageAppliesToUnarmed")],
    ),
    (
        "modifiers to claw attack speed also apply to unarmed",
        |_| vec![flag("ClawAttackSpeedAppliesToUnarmed")],
    ),
    (
        "modifiers to claw attack speed also apply to unarmed attack speed",
        |_| vec![flag("ClawAttackSpeedAppliesToUnarmed")],
    ),
    (
        "modifiers to claw attack speed also apply to unarmed attack speed with melee skills",
        |_| vec![flag("ClawAttackSpeedAppliesToUnarmed")],
    ),
    (
        "can attack as though using a claw while main hand is empty",
        |_| vec![flag("CanAttackAsClawUnarmed")],
    ),
    (
        "modifiers to claw critical strike chance also apply to unarmed",
        |_| vec![flag("ClawCritChanceAppliesToUnarmed")],
    ),
    (
        "modifiers to claw critical strike chance also apply to unarmed attack critical strike chance",
        |_| vec![flag("ClawCritChanceAppliesToUnarmed")],
    ),
    (
        "modifiers to claw critical strike chance also apply to unarmed critical strike chance with melee skills",
        |_| vec![flag("ClawCritChanceAppliesToUnarmed")],
    ),
    (
        "increases and reductions to light radius also apply to life regeneration rate at (%d+)%% value",
        |c| vec![max("LightRadiusAppliesToLifeRegen", c.num(1))],
    ),
    (
        "increases and reductions to mana regeneration rate also apply to energy shield recharge rate at (%d+)%% of their value",
        |c| vec![max("ManaRegenAppliesToEnergyShieldRecharge", c.num(1))],
    ),
    (
        "skills socketed in equipped boots have (%d+)%% increased mana cost efficiency",
        |c| vec![inc("ManaCostEfficiency", c.num(1)).tag(socketed_in("Boots"))],
    ),
    (
        "increases and reductions to light radius also apply to accuracy",
        |_| vec![flag("LightRadiusAppliesToAccuracy")],
    ),
    (
        "increases and reductions to light radius also apply to area of effect at 50%% of their value",
        |_| vec![flag("LightRadiusAppliesToAreaOfEffect")],
    ),
    (
        "increases and reductions to light radius also apply to damage",
        |_| vec![flag("LightRadiusAppliesToDamage")],
    ),
    (
        "increases and reductions to cast speed also apply to trap throwing speed",
        |_| vec![flag("CastSpeedAppliesToTrapThrowingSpeed")],
    ),
    (
        "increases and reductions to armour also apply to energy shield recharge rate at (%d+)%% of their value",
        |c| {
            vec![
                flag("ArmourAppliesToEnergyShieldRecharge"),
                max("ImprovedArmourAppliesToEnergyShieldRecharge", c.num(1)),
            ]
        },
    ),
    (
        "increases and reductions to projectile speed also apply to damage with bows",
        |_| vec![flag("ProjectileSpeedAppliesToBowDamage")],
    ),
    (
        "modifiers to maximum (%a+) resistance also apply to maximum (%a+) and (%a+) resistances",
        |c| {
            vec![
                base(
                    &format!("{}MaxResConvertTo{}", title(c.text(1)), title(c.text(2))),
                    100.0,
                ),
                base(
                    &format!("{}MaxResConvertTo{}", title(c.text(1)), title(c.text(3))),
                    100.0,
                ),
            ]
        },
    ),
    (
        "modifiers to (%a+) resistance also apply to (%a+) and (%a+) resistances at (%d+)%% of their value",
        |c| {
            vec![
                base(
                    &format!("{}ResConvertTo{}", title(c.text(1)), title(c.text(2))),
                    c.num(4),
                ),
                base(
                    &format!("{}ResConvertTo{}", title(c.text(1)), title(c.text(3))),
                    c.num(4),
                ),
            ]
        },
    ),
    (
        "gain (%d+)%% of bow physical damage as extra damage of each element",
        |c| {
            vec![
                base("PhysicalDamageGainAsLightning", c.num(1)).flags(MF::BOW),
                base("PhysicalDamageGainAsCold", c.num(1)).flags(MF::BOW),
                base("PhysicalDamageGainAsFire", c.num(1)).flags(MF::BOW),
            ]
        },
    ),
    (
        "gain (%d+)%% of weapon physical damage as extra damage of each element",
        |c| {
            vec![
                base("PhysicalDamageGainAsLightning", c.num(1)).flags(MF::WEAPON),
                base("PhysicalDamageGainAsCold", c.num(1)).flags(MF::WEAPON),
                base("PhysicalDamageGainAsFire", c.num(1)).flags(MF::WEAPON),
            ]
        },
    ),
    (
        "gain (%d+)%% of physical damage as extra damage of each element per spirit charge",
        |c| {
            vec![
                base("PhysicalDamageGainAsLightning", c.num(1)).tag(mult("SpiritCharge")),
                base("PhysicalDamageGainAsCold", c.num(1)).tag(mult("SpiritCharge")),
                base("PhysicalDamageGainAsFire", c.num(1)).tag(mult("SpiritCharge")),
            ]
        },
    ),
    (
        "gain (%d+)%% of physical damage as extra damage of each element if (%d+) (%a+) items are equipped",
        |c| {
            vec![
                base("PhysicalDamageGainAsLightning", c.num(1)).tag(mult_at_least(
                    &format!("{}Item", title(c.text(3))),
                    c.num(2),
                )),
                base("PhysicalDamageGainAsCold", c.num(1)).tag(mult_at_least(
                    &format!("{}Item", title(c.text(3))),
                    c.num(2),
                )),
                base("PhysicalDamageGainAsFire", c.num(1)).tag(mult_at_least(
                    &format!("{}Item", title(c.text(3))),
                    c.num(2),
                )),
            ]
        },
    ),
    (
        "gain (%d+)%% of weapon physical damage as extra damage of an? r?a?n?d?o?m? ?element",
        |c| vec![base("PhysicalDamageGainAsRandom", c.num(1)).flags(MF::WEAPON)],
    ),
    (
        "gain (%d+)%% of physical damage as extra damage of a random element",
        |c| vec![base("PhysicalDamageGainAsRandom", c.num(1))],
    ),
    (
        "(%d+)%% chance for hits to deal (%d+)%% of physical damage as extra damage of a random element",
        |c| {
            vec![base(
                "PhysicalDamageGainAsRandom",
                c.num(1) * c.num(2) / 100.0,
            )]
        },
    ),
    (
        "gain (%d+)%% of physical damage as a random element if you've cast (.-) in the past (%d+) seconds",
        |c| {
            vec![
                base("PhysicalDamageGainAsRandom", c.num(1))
                    .tag(cond(&format!("SelfCast{}", pascal(c.text(2))))),
            ]
        },
    ),
    (
        "gain (%d+)%% of physical damage as extra damage of a random element while you are ignited",
        |c| vec![base("PhysicalDamageGainAsRandom", c.num(1)).tag(cond("Ignited"))],
    ),
    (
        "(%d+)%% of physical damage from hits with this weapon is converted to a random element",
        |c| vec![base("PhysicalDamageConvertToRandom", c.num(1)).tag(cond("{Hand}Attack"))],
    ),
    (
        "(%d+)%% of physical damage converted to a random element",
        |c| vec![base("PhysicalDamageConvertToRandom", c.num(1))],
    ),
    (
        "nearby enemies convert (%d+)%% of their (%a+) damage to (%a+)",
        |c| vec![enemy(converted(c.text(2), c.text(3), c.num(1)))],
    ),
    (
        "enemies ignited by you have (%d+)%% of (%a+) damage they deal converted to (%a+)",
        |c| {
            vec![enemy(
                converted(c.text(2), c.text(3), c.num(1)).tag(cond("Ignited")),
            )]
        },
    ),
    (
        "enemies shocked by you have (%d+)%% of (%a+) damage they deal converted to (%a+)",
        |c| {
            vec![enemy(
                converted(c.text(2), c.text(3), c.num(1)).tag(cond("Shocked")),
            )]
        },
    ),
    (
        "enemies poisoned by you have (%d+)%% of (%a+) damage they deal converted to (%a+)",
        |c| {
            vec![enemy(
                converted(c.text(2), c.text(3), c.num(1)).tag(cond("Poisoned")),
            )]
        },
    ),
    (
        "shield crush and spectral shield throw do not gain added physical damage based on armour or evasion on shield",
        |_| {
            vec![
                flag("Condition:ShieldThrowCrushNoArmourEvasion")
                    .tag(skills(&["Spectral Shield Throw", "Shield Crush"])),
            ]
        },
    ),
    (
        "shield crush and spectral shield throw gains (%d+) to (%d+) added lightning damage per (%d+) energy shield on shield",
        |c| {
            vec![
                base("LightningMin", c.num(1))
                    .tag(cond("OffHandAttack"))
                    .tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(3)))
                    .tag(skills(&["Spectral Shield Throw", "Shield Crush"])),
                base("LightningMax", c.num(2))
                    .tag(cond("OffHandAttack"))
                    .tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(3)))
                    .tag(skills(&["Spectral Shield Throw", "Shield Crush"])),
            ]
        },
    ),
    (
        "(%d+)%% of shield crush and spectral shield throw physical damage converted to lightning damage",
        |c| {
            vec![
                base("SkillPhysicalDamageConvertToLightning", c.num(1))
                    .tag(skills(&["Spectral Shield Throw", "Shield Crush"])),
            ]
        },
    ),
    (
        "(%d+)%% of exsanguinate and reap physical damage converted to fire damage",
        |c| {
            vec![
                base("SkillPhysicalDamageConvertToFire", c.num(1))
                    .tag(skills(&["Exsanguinate", "Reap"])),
            ]
        },
    ),
    (
        "%-(%d+)%% of toxic rain physical damage converted to chaos damage",
        |c| vec![base("SkillPhysicalDamageConvertToChaos", -c.num(1)).tag(skill("Toxic Rain"))],
    ),
    (
        "cobra lash and venom gyre have %-(%d+)%% of physical damage converted to chaos damage",
        |c| {
            vec![
                base("SkillPhysicalDamageConvertToChaos", -c.num(1))
                    .tag(skills_exact(&["Cobra Lash", "Venom Gyre"])),
            ]
        },
    ),
    (
        "(%d+)%% of consecrated path and purifying flame fire damage converted to chaos damage",
        |c| {
            vec![
                base("SkillFireDamageConvertToChaos", c.num(1))
                    .tag(skills(&["Consecrated Path", "Purifying Flame"])),
            ]
        },
    ),
    (
        "(%d+)%% of manabond and stormbind lightning damage converted to cold damage",
        |c| {
            vec![
                base("SkillLightningDamageConvertToCold", c.num(1))
                    .tag(skills(&["Manabond", "Stormbind"])),
            ]
        },
    ),
    (
        "exsanguinate debuffs deal fire damage per second instead of physical damage per second",
        |_| vec![flag("Condition:ExsanguinateDebuffIsFireDamage").tag(skill("Exsanguinate"))],
    ),
    (
        "reap debuffs deal fire damage per second instead of physical damage per second",
        |_| vec![flag("Condition:ReapDebuffIsFireDamage").tag(skill_exact("Reap"))],
    ),
];
