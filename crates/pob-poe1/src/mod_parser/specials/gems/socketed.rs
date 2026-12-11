//! Modifiers of socketed gems.

use pob_core::mod_db::{Mod, ModFlags as MF, ModValue};

use crate::mod_parser::modifier::{ModFields, base, flag, list, more, skill_mod, text_list};
use crate::mod_parser::scan::Captures;
use crate::mod_parser::skill_type::{TRIGGERABLE, VAAL};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{
    gem_property, red_group_keystone, scaled_gem_property, socket_property, unique_support,
};
use crate::mod_parser::tag::{
    TagFields, cond, mult, mult_at_least, mult_equals, skill_type, socketed,
};
use crate::mod_parser::text::title;

pub(super) static SOCKETED: &[Special] = &[
    // Socketed gem modifiers
    ("([%+%-]%d+) to level of socketed gems", |c| {
        vec![gem_property("all", "level", c.num(1)).tag(socketed())]
    }),
    (
        "([%+%-]%d+)%%? to (%a+) of socketed ?([%a%- ]*) gems",
        |c| {
            vec![
                gem_property(
                    match c.text(3) {
                        "" => "all",
                        kind => kind,
                    },
                    c.text(2),
                    c.num(1),
                )
                .tag(socketed()),
            ]
        },
    ),
    (
        "([%+%-]%d+) to level of socketed skill gems per socketed gem",
        |c| {
            vec![
                scaled_gem_property("grants_active_skill", "level", c.num(1))
                    .tag(socketed())
                    .tag(mult("SocketedGemsIn{SlotName}")),
            ]
        },
    ),
    ("([%+%-]%d+)%% to quality of all skill gems", |c| {
        vec![scaled_gem_property(
            "grants_active_skill",
            "quality",
            c.num(1),
        )]
    }),
    (
        "([%+%-]%d+) to level of all elemental skill gems if the stars are aligned",
        |c| {
            vec![
                scaled_gem_property("elemental grants_active_skill", "level", c.num(1))
                    .tag(cond("StarsAreAligned")),
            ]
        },
    ),
    (
        "([%+%-]%d+) to level of all elemental support gems if the stars are aligned",
        |c| {
            vec![
                scaled_gem_property("elemental support", "level", c.num(1))
                    .tag(cond("StarsAreAligned")),
            ]
        },
    ),
    (
        "([%+%-]%d+) to level of socketed active skill gems per (%d+) player levels",
        socketed_level_per_player_level,
    ),
    (
        "([%+%-]%d+) to level of all (%a+) skill gems if (%d+) (%a+) items are equipped",
        level_with_influenced_items,
    ),
    (
        "([%+%-]%d+) to level of all (%a+) skill gems if a?t? ?l?e?a?s?t? ?(%d+) (%a+) (%a+) items are equipped",
        |c| {
            vec![
                scaled_gem_property(
                    &format!("{} grants_active_skill", c.text(2)),
                    "level",
                    c.num(1),
                )
                .tag(mult_at_least(
                    &format!("{}{}Item", title(c.text(4)), title(c.text(5))),
                    c.num(3),
                )),
            ]
        },
    ),
    (
        "([%+%-]%d+) to level of all ?([%a%- ]*) support gems if (%d+) (%a+) items are equipped",
        level_with_influenced_items,
    ),
    (
        "([%+%-]%d+) to level of socketed skill gems per (%d+) player levels",
        socketed_level_per_player_level,
    ),
    (
        "([%+%-]%d+) to level of socketed gems while there is a single gem socketed in this item",
        |c| {
            vec![
                gem_property("all", "level", c.num(1))
                    .tag(socketed())
                    .tag(mult_equals("SocketedGemsIn{SlotName}", 1.0)),
            ]
        },
    ),
    ("socketed gems fire an additional projectile", |_| {
        vec![skill_mod(base("ProjectileCount", 1.0)).tag(socketed())]
    }),
    ("socketed gems fire (%d+) additional projectiles", |c| {
        vec![skill_mod(base("ProjectileCount", c.num(1))).tag(socketed())]
    }),
    ("socketed gems reserve no mana", |_| {
        vec![more("ManaReserved", -100.0).tag(socketed())]
    }),
    ("socketed gems have no reservation", |_| {
        vec![more("Reserved", -100.0).tag(socketed())]
    }),
    (
        "socketed gems deal (%d+)%% more damage per socketed skill gem",
        |c| {
            vec![
                skill_mod(more("Damage", c.num(1)))
                    .tag(socketed())
                    .tag(mult("SocketedSkillGemsIn{SlotName}")),
            ]
        },
    ),
    ("socketed support gems have no effect", |_| {
        vec![flag("SocketedSupportGemsHaveNoEffect").tag(socketed())]
    }),
    ("socketed skill gems get a (%d+)%% mana multiplier", |c| {
        vec![skill_mod(more("SupportManaMultiplier", c.num(1) - 100.0)).tag(socketed())]
    }),
    (
        "socketed skill gems get a (%d+)%% cost & reservation multiplier",
        |c| vec![skill_mod(more("SupportManaMultiplier", c.num(1) - 100.0)).tag(socketed())],
    ),
    ("socketed gems have blood magic", |_| {
        vec![unique_support("SupportBloodMagicUniquePrismGuardian", 1.0)]
    }),
    (
        "socketed gems cost and reserve life instead of mana",
        |_| vec![unique_support("SupportBloodMagicUniquePrismGuardian", 1.0)],
    ),
    ("socketed gems have elemental equilibrium", |_| {
        vec![text_list("Keystone", "Elemental Equilibrium")]
    }),
    ("socketed gems have secrets of suffering", |_| {
        vec![
            flag("CannotIgnite").tag(socketed()),
            flag("CannotChill").tag(socketed()),
            flag("CannotFreeze").tag(socketed()),
            flag("CannotShock").tag(socketed()),
            flag("CritAlwaysAltAilments").tag(socketed()),
        ]
    }),
    ("socketed skills deal double damage", |_| {
        vec![skill_mod(base("DoubleDamageChance", 100.0)).tag(socketed())]
    }),
    (
        "socketed gems gain (%d+)%% of physical damage as extra lightning damage",
        |c| vec![skill_mod(base("PhysicalDamageGainAsLightning", c.num(1))).tag(socketed())],
    ),
    (
        "socketed red gems get (%d+)%% physical damage as extra fire damage",
        |c| {
            vec![
                skill_mod(base("PhysicalDamageGainAsFire", c.num(1)))
                    .tag(socketed().keyword("strength")),
            ]
        },
    ),
    (
        "socketed non%-channelling bow skills are triggered by snipe",
        |_| Vec::new(),
    ),
    ("grants level (%d+) snipe skill", |c| {
        vec![
            list(
                "ExtraSkill",
                &[
                    ("skillId", ModValue::from("Snipe")),
                    ("level", ModValue::Number(c.num(1))),
                ],
            ),
            unique_support("ChannelledSnipeSupport", c.num(1)),
        ]
    }),
    (
        "socketed triggered bow skills deal (%d+)%% less damage",
        |c| {
            vec![
                skill_mod(more("Damage", -c.num(1)))
                    .tag(socketed().keyword("bow"))
                    .tag(skill_type(TRIGGERABLE)),
            ]
        },
    ),
    (
        "socketed vaal skills require (%d+)%% less souls per use",
        |c| {
            vec![
                skill_mod(more("SoulCost", -c.num(1)))
                    .tag(socketed())
                    .tag(skill_type(VAAL)),
            ]
        },
    ),
    (
        "hits from socketed vaal skills ignore enemy monster resistances",
        |_| {
            vec![
                skill_mod(flag("IgnoreElementalResistances"))
                    .tag(socketed())
                    .tag(skill_type(VAAL)),
                skill_mod(flag("IgnoreChaosResistance"))
                    .tag(socketed())
                    .tag(skill_type(VAAL)),
            ]
        },
    ),
    (
        "hits from socketed vaal skills ignore enemy physical damage reduction",
        |_| {
            vec![
                skill_mod(flag("IgnoreEnemyPhysicalDamageReduction"))
                    .tag(socketed())
                    .tag(skill_type(VAAL)),
            ]
        },
    ),
    (
        "hits from socketed vaal skills ignore enemy monster physical damage reduction",
        |_| {
            vec![
                skill_mod(flag("IgnoreEnemyPhysicalDamageReduction"))
                    .tag(socketed())
                    .tag(skill_type(VAAL)),
            ]
        },
    ),
    ("socketed vaal skills grant elusive when used", |_| {
        vec![flag("Condition:CanBeElusive")]
    }),
    (
        "damage with hits from socketed vaal skills is lucky",
        |_| {
            vec![
                skill_mod(flag("LuckyHits"))
                    .tag(socketed())
                    .tag(skill_type(VAAL)),
            ]
        },
    ),
    (
        "attack skills gain (%d+)%% of physical damage as extra fire damage per socketed red gem",
        |c| {
            vec![socket_property(
                base("PhysicalDamageGainAsFire", c.num(1)).flags(MF::ATTACK),
                "strength",
                &[1, 2, 3, 4, 5, 6],
            )]
        },
    ),
    (
        "(%d+)%% of damage taken recouped as life per socketed red gem",
        |c| {
            vec![socket_property(
                base("LifeRecoup", c.num(1)),
                "strength",
                &[1, 2, 3, 4, 5, 6],
            )]
        },
    ),
    ("you have vaal pact while all socketed gems are red", |_| {
        vec![red_group_keystone("Vaal Pact")]
    }),
    (
        "you have immortal ambition while all socketed gems are red",
        |_| vec![red_group_keystone("Immortal Ambition")],
    ),
    (
        "hexes from socketed skills can apply (%d) additional curses",
        |c| {
            vec![
                base("SocketedCursesHexLimitValue", c.num(1)),
                flag("SocketedCursesAdditionalLimit").tag(socketed()),
            ]
        },
    ),
    ("hexes from socketed skills ignore curse limit", |_| {
        vec![
            base("SocketedCursesHexLimitValue", 5.0),
            flag("SocketedCursesAdditionalLimit").tag(socketed()),
        ]
    }),
];

fn socketed_level_per_player_level(c: &Captures) -> Vec<Mod> {
    let levels = gem_property("grants_active_skill", "level", c.num(1));
    vec![levels.tag([socketed(), mult("Level").div(c.num(2))])]
}

fn level_with_influenced_items(c: &Captures) -> Vec<Mod> {
    let items = format!("{}Item", title(c.text(4)));
    let levels = scaled_gem_property(c.text(2), "level", c.num(1));
    vec![levels.tag(mult_at_least(&items, c.num(3)))]
}
