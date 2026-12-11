//! Lines of the Berserker, the Chieftain, and the Juggernaut.

use pob_core::mod_db::ModFlags as MF;

use crate::mod_parser::modifier::{ModFields, aura, base, enemy, flag, inc, max, more, over};
use crate::mod_parser::skill_type::MELEE;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::trigger_skill;
use crate::mod_parser::tag::{
    TagFields, actor_cond, cond, enemy_cond, global_limit, global_unscalable, mult, mult_at_least,
    per_stat, percent_stat, skill_type,
};

pub(super) static MARAUDER: &[Special] = &[
    // Berserker
    ("gain %d+ rage when you kill an enemy", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage when you use a warcry", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    (
        "you and nearby party members gain %d+ rage when you warcry",
        |_| vec![flag("Condition:CanGainRage")],
    ),
    (
        "gain %d+ rage on hit with attacks, no more than once every [%d%.]+ seconds",
        |_| vec![flag("Condition:CanGainRage")],
    ),
    ("gain %d+ rage on attack hit", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage on hit with axes or swords", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage on melee hit", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage on melee weapon hit", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage on hit with axes", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage when hit by an enemy", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage on hit with retaliation skills", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    ("gain %d+ rage when you use a life flask", |_| {
        vec![flag("Condition:CanGainRage")]
    }),
    (
        "while a unique enemy is in your presence, gain %d+ rage on hit with attacks, no more than once every [%d%.]+ seconds",
        |_| vec![flag("Condition:CanGainRage").tag(enemy_cond("RareOrUnique"))],
    ),
    (
        "while a pinnacle atlas boss is in your presence, gain %d+ rage on hit with attacks, no more than once every [%d%.]+ seconds",
        |_| vec![flag("Condition:CanGainRage").tag(enemy_cond("PinnacleBoss"))],
    ),
    ("maximum rage is halved", |_| {
        vec![more("MaximumRage", -50.0)]
    }),
    ("inherent effects from having rage are tripled", |_| {
        vec![more("RageEffect", 200.0)]
    }),
    ("inherent effects from having rage are doubled", |_| {
        vec![more("RageEffect", 100.0)]
    }),
    (
        "cannot be stunned while you have at least (%d+) rage",
        |c| vec![flag("StunImmune").tag(mult_at_least("Rage", c.num(1)))],
    ),
    (
        "(%d+)%% less damage taken per (%d+) rage, up to a maximum of (%d+)%%",
        |c| {
            vec![
                more("DamageTaken", -c.num(1)).tag(
                    mult("Rage")
                        .div(c.num(2))
                        .limit(-c.num(3))
                        .limit_neg_total(),
                ),
            ]
        },
    ),
    (
        "lose ([%d%.]+)%% of life per second per rage while you are not losing rage",
        |c| {
            vec![
                base("LifeDegen", 1.0)
                    .tag(percent_stat("Life", c.num(1)))
                    .tag(mult("RageEffect")),
            ]
        },
    ),
    (
        "if you've warcried recently, you and nearby allies have (%d+)%% increased attack speed",
        |c| vec![aura(inc("Speed", c.num(1)).flags(MF::ATTACK)).tag(cond("UsedWarcryRecently"))],
    ),
    (
        "gain (%d+)%% increased armour per (%d+) power for 8 seconds when you warcry, up to a maximum of (%d+)%%",
        |c| {
            vec![
                inc("Armour", c.num(1))
                    .tag([
                        mult("WarcryPower").div(c.num(2)),
                        global_limit(c.num(3), "WarningCall"),
                    ])
                    .tag(cond("UsedWarcryInPast8Seconds")),
            ]
        },
    ),
    (
        "warcries grant (%d+) rage per (%d+) power if you have less than (%d+) rage",
        |_| vec![flag("Condition:CanGainRage")],
    ),
    (
        "warcries grant (%d+) rage per (%d+) enemy power, up to (%d+)",
        |_| vec![flag("Condition:CanGainRage")],
    ),
    (
        "exerted attacks deal (%d+)%% more attack damage if a warcry sacrificed rage recently",
        |c| vec![more("ExertAttackIncrease", c.num(1)).flags(MF::ATTACK)],
    ),
    ("deal (%d+)%% less damage", |c| {
        vec![more("Damage", -c.num(1))]
    }),
    ("warcries exert twice as many attacks", |_| {
        vec![more("ExtraExertedAttacks", 100.0)]
    }),
    // Chieftain
    (
        "enemies near your totems take (%d+)%% increased physical and fire damage",
        |c| {
            vec![
                enemy(inc("PhysicalDamageTaken", c.num(1))),
                enemy(inc("FireDamageTaken", c.num(1))),
            ]
        },
    ),
    (
        "every (%d+) seconds, gain (%d+)%% of physical damage as extra fire damage for (%d+) seconds",
        |c| vec![base("PhysicalDamageGainAsFire", c.num(2)).tag(cond("NgamahuFlamesAdvance"))],
    ),
    (
        "(%d+)%% more damage for each endurance charge lost recently, up to (%d+)%%",
        |c| {
            vec![
                more("Damage", c.num(1)).tag(
                    mult("EnduranceChargesLostRecently")
                        .limit(c.num(2))
                        .limit_total(),
                ),
            ]
        },
    ),
    (
        "nearby enemy monsters have no fire resistance against damage over time while you are stationary",
        |_| {
            vec![enemy(
                over("FireResist", 0.0)
                    .flags(MF::DOT)
                    .tag(actor_cond("player", "Stationary")),
            )]
        },
    ),
    (
        "(%d+)%% more damage if you've lost an endurance charge in the past 8 seconds",
        |c| vec![more("Damage", c.num(1)).tag(cond("LostEnduranceChargeInPast8Sec"))],
    ),
    (
        "trigger level (%d+) (.+) when you attack with a non%-vaal slam or strike skill near an enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    // Juggernaut
    (
        "action speed cannot be modified to below base value",
        |_| vec![max("MinimumActionSpeed", 100.0).tag(global_unscalable())],
    ),
    (
        "movement speed cannot be modified to below base value",
        |_| vec![flag("MovementSpeedCannotBeBelowBase")],
    ),
    ("you cannot be slowed to below base speed", |_| {
        vec![max("MinimumActionSpeed", 100.0).tag(global_unscalable())]
    }),
    ("cannot be slowed to below base speed", |_| {
        vec![max("MinimumActionSpeed", 100.0).tag(global_unscalable())]
    }),
    ("gain accuracy rating equal to your strength", |_| {
        vec![base("Accuracy", 1.0).tag(per_stat("Str"))]
    }),
    ("gain accuracy rating equal to twice your strength", |_| {
        vec![base("Accuracy", 2.0).tag(per_stat("Str"))]
    }),
    (
        "marauder: melee skills have (%d+)%% increased area of effect",
        |c| {
            vec![
                inc("AreaOfEffect", c.num(1))
                    .tag(cond("ConnectedToMarauderStart"))
                    .tag(skill_type(MELEE)),
            ]
        },
    ),
];
