//! Auras, banners, and links.

use pob_core::mod_db::{ModFlags as MF, ModTag};

use crate::mod_parser::modifier::{ModFields, base, flag, inc, minion, more, skill_mod, wrapped};
use crate::mod_parser::skill_type::{APPLIES_CURSE, AURA, BANNER, LINK};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    cond, global_effect, global_unscalable, mult, mult_at_least, not_skill_type, skill_exact,
    skill_type,
};

pub(super) static AURAS: &[Special] = &[
    (
        "auras from your skills which affect allies also affect enemies",
        |_| vec![flag("AurasAffectEnemies")],
    ),
    (
        "aura buffs from skills have (%d+)%% increased effect on you for each herald affecting you",
        |c| vec![inc("SkillAuraEffectOnSelf", c.num(1)).tag(mult("Herald"))],
    ),
    (
        "(%d+)%% increased defences while you have at least four linked targets",
        |c| vec![inc("Defences", c.num(1)).tag(mult_at_least("LinkedTargets", 4.0))],
    ),
    (
        "your movement speed is equal to the highest movement speed among linked players",
        |_| {
            vec![
                flag("MovementSpeedEqualHighestLinkedPlayers")
                    .tag(mult_at_least("LinkedTargets", 1.0)),
            ]
        },
    ),
    (
        "(%d+)%% increased movement speed while you have at least two linked targets",
        |c| vec![inc("MovementSpeed", c.num(1)).tag(mult_at_least("LinkedTargets", 2.0))],
    ),
    (
        "link skills have (%d+)%% increased buff effect if you have linked to a target recently",
        |c| {
            vec![
                inc("BuffEffect", c.num(1))
                    .tag(skill_type(LINK))
                    .tag(cond("LinkedRecently")),
            ]
        },
    ),
    ("link skills can target damageable minions", |_| {
        vec![flag("Condition:CanLinkToMinions").tag(cond("HaveDamageableMinion"))]
    }),
    ("your linked minions take (%d+)%% less damage", |c| {
        vec![minion(
            more("DamageTaken", -c.num(1)).tag(cond("AffectedByLink")),
        )]
    }),
    (
        "curses are inflicted on you instead of linked targets",
        |_| vec![wrapped("ExtraLinkEffect", flag("CurseImmune"))],
    ),
    (
        "elemental ailments are inflicted on you instead of linked targets",
        |_| vec![wrapped("ExtraLinkEffect", flag("ElementalAilmentImmune"))],
    ),
    (
        "non%-unique utility flasks you use apply to linked targets",
        |_| {
            vec![wrapped(
                "ExtraLinkEffect",
                flag("ParentNonUniqueFlasksAppliedToYou").tag(global_unscalable()),
            )]
        },
    ),
    (
        "non%-curse auras from your skills only apply to you and linked targets",
        |_| {
            vec![
                flag("SelfAurasAffectYouAndLinkedTarget")
                    .tag(skill_type(AURA))
                    .tag(not_skill_type(APPLIES_CURSE)),
            ]
        },
    ),
    (
        "linked targets always count as in range of non%-curse auras from your skills",
        |_| Vec::new(),
    ),
    ("gain unholy might on block for (%d) seconds", |_| {
        vec![
            flag("Condition:UnholyMight").tag(cond("BlockedRecently")),
            flag("Condition:CanWither").tag(cond("BlockedRecently")),
        ]
    }),
    (
        "placed banners also grant (%d+)%% increased attack damage to you and allies",
        |c| {
            vec![
                wrapped("ExtraAuraEffect", inc("Damage", c.num(1)).flags(MF::ATTACK))
                    .tag(cond("BannerPlanted"))
                    .tag(skill_type(BANNER)),
            ]
        },
    ),
    (
        "banners also cause enemies to take (%d+)%% increased damage",
        |c| {
            vec![
                wrapped(
                    "ExtraAuraDebuffEffect",
                    inc("DamageTaken", c.num(1))
                        .tag([global_effect("AuraDebuff", ""), ModTag::Unscalable]),
                )
                .tag([cond("BannerPlanted"), skill_type(BANNER)]),
            ]
        },
    ),
    (
        "dread banner grants an additional %+(%d+) to maximum fortification when placing the banner",
        |c| {
            vec![
                skill_mod(base("MaximumFortification", c.num(1)).tag(global_effect("Buff", "")))
                    .tag(cond("BannerPlanted"))
                    .tag(skill_exact("Dread Banner")),
            ]
        },
    ),
    ("hexes you inflict have ([%+%-]%d+) to maximum doom", |c| {
        vec![base("MaxDoom", c.num(1))]
    }),
    (
        "herald of thunder's storms hit enemies with (%d+)%% increased frequency",
        |c| vec![inc("HeraldStormFrequency", c.num(1))],
    ),
    ("storms hit enemies with (%d+)%% increased frequency", |c| {
        vec![inc("HeraldStormFrequency", c.num(1))]
    }),
];
