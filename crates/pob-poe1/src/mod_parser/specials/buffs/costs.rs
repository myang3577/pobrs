//! Costs, reservation, and disabled skills.

use pob_core::mod_db::{Mod, ModFlags as MF, ModValue};

use crate::mod_parser::modifier::{ModFields, base, flag, inc, list, skill_data};
use crate::mod_parser::skill_type::{
    AURA, BANNER, BLESSING, HERALD, REMOTE_MINED, SPELL, TRAPPED, TRAVEL, WARCRY,
};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::no_reservation;
use crate::mod_parser::tag::{
    TagFields, cond, not_skill_type, percent_stat, skill_exact, skill_type, skills,
};

use crate::mod_parser::scan::Captures;
pub(super) static COSTS: &[Special] = &[
    // Mahuxotl's Machination Steel Kite Shield
    ("everlasting sacrifice", |_| {
        vec![flag("Condition:EverlastingSacrifice")]
    }),
    // Self hit dmg
    ("take (%d+) (.+) damage when you ignite an enemy", |c| {
        vec![list(
            "EyeOfInnocenceSelfDamage",
            &[
                ("baseDamage", ModValue::Number(c.num(1))),
                ("damageType", ModValue::from(c.text(2))),
            ],
        )]
    }),
    ("(%d+) (.+) damage taken on minion death", |c| {
        vec![list(
            "HeartboundLoopSelfDamage",
            &[
                ("baseDamage", ModValue::Number(c.num(1))),
                ("damageType", ModValue::from(c.text(2))),
            ],
        )]
    }),
    (
        "take (%d+) (.+) damage when herald of thunder hits an enemy",
        |c| {
            vec![list(
                "StormSecretSelfDamage",
                &[
                    ("baseDamage", ModValue::Number(c.num(1))),
                    ("damageType", ModValue::from(c.text(2))),
                ],
            )]
        },
    ),
    ("take (%d+) (.+) damage when you use a skill", |c| {
        vec![list(
            "EnmitysEmbraceSelfDamage",
            &[
                ("baseDamage", ModValue::Number(c.num(1))),
                ("damageType", ModValue::from(c.text(2))),
            ],
        )]
    }),
    (
        "your skills deal you (%d+)%% of mana cost as (.+) damage",
        scolds_bridle,
    ),
    (
        "your skills deal you (%d+)%% of mana spent on upfront skill mana costs as (.+) damage",
        scolds_bridle,
    ),
    (
        "when you attack, take (%d+)%% of life as (.+) damage for each warcry exerting the attack",
        |c| {
            vec![list(
                "EchoesOfCreationSelfDamage",
                &[
                    ("dmgMult", ModValue::Number(c.num(1))),
                    ("damageType", ModValue::from(c.text(2))),
                ],
            )]
        },
    ),
    ("attacks have blood magic", |_| {
        vec![flag("CostLifeInsteadOfMana").flags(MF::ATTACK)]
    }),
    ("attacks cost life instead of mana", |_| {
        vec![flag("CostLifeInsteadOfMana").flags(MF::ATTACK)]
    }),
    (
        "attack skills cost life instead of (%d+)%% of mana cost",
        |c| vec![base("HybridManaAndLifeCost_Life", c.num(1)).flags(MF::ATTACK)],
    ),
    ("skills cost energy shield instead of mana or life", |_| {
        vec![flag("CostESInsteadOfManaOrLife")]
    }),
    (
        "spells have an additional life cost equal to (%d+)%% of your maximum life",
        |c| {
            vec![
                base("LifeCostBase", 1.0)
                    .tag(percent_stat("Life", c.num(1)).floor())
                    .tag(skill_type(SPELL)),
            ]
        },
    ),
    (
        "spells have added spell damage equal to (%d+)%% of physical damage of your equipped two handed weapon",
        |c| {
            vec![
                flag("WeaponPhysAppliesToSpells"),
                base("WeaponPhysAppliesToSpellsPercent", c.num(1))
                    .tag(cond("UsingTwoHandedWeapon")),
            ]
        },
    ),
    ("spells cost %+(%d+)%% of life", |c| {
        vec![
            base("LifeCostBase", 1.0)
                .tag(percent_stat("Life", c.num(1)).floor())
                .tag(skill_type(SPELL)),
        ]
    }),
    ("reserves (%d+)%% of life", |c| {
        vec![base("ExtraLifeReserved", c.num(1))]
    }),
    ("mana reservation of herald skills is always (%d+)%%", |c| {
        vec![
            skill_data("ManaReservationPercentForced", ModValue::Number(c.num(1)))
                .tag(skill_type(HERALD)),
        ]
    }),
    ("([%a%s]+) reserves no mana", |c| {
        no_reservation(c.text(1), &[])
    }),
    ("([%a%s]+) has no reservation", |c| {
        no_reservation(c.text(1), &[])
    }),
    ("([%a%s]+) has no reservation if cast as an aura", |c| {
        no_reservation(c.text(1), &[skill_type(AURA)])
    }),
    ("banner skills reserve no mana", banners_reserve_nothing),
    ("banner skills have no reservation", banners_reserve_nothing),
    ("your aura skills are disabled", |_| {
        vec![flag("DisableSkill").tag(skill_type(AURA))]
    }),
    ("your blessing skills are disabled", |_| {
        vec![flag("DisableSkill").tag(skill_type(BLESSING))]
    }),
    ("your spells are disabled", |_| {
        vec![
            flag("DisableSkill").tag(skill_type(SPELL)),
            flag("ForceEnableCurseApplication"),
        ]
    }),
    ("your warcries are disabled", |_| {
        vec![flag("DisableSkill").tag(skill_type(WARCRY))]
    }),
    ("your travel skills are disabled", |_| {
        vec![flag("DisableSkill").tag(skill_type(TRAVEL))]
    }),
    ("aura skills other than ([%a%s]+) are disabled", |c| {
        vec![
            flag("DisableSkill")
                .tag(skill_type(AURA))
                .tag(not_skill_type(REMOTE_MINED)),
            flag("EnableSkill").tag(skill_exact(c.text(1))),
        ]
    }),
    ("travel skills other than ([%a%s]+) are disabled", |c| {
        vec![
            flag("DisableSkill").tag(skill_type(TRAVEL)),
            flag("EnableSkill").tag(skill_exact(c.text(1))),
        ]
    }),
    ("skills which throw traps have blood magic", |_| {
        vec![flag("CostLifeInsteadOfMana").tag(skill_type(TRAPPED))]
    }),
    ("skills which throw traps cost life instead of mana", |_| {
        vec![flag("CostLifeInsteadOfMana").tag(skill_type(TRAPPED))]
    }),
    (
        "skills gain a base life cost equal to (%d+)%% of base mana cost",
        |c| vec![base("ManaCostAsLifeCost", c.num(1))],
    ),
    (
        "skills gain a base energy shield cost equal to (%d+)%% of base mana cost",
        |c| vec![base("ManaCostAsEnergyShieldCost", c.num(1))],
    ),
    ("skills cost life instead of (%d+)%% of mana cost", |c| {
        vec![base("HybridManaAndLifeCost_Life", c.num(1))]
    }),
    ("(%d+)%% increased cost of arc and crackling lance", |c| {
        vec![inc("Cost", c.num(1)).tag(skills(&["Arc", "Crackling Lance"]))]
    }),
];

fn scolds_bridle(c: &Captures) -> Vec<Mod> {
    vec![list(
        "ScoldsBridleSelfDamage",
        &[
            ("dmgMult", ModValue::Number(c.num(1))),
            ("damageType", ModValue::from(c.text(2))),
        ],
    )]
}

fn banners_reserve_nothing(_: &Captures) -> Vec<Mod> {
    vec![
        skill_data("manaReservationPercent", ModValue::Number(0.0))
            .tag(skill_type(BANNER))
            .tag(not_skill_type(BLESSING)),
        skill_data("lifeReservationPercent", ModValue::Number(0.0))
            .tag(skill_type(BANNER))
            .tag(not_skill_type(BLESSING)),
    ]
}
