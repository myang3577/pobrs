//! Supports that an item grants, and triggers after spending a resource.

use pob_core::mod_db::{KeywordFlags as KF, ModValue};

use crate::mod_parser::modifier::{ModFields, base, list, skill_data, skill_mod};
use crate::mod_parser::skill_type::{PROJECTILE, SPELL};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{extra_support, trigger_skill, unique_support};
use crate::mod_parser::tag::{skill_type, skills_exact, socketed};

pub(super) static SUPPORTS: &[Special] = &[
    // despite the wording, this can support item granted skills
    (
        "skills socketed in your (.+) are supported by level (%d+) (.+)",
        |c| extra_support(c.text(3), c.num(2), Some(c.text(1)), true),
    ),
    (
        "skills granted by your passive tree are supported by level (%d+) (.+)",
        |c| extra_support(c.text(2), c.num(1), Some("passive tree"), true),
    ),
    (
        "socketed support gems can also support skills from y?o?u?r? ?e?q?u?i?p?p?e?d? ?([%a%s]+)",
        |c| {
            vec![list(
                "LinkedSupport",
                &[(
                    "targetSlotName",
                    ModValue::from(match c.text(1) {
                        "main hand" => "Weapon 1",
                        _ => "Body Armour",
                    }),
                )],
            )]
        },
    ),
    (
        "socketed hex curse skills are triggered by doedre's effigy when summoned",
        |_| vec![unique_support("SupportCursePillarTriggerCurses", 20.0)],
    ),
    (
        "socketed projectile spells have %+([%d%.]+) seconds to cooldown",
        |c| {
            vec![
                base("CooldownRecovery", c.num(1))
                    .tag(socketed())
                    .tag(skill_type(PROJECTILE))
                    .tag(skill_type(SPELL)),
            ]
        },
    ),
    ("trigger level (%d+) (.+) every (%d+) seconds", |c| {
        trigger_skill(c.text(2), c.num(1)).mods()
    }),
    (
        "trigger level (%d+) (.+), (.+) or (.+) every (%d+) seconds",
        |c| {
            (2..=4)
                .flat_map(|i| trigger_skill(c.text(i), c.num(1)).mods())
                .collect()
        },
    ),
    ("offering skills triggered this way also affect you", |_| {
        vec![
            skill_mod(skill_data("buffNotPlayer", ModValue::Bool(false))).tag(skills_exact(&[
                "Bone Offering",
                "Flesh Offering",
                "Spirit Offering",
            ])),
        ]
    }),
    (
        "trigger level (%d+) (.+) after spending a total of (%d+) mana",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level (%d+) (.+) after spending (%d+)%% of your maximum life on spells",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "trigger level %d+ temporal mirage on using a movement attack",
        |_| vec![unique_support("SupportUniqueSuspendInTimeCanUse", 1.0)],
    ),
    ("goreblossom has %+(%d+) maximum blooms?", |c| {
        vec![
            base("Multiplier:GoreblossomBloom", c.num(1)),
            base("Multiplier:GoreblossomMaxBlooms", c.num(1)),
        ]
    }),
    (
        "consumes a void charge to trigger level (%d+) (.+) when you fire arrows",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "consumes a void charge to trigger level (%d+) (.+) when you fire arrows with a non%-triggered skill",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "your hits treat cold resistance as (%d+)%% higher than actual value",
        |c| vec![base("ColdPenetration", -c.num(1)).keywords(KF::HIT)],
    ),
];
