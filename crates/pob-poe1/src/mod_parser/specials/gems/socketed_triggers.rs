//! Socketed skills that the item triggers.

use pob_core::mod_db::Mod;

use crate::mod_parser::modifier::base;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::unique_support;

use crate::mod_parser::scan::Captures;
pub(super) static SOCKETED_TRIGGERS: &[Special] = &[
    (
        "trigger a socketed spell when you attack with this weapon, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportTriggerSpellOnAttack", 1.0)],
    ),
    ("trigger a socketed spell when you use a skill", |_| {
        vec![unique_support("SupportTriggerSpellOnSkillUse", 1.0)]
    }),
    (
        "trigger a socketed spell when you use a skill, with a (%d+) second cooldown",
        |_| vec![unique_support("SupportTriggerSpellOnSkillUse", 1.0)],
    ),
    (
        "trigger a socketed spell when you use a skill, with a (%d+) second cooldown and (%d+)%% more cost",
        |_| vec![unique_support("SupportTriggerSpellOnSkillUse", 1.0)],
    ),
    ("trigger socketed spells when you focus", |_| {
        vec![unique_support("SupportTriggerSpellFromHelmet", 1.0)]
    }),
    (
        "trigger socketed spells when you focus, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportTriggerSpellFromHelmet", 1.0)],
    ),
    (
        "trigger a socketed spell when you attack with a bow",
        |_| vec![unique_support("SupportTriggerSpellOnBowAttack", 1.0)],
    ),
    (
        "trigger a socketed spell when you attack with a bow, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportTriggerSpellOnBowAttack", 1.0)],
    ),
    (
        "trigger a socketed bow skill when you attack with a bow",
        |_| vec![unique_support("SupportTriggerBowSkillOnBowAttack", 1.0)],
    ),
    (
        "trigger a socketed bow skill when you attack with a bow, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportTriggerBowSkillOnBowAttack", 1.0)],
    ),
    (
        "trigger a socketed bow skill when you cast a spell while wielding a bow",
        |_| vec![unique_support("SupportTriggerBowSkillOnBowAttack", 1.0)],
    ),
    (
        "(%d+)%% chance to trigger socketed spell on kill, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportTriggerSpellOnKill", 1.0)],
    ),
    (
        "(%d+)%% chance to [c?t?][a?r?][s?i?][t?g?]g?e?r? socketed spells when you spend at least (%d+) mana to use a skill",
        kitavas_thirst,
    ),
    (
        "(%d+)%% chance to [c?t?][a?r?][s?i?][t?g?]g?e?r? socketed spells when you spend at least (%d+) mana on an upfront cost to use or trigger a skill, with a ([%d%.]+) second cooldown",
        kitavas_thirst,
    ),
    (
        "(%d+)%% chance to [c?t?][a?r?][s?i?][t?g?]g?e?r? socketed spells when you spend at least (%d+) life on an upfront cost to use or trigger a skill, with a ([%d%.]+) second cooldown",
        |c| {
            vec![
                base("FoulbornKitavaTriggerChance", c.num(1)),
                base("FoulbornKitavaRequiredLifeCost", c.num(2)),
                unique_support("SupportCastOnLifeSpent", 1.0),
            ]
        },
    ),
    (
        "trigger a socketed fire spell on hit, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportTriggerFireSpellOnHit", 1.0)],
    ),
    (
        "trigger a socketed elemental spell on block, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportTriggerElementalSpellOnBlock", 1.0)],
    ),
    (
        "trigger a socketed spell when you block, with a ([%d%.]+) second cooldown",
        |_| {
            vec![unique_support(
                "SupportUniqueVirulenceSpellsCastOnBlock",
                1.0,
            )]
        },
    ),
    (
        "(%d+)%% chance to cast a? ?socketed lightning spells? on hit",
        |_| {
            vec![unique_support(
                "SupportUniqueMjolnerLightningSpellsCastOnHit",
                1.0,
            )]
        },
    ),
    ("cast a socketed lightning spell on hit", |_| {
        vec![unique_support(
            "SupportUniqueMjolnerLightningSpellsCastOnHit",
            1.0,
        )]
    }),
    ("trigger a socketed lightning spell on hit", |_| {
        vec![unique_support(
            "SupportUniqueMjolnerLightningSpellsCastOnHit",
            1.0,
        )]
    }),
    (
        "trigger a socketed lightning spell on hit, with a ([%d%.]+) second cooldown",
        |_| {
            vec![unique_support(
                "SupportUniqueMjolnerLightningSpellsCastOnHit",
                1.0,
            )]
        },
    ),
    (
        "trigger a socketed spell when a hit from this weapon freezes a target, with a ([%d%.]+) second cooldown",
        |_| {
            vec![unique_support(
                "SupportTriggerSpellOnBowAttackFreezeHit",
                1.0,
            )]
        },
    ),
    (
        "trigger a socketed spell on unarmed melee critical strike, with a ([%d%.]+) second cooldown",
        |_| {
            vec![unique_support(
                "SupportTriggerSpellOnUnarmedMeleeCriticalHit",
                1.0,
            )]
        },
    ),
    (
        "[ct][ar][si][tg]g?e?r? a socketed cold s[pk][ei]ll on melee critical strike",
        |_| {
            vec![unique_support(
                "SupportUniqueCosprisMaliceColdSpellsCastOnMeleeCriticalStrike",
                1.0,
            )]
        },
    ),
    (
        "[ct][ar][si][tg]g?e?r? a socketed cold s[pk][ei]ll on melee critical strike, with a ([%d%.]+) second cooldown",
        |_| {
            vec![unique_support(
                "SupportUniqueCosprisMaliceColdSpellsCastOnMeleeCriticalStrike",
                1.0,
            )]
        },
    ),
    (
        "you cannot cast socketed hex curse skills inflict socketed hexes on enemies that trigger your traps",
        |_| vec![unique_support("SupportCurseOnTrapTriggered", 1.0)],
    ),
    (
        "trigger socketed curse spell when you cast a curse spell, with a ([%d%.]+) second cooldown",
        |_| vec![unique_support("SupportUniqueCastCurseOnCurse", 1.0)],
    ),
];

fn kitavas_thirst(c: &Captures) -> Vec<Mod> {
    vec![
        base("KitavaTriggerChance", c.num(1)),
        base("KitavaRequiredManaCost", c.num(2)),
        unique_support("SupportCastOnManaSpent", 1.0),
    ]
}
