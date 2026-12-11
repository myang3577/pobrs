//! Enemy defences that hits ignore.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, aura, base, enemy, flag, inc, minion, more};
use crate::mod_parser::skill_type::ATTACK;
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{cond, enemy_cond, mult_at_least, mult_at_most, skill_type};
use crate::mod_parser::text::title;

pub(super) static PENETRATION: &[Special] = &[
    (
        "your hits cannot penetrate or ignore elemental resistances",
        |_| vec![flag("CannotElePenIgnore")],
    ),
    ("nearby enemies have malediction", |_| {
        vec![enemy(flag("HasMalediction"))]
    }),
    (
        "gain shaper's presence for 10 seconds when you kill a rare or unique enemy",
        |_| vec![aura(flag("HasShapersPresence")).tag(cond("KilledUniqueEnemy"))],
    ),
    (
        "gain maddening presence for 10 seconds when you kill a rare or unique enemy",
        |_| vec![enemy(flag("HasMaddeningPresence")).tag(cond("KilledUniqueEnemy"))],
    ),
    (
        "elemental damage you deal with hits is resisted by lowest elemental resistance instead",
        |_| vec![flag("ElementalDamageUsesLowestResistance")],
    ),
    (
        "you take (%d+) chaos damage per second for 3 seconds on kill",
        |c| vec![base("ChaosDegen", c.num(1)).tag(cond("KilledLast3Seconds"))],
    ),
    (
        "(%d+)%% increased accuracy rating against marked enemy",
        |c| vec![inc("AccuracyVsEnemy", c.num(1)).tag(enemy_cond("Marked"))],
    ),
    ("(%d+)%% more accuracy rating against marked enemy", |c| {
        vec![more("AccuracyVsEnemy", c.num(1)).tag(enemy_cond("Marked"))]
    }),
    ("%+(%d+) to accuracy against bleeding enemies", |c| {
        vec![base("AccuracyVsEnemy", c.num(1)).tag(enemy_cond("Bleeding"))]
    }),
    (
        "hits ignore enemy monster fire resistance while you are ignited",
        |_| vec![flag("IgnoreFireResistance").tag(cond("Ignited"))],
    ),
    ("your hits can't be evaded by blinded enemies", |_| {
        vec![flag("CannotBeEvaded").tag(enemy_cond("Blinded"))]
    }),
    ("blind does not affect your chance to hit", |_| {
        vec![flag("UnaffectedByBlind")]
    }),
    ("unaffected by blind", |_| vec![flag("UnaffectedByBlind")]),
    (
        "hits ignore enemy monster chaos resistance if all equipped items are shaper items",
        |_| vec![flag("IgnoreChaosResistance").tag(mult_at_most("NonShaperItem", 0.0))],
    ),
    (
        "hits ignore enemy monster chaos resistance if all equipped items are elder items",
        |_| vec![flag("IgnoreChaosResistance").tag(mult_at_most("NonElderItem", 0.0))],
    ),
    (
        "your hits ignore enemy monster (%a+) resistances? if all equipped rings are (%a+) rings",
        |c| {
            vec![
                flag(&format!("Ignore{}Resistance", title(c.text(1)))).tag(mult_at_least(
                    &format!("{}RingEquipped", title(c.text(2))),
                    2.0,
                )),
            ]
        },
    ),
    (
        "enemies have %-(%d+)%% to total physical damage reduction against your hits",
        |c| vec![base("EnemyPhysicalDamageReduction", -c.num(1))],
    ),
    (
        "enemies you impale have %-(%d+)%% to total physical damage reduction against impale hits",
        |c| vec![base("EnemyImpalePhysicalDamageReduction", -c.num(1))],
    ),
    (
        "hits with this weapon overwhelm (%d+)%% physical damage reduction",
        |c| {
            vec![
                base("EnemyPhysicalDamageReduction", -c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    ("overwhelm (%d+)%% physical damage reduction", |c| {
        vec![base("EnemyPhysicalDamageReduction", -c.num(1))]
    }),
    (
        "hits have (%d+)%% chance to ignore enemy physical damage reduction",
        |c| vec![base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1))],
    ),
    ("hits ignore enemy physical damage reduction", |_| {
        vec![flag("IgnoreEnemyPhysicalDamageReduction")]
    }),
    (
        "hits with this weapon have (%d+)%% chance to ignore enemy physical damage reduction",
        |c| {
            vec![
                base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1))
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "hits with this weapon ignore enemy physical damage reduction",
        |_| {
            vec![
                base("ChanceToIgnoreEnemyPhysicalDamageReduction", 100.0)
                    .flags(MF::HIT)
                    .tag(cond("{Hand}Attack"))
                    .tag(skill_type(ATTACK)),
            ]
        },
    ),
    (
        "hits against you overwhelm (%d+)%% of physical damage reduction",
        |c| vec![base("EnemyPhysicalOverwhelm", c.num(1))],
    ),
    (
        "impale damage dealt to enemies impaled by you overwhelms (%d+)%% physical damage reduction",
        |c| vec![base("EnemyImpalePhysicalDamageReduction", -c.num(1))],
    ),
    (
        "impale damage dealt to enemies impaled by you ignores enemy physical damage reduction",
        |_| vec![flag("IgnoreEnemyImpalePhysicalDamageReduction")],
    ),
    (
        "nearby enemies are crushed while you have ?a?t? least (%d+) rage",
        |c| vec![enemy(flag("Condition:Crushed")).tag(mult_at_least("RageStack", c.num(1)))],
    ),
    ("you are crushed", |_| vec![flag("Condition:Crushed")]),
    ("nearby enemies are crushed", |_| {
        vec![enemy(flag("Condition:Crushed"))]
    }),
    ("crush enemies on hit with maces and sceptres", |_| {
        vec![enemy(flag("Condition:Crushed")).tag(cond("UsingMace"))]
    }),
    ("(%d+)%% reduced enemy chance to block sword attacks", |c| {
        vec![base("reduceEnemyBlock", c.num(1)).flags(MF::SWORD)]
    }),
    (
        "hits overwhelm (%d+)%% of physical damage reduction while you have sacrificial zeal",
        |c| vec![base("EnemyPhysicalDamageReduction", -c.num(1)).tag(cond("SacrificialZeal"))],
    ),
    (
        "(%d+)%% chance for hits to ignore enemy physical damage reduction while you have sacrificial zeal",
        |c| {
            vec![
                base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1))
                    .tag(cond("SacrificialZeal")),
            ]
        },
    ),
    (
        "hits have (%d+)%% chance to ignore enemy physical damage reduction while you have sacrificial zeal",
        |c| {
            vec![
                base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1))
                    .tag(cond("SacrificialZeal")),
            ]
        },
    ),
    (
        "minions attacks overwhelm (%d+)%% physical damage reduction",
        |c| {
            vec![minion(
                base("EnemyPhysicalDamageReduction", -c.num(1)).tag(skill_type(ATTACK)),
            )]
        },
    ),
    (
        "minions hits have (%d+)%% chance to ignore enemy physical damage reduction",
        |c| {
            vec![minion(base(
                "ChanceToIgnoreEnemyPhysicalDamageReduction",
                c.num(1),
            ))]
        },
    ),
    (
        "hits have (%d+)%% chance to treat enemy monster cold resistance values as inverted",
        |c| vec![base("HitsInvertColdResChance", c.num(1) / 100.0)],
    ),
    (
        "hits have (%d+)%% chance to treat enemy monster fire resistance values as inverted",
        |c| vec![base("HitsInvertFireResChance", c.num(1) / 100.0)],
    ),
    (
        "hits have (%d+)%% chance to treat enemy monster lightning resistance values as inverted",
        |c| vec![base("HitsInvertLightningResChance", c.num(1) / 100.0)],
    ),
    (
        "hits have (%d+)%% chance to ignore enemy monster physical damage reduction",
        |c| vec![base("PartialIgnoreEnemyPhysicalDamageReduction", c.num(1))],
    ),
];
