//! Phrases that depend on recent hits, kills, and blocks.

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{any_cond, cond, enemy_cond, mult_at_least, not_cond};
use crate::mod_parser::weapons::{WEAPON_2H, WEAPON_MELEE};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static COMBAT: &[PartEntry] = &[
    ("if you[' ]h?a?ve hit recently", |_| {
        part().tag(cond("HitRecently"))
    }),
    ("if you[' ]h?a?ve hit an enemy recently", |_| {
        part().tag(cond("HitRecently"))
    }),
    (
        "if you[' ]h?a?ve hit with your main hand weapon recently",
        |_| part().tag(cond("HitRecentlyWithWeapon")),
    ),
    (
        "if you[' ]h?a?ve hit with your off hand weapon recently",
        |_| {
            part()
                .tag(cond("HitRecentlyWithWeapon"))
                .tag(cond("DualWielding"))
        },
    ),
    ("if you[' ]h?a?ve hit a cursed enemy recently", |_| {
        part().tag(cond("HitRecently")).tag(enemy_cond("Cursed"))
    }),
    ("when you or your totems hit an enemy with a spell", |_| {
        part().tag(any_cond(&["HitSpellRecently", "TotemsHitSpellRecently"]))
    }),
    ("on hit with spells", |_| {
        part().tag(cond("HitSpellRecently"))
    }),
    ("if you[' ]h?a?ve crit recently", |_| {
        part().tag(cond("CritRecently"))
    }),
    ("if you[' ]h?a?ve dealt a critical strike recently", |_| {
        part().tag(cond("CritRecently"))
    }),
    ("when you deal a critical strike", |_| {
        part().tag(cond("CritRecently"))
    }),
    (
        "if you[' ]h?a?ve dealt a critical strike with this weapon recently",
        |_| part().tag(cond("CritRecently")),
    ),
    // Replica Kongor's
    ("if you[' ]h?a?ve crit in the past 8 seconds", |_| {
        part().tag(cond("CritInPast8Sec"))
    }),
    (
        "if you[' ]h?a?ve dealt a crit in the past 8 seconds",
        |_| part().tag(cond("CritInPast8Sec")),
    ),
    (
        "if you[' ]h?a?ve dealt a critical strike in the past 8 seconds",
        |_| part().tag(cond("CritInPast8Sec")),
    ),
    ("if you haven't crit recently", |_| {
        part().tag(not_cond("CritRecently"))
    }),
    ("if you haven't dealt a critical strike recently", |_| {
        part().tag(not_cond("CritRecently"))
    }),
    (
        "if you[' ]h?a?ve dealt a non%-critical strike recently",
        |_| part().tag(cond("NonCritRecently")),
    ),
    (
        "if your skills have dealt a critical strike recently",
        |_| part().tag(cond("SkillCritRecently")),
    ),
    (
        "if you dealt a critical strike with a herald skill recently",
        |_| part().tag(cond("CritWithHeraldSkillRecently")),
    ),
    (
        "if you[' ]h?a?ve dealt a critical strike with a two handed melee weapon recently",
        |_| {
            part()
                .flags(WEAPON_2H | WEAPON_MELEE)
                .tag(cond("CritRecently"))
        },
    ),
    ("if you[' ]h?a?ve killed recently", |_| {
        part().tag(cond("KilledRecently"))
    }),
    ("on killing taunted enemies", |_| {
        part().tag(cond("KilledTauntedEnemyRecently"))
    }),
    ("on kill", |_| part().tag(cond("KilledRecently"))),
    ("on melee kill", |_| {
        part().flags(WEAPON_MELEE).tag(cond("KilledRecently"))
    }),
    ("when you kill an enemy", |_| {
        part().tag(cond("KilledRecently"))
    }),
    ("if you[' ]h?a?ve killed an enemy recently", |_| {
        part().tag(cond("KilledRecently"))
    }),
    (
        "if you[' ]h?a?ve killed at least (%d) enemies recently",
        |c| part().tag(mult_at_least("EnemyKilledRecently", c.num(1))),
    ),
    ("if you haven't killed recently", |_| {
        part().tag(not_cond("KilledRecently"))
    }),
    ("if you or your totems have killed recently", |_| {
        part().tag(any_cond(&["KilledRecently", "TotemsKilledRecently"]))
    }),
    ("if you[' ]h?a?ve thrown a trap or mine recently", |_| {
        part().tag(cond("TrapOrMineThrownRecently"))
    }),
    ("on throwing a trap", |_| {
        part().tag(cond("TrapOrMineThrownRecently"))
    }),
    ("if you[' ]h?a?ve killed a maimed enemy recently", |_| {
        part().tag(cond("KilledRecently")).tag(enemy_cond("Maimed"))
    }),
    ("if you[' ]h?a?ve killed a cursed enemy recently", |_| {
        part().tag(cond("KilledRecently")).tag(enemy_cond("Cursed"))
    }),
    ("if you[' ]h?a?ve killed a bleeding enemy recently", |_| {
        part()
            .tag(cond("KilledRecently"))
            .tag(enemy_cond("Bleeding"))
    }),
    (
        "if you[' ]h?a?ve killed an enemy affected by your damage over time recently",
        |_| part().tag(cond("KilledAffectedByDotRecently")),
    ),
    ("if you[' ]h?a?ve frozen an enemy recently", |_| {
        part().tag(cond("FrozenEnemyRecently"))
    }),
    ("if you[' ]h?a?ve chilled an enemy recently", |_| {
        part().tag(cond("ChilledEnemyRecently"))
    }),
    ("if you[' ]h?a?ve ignited an enemy recently", |_| {
        part().tag(cond("IgnitedEnemyRecently"))
    }),
    ("if you[' ]h?a?ve shocked an enemy recently", |_| {
        part().tag(cond("ShockedEnemyRecently"))
    }),
    ("if you[' ]h?a?ve stunned an enemy recently", |_| {
        part().tag(cond("StunnedEnemyRecently"))
    }),
    (
        "if you[' ]h?a?ve stunned an enemy with a two handed melee weapon recently",
        |_| {
            part()
                .flags(WEAPON_2H | WEAPON_MELEE)
                .tag(cond("StunnedEnemyRecently"))
        },
    ),
    ("if you[' ]h?a?ve been hit recently", |_| {
        part().tag(cond("BeenHitRecently"))
    }),
    ("if you[' ]h?a?ve been hit by an attack recently", |_| {
        part().tag(cond("BeenHitByAttackRecently"))
    }),
    ("if you were hit recently", |_| {
        part().tag(cond("BeenHitRecently"))
    }),
    ("if you were damaged by a hit recently", |_| {
        part().tag(cond("BeenHitRecently"))
    }),
    ("if you[' ]h?a?ve taken a critical strike recently", |_| {
        part().tag(cond("BeenCritRecently"))
    }),
    ("if you[' ]h?a?ve taken a savage hit recently", |_| {
        part().tag(cond("BeenSavageHitRecently"))
    }),
    ("if you have ?n[o']t been hit recently", |_| {
        part().tag(not_cond("BeenHitRecently"))
    }),
    ("if you have ?n[o']t been hit by an attack recently", |_| {
        part().tag(not_cond("BeenHitByAttackRecently"))
    }),
    (
        "if you[' ]h?a?ve taken no damage from hits recently",
        |_| part().tag(not_cond("BeenHitRecently")),
    ),
    (
        "if you[' ]h?a?ve taken fire damage from a hit recently",
        |_| part().tag(cond("HitByFireDamageRecently")),
    ),
    (
        "if you[' ]h?a?ve taken fire damage from an enemy hit recently",
        |_| part().tag(cond("TakenFireDamageFromEnemyHitRecently")),
    ),
    ("if you[' ]h?a?ve taken spell damage recently", |_| {
        part().tag(cond("HitBySpellDamageRecently"))
    }),
    ("if you haven't taken damage recently", |_| {
        part().tag(not_cond("BeenHitRecently"))
    }),
    ("if you[' ]h?a?ve blocked recently", |_| {
        part().tag(cond("BlockedRecently"))
    }),
    ("if you haven't blocked recently", |_| {
        part().tag(not_cond("BlockedRecently"))
    }),
    ("if you[' ]h?a?ve blocked an attack recently", |_| {
        part().tag(cond("BlockedAttackRecently"))
    }),
    ("if you[' ]h?a?ve blocked attack damage recently", |_| {
        part().tag(cond("BlockedAttackRecently"))
    }),
    ("if you[' ]h?a?ve blocked a spell recently", |_| {
        part().tag(cond("BlockedSpellRecently"))
    }),
    ("if you[' ]h?a?ve blocked spell damage recently", |_| {
        part().tag(cond("BlockedSpellRecently"))
    }),
    (
        "if you[' ]h?a?ve blocked damage from a unique enemy in the past 10 seconds",
        |_| part().tag(cond("BlockedHitFromUniqueEnemyInPast10Sec")),
    ),
    ("if you[' ]h?a?ve attacked recently", |_| {
        part().tag(cond("AttackedRecently"))
    }),
    ("if you[' ]h?a?ve cast a spell recently", |_| {
        part().tag(cond("CastSpellRecently"))
    }),
    (
        "if you[' ]h?a?ve been stunned while casting recently",
        |_| part().tag(cond("StunnedWhileCastingRecently")),
    ),
];
