//! Curses, marks, and aspects.

use pob_core::mod_db::{Mod, ModValue};

use crate::mod_parser::modifier::{
    ModFields, aura, base, enemy, flag, inc, list, more, skill_data, skill_mod,
};
use crate::mod_parser::skill_type::{AURA, HEX};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::curse_on_self;
use crate::mod_parser::tag::{
    TagFields, any_enemy_cond, cond, enemy_cond, global_unscalable, mult, mult_at_least,
    not_skill_type, skill_exact, skill_type, stat_at_least_stat,
};
use crate::mod_parser::text::{title, title_words};

use crate::mod_parser::scan::Captures;
pub(super) static CURSES: &[Special] = &[
    (
        "your curses have (%d+)%% increased effect if (%d+)%% of curse duration expired",
        |c| {
            vec![
                inc("CurseEffect", c.num(1))
                    .tag(mult_at_least("CurseExpired", c.num(2)).actor("enemy"))
                    .tag(skill_type(HEX)),
            ]
        },
    ),
    (
        "non%-aura hexes expire upon reaching (%d+)%% of base effect non%-aura hexes gain (%d+)%% increased effect per second",
        |c| {
            vec![
                inc("CurseEffect", c.num(2))
                    .tag(
                        mult("CurseDurationExpired")
                            .actor("enemy")
                            .limit(c.num(1))
                            .limit_total(),
                    )
                    .tag(not_skill_type(AURA))
                    .tag(skill_type(HEX)),
            ]
        },
    ),
    (
        "enemies cursed by you have malediction if (%d+)%% of curse duration expired",
        |c| {
            vec![enemy(
                flag("HasMalediction")
                    .tag(mult_at_least("CurseExpired", c.num(1)))
                    .tag(cond("Cursed")),
            )]
        },
    ),
    (
        "enemies cursed by you are hindered if (%d+)%% of curse duration expired",
        |c| {
            vec![enemy(
                flag("Condition:Hindered")
                    .tag(mult_at_least("CurseExpired", c.num(1)))
                    .tag(cond("Cursed")),
            )]
        },
    ),
    (
        "excommunicate enemies on melee hit for (%d+) seconds",
        |_| vec![flag("Condition:CanExcommunicate")],
    ),
    ("auras from your skills can only affect you", |_| {
        vec![flag("SelfAurasOnlyAffectYou")]
    }),
    ("enemies can have 1 additional curse", |_| {
        vec![base("EnemyCurseLimit", 1.0)]
    }),
    ("you can apply an additional curse", |_| {
        vec![base("EnemyCurseLimit", 1.0)]
    }),
    ("you can apply an additional curse during effect", |_| {
        vec![base("EnemyCurseLimit", 1.0)]
    }),
    (
        "you can apply an additional curse while affected by malevolence",
        |_| vec![base("EnemyCurseLimit", 1.0).tag(cond("AffectedByMalevolence"))],
    ),
    (
        "you can apply an additional curse while at maximum power charges",
        |_| {
            vec![
                base("EnemyCurseLimit", 1.0)
                    .tag(stat_at_least_stat("PowerCharges", "PowerChargesMax")),
            ]
        },
    ),
    (
        "you can apply an additional curse if (%d+) (%a+) items are equipped",
        |c| {
            vec![base("EnemyCurseLimit", 1.0).tag(mult_at_least(
                &format!("{}Item", title(c.text(2))),
                c.num(1),
            ))]
        },
    ),
    ("you can apply one fewer curse", |_| {
        vec![base("EnemyCurseLimit", -1.0)]
    }),
    (
        "curses on enemies in your chilling areas have (%d+)%% increased effect",
        |c| vec![inc("CurseEffect", c.num(1)).tag(enemy_cond("InChillingArea"))],
    ),
    (
        "hexes you inflict have their effect increased by twice their doom instead",
        |_| vec![more("DoomEffect", 100.0)],
    ),
    (
        "nearby enemies have an additional (%d+)%% chance to receive a critical strike",
        |c| vec![enemy(base("SelfExtraCritChance", c.num(1)))],
    ),
    ("nearby enemies have (%-%d+)%% to all resistances", |c| {
        vec![
            enemy(base("ElementalResist", c.num(1))),
            enemy(base("ChaosResist", c.num(1))),
        ]
    }),
    (
        "enemies ignited or chilled by you have (%-%d+)%% to elemental resistances",
        |c| {
            vec![
                enemy(base("ElementalResist", c.num(1)))
                    .tag(any_enemy_cond(&["Ignited", "Chilled"])),
            ]
        },
    ),
    ("reserves (%d+)%% of nearby enemy monsters' life", |c| {
        vec![enemy(base("LifeReservationPercent", c.num(1)))]
    }),
    (
        "nearby enemy monsters have at least (%d+)%% of life reserved",
        |c| vec![enemy(base("LifeReservationPercent", c.num(1)))],
    ),
    (
        "your hits inflict decay, dealing (%d+) chaos damage per second for %d+ seconds",
        |c| vec![decay(c)],
    ),
    (
        "inflict decay on enemies you curse with hex or mark skills, dealing (%d+) chaos damage per second for %d+ seconds",
        decay_on_cursed,
    ),
    (
        "inflict decay on enemies you curse with hex skills, dealing (%d+) chaos damage per second for %d+ seconds",
        decay_on_cursed,
    ),
    ("temporal chains has (%d+)%% reduced effect on you", |c| {
        vec![inc("CurseEffectOnSelf", -c.num(1)).tag(skill_exact("Temporal Chains"))]
    }),
    ("unaffected by temporal chains", |_| {
        vec![
            more("CurseEffectOnSelf", -100.0)
                .tag(skill_exact("Temporal Chains"))
                .tag(global_unscalable()),
        ]
    }),
    ("targets are unaffected by your hexes", |_| {
        vec![more("CurseEffect", -100.0).tag(skill_type(HEX))]
    }),
    ("([%+%-][%d%.]+) seconds to cat's stealth duration", |c| {
        vec![base("PrimaryDuration", c.num(1)).tag(skill_exact("Aspect of the Cat"))]
    }),
    ("([%+%-][%d%.]+) seconds to cat's agility duration", |c| {
        vec![base("SecondaryDuration", c.num(1)).tag(skill_exact("Aspect of the Cat"))]
    }),
    ("([%+%-][%d%.]+) seconds to avian's might duration", |c| {
        vec![base("PrimaryDuration", c.num(1)).tag(skill_exact("Aspect of the Avian"))]
    }),
    ("([%+%-][%d%.]+) seconds to avian's flight duration", |c| {
        vec![base("SecondaryDuration", c.num(1)).tag(skill_exact("Aspect of the Avian"))]
    }),
    (
        "aspect of the spider can inflict spider's web on enemies an additional time",
        |_| {
            vec![
                skill_mod(base("Multiplier:SpiderWebApplyStackMax", 1.0))
                    .tag(skill_exact("Aspect of the Spider")),
            ]
        },
    ),
    (
        "aspect of the avian also grants avian's might and avian's flight to nearby allies",
        |_| vec![skill_mod(flag("BuffAppliesToAllies")).tag(skill_exact("Aspect of the Avian"))],
    ),
    ("marked enemy takes (%d+)%% increased damage", |c| {
        vec![enemy(inc("DamageTaken", c.num(1))).tag(enemy_cond("Marked"))]
    }),
    ("marked enemy has (%d+)%% reduced accuracy rating", |c| {
        vec![enemy(inc("Accuracy", -c.num(1))).tag(enemy_cond("Marked"))]
    }),
    ("you are cursed with level (%d+) (%D+)", |c| {
        vec![curse_on_self(c.text(2), c.num(1))]
    }),
    ("you are cursed with (%D+)", |c| {
        vec![curse_on_self(c.text(1), 1.0)]
    }),
    (
        "you are cursed with (%D+), with (%d+)%% increased effect",
        |c| {
            vec![
                curse_on_self(c.text(1), 1.0),
                inc("CurseEffectOnSelf", c.num(2)).tag(skill_exact(&title_words(c.text(1)))),
            ]
        },
    ),
    (
        "you count as on low life while you are cursed with vulnerability",
        |_| vec![flag("Condition:LowLife").tag(cond("AffectedByVulnerability"))],
    ),
    (
        "you count as on full life while you are cursed with vulnerability",
        |_| vec![flag("Condition:FullLife").tag(cond("AffectedByVulnerability"))],
    ),
    (
        "if you consumed a corpse recently, you and nearby allies regenerate (%d+)%% of life per second",
        |c| vec![aura(base("LifeRegenPercent", c.num(1))).tag(cond("ConsumedCorpseRecently"))],
    ),
    ("your curses can apply to hexproof enemies", |_| {
        vec![flag("CursesIgnoreHexproof")]
    }),
    ("your hexes can affect hexproof enemies", |_| {
        vec![flag("CursesIgnoreHexproof")]
    }),
    ("([%a%s]+) can affect hexproof enemies", |c| {
        vec![skill_data("ignoreHexproof", ModValue::Bool(true)).tag(skill_exact(c.text(1)))]
    }),
];

fn decay(c: &Captures) -> Mod {
    let fields = [
        ("key", ModValue::from("decay")),
        ("value", ModValue::Number(c.num(1))),
        ("merge", ModValue::from("MAX")),
    ];
    list("SkillData", &fields)
}

fn decay_on_cursed(c: &Captures) -> Vec<Mod> {
    vec![decay(c).tag(enemy_cond("Cursed"))]
}
