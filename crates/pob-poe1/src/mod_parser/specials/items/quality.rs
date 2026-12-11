//! Alternate quality, Legion jewels, and tattoos.

use crate::mod_parser::modifier::{ModFields, base, inc};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{TagFields, mult, skill};

pub(super) static QUALITY: &[Special] = &[
    // Alternate Quality
    ("quality does not increase physical damage", |_| {
        vec![base("AlternateQualityWeapon", 1.0)]
    }),
    (
        "(%d+)%% increased critical strike chance per 4%% quality",
        |c| vec![inc("AlternateQualityLocalCritChancePer4Quality", c.num(1))],
    ),
    (
        "grants (%d+)%% increased accuracy per (%d+)%% quality",
        |c| vec![inc("Accuracy", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))],
    ),
    ("(%d+)%% increased attack speed per 8%% quality", |c| {
        vec![inc("AlternateQualityLocalAttackSpeedPer8Quality", c.num(1))]
    }),
    ("%+(%d+) weapon range per 10%% quality", |c| {
        vec![base(
            "AlternateQualityLocalWeaponRangePer10Quality",
            c.num(1),
        )]
    }),
    (
        "%+([%d%.]+) metres? to weapon range per 10%% quality",
        |c| {
            vec![base(
                "AlternateQualityLocalWeaponRangePer10Quality",
                c.num(1) * 10.0,
            )]
        },
    ),
    (
        "grants (%d+)%% increased elemental damage per (%d+)%% quality",
        |c| vec![inc("ElementalDamage", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))],
    ),
    (
        "grants (%d+)%% increased area of effect per (%d+)%% quality",
        |c| vec![inc("AreaOfEffect", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))],
    ),
    ("quality does not increase defences", |_| {
        vec![base("AlternateQualityArmour", 1.0)]
    }),
    ("grants %+(%d+) to maximum life per (%d+)%% quality", |c| {
        vec![base("Life", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))]
    }),
    ("grants %+(%d+) to maximum mana per (%d+)%% quality", |c| {
        vec![base("Mana", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))]
    }),
    ("grants %+(%d+) to strength per (%d+)%% quality", |c| {
        vec![base("Str", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))]
    }),
    ("grants %+(%d+) to dexterity per (%d+)%% quality", |c| {
        vec![base("Dex", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))]
    }),
    ("grants %+(%d+) to intelligence per (%d+)%% quality", |c| {
        vec![base("Int", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))]
    }),
    (
        "grants %+(%d+)%% to fire resistance per (%d+)%% quality",
        |c| vec![base("FireResist", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))],
    ),
    (
        "grants %+(%d+)%% to cold resistance per (%d+)%% quality",
        |c| vec![base("ColdResist", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))],
    ),
    (
        "grants %+(%d+)%% to lightning resistance per (%d+)%% quality",
        |c| vec![base("LightningResist", c.num(1)).tag(mult("QualityOn{SlotName}").div(c.num(2)))],
    ),
    ("%+(%d+)%% to quality", |c| vec![base("Quality", c.num(1))]),
    (
        "infernal blow debuff deals an additional (%d+)%% of damage per charge",
        |c| vec![base("DebuffEffect", c.num(1)).tag(skill("Infernal Blow"))],
    ),
    ("passives in radius are conquered by the (%D+)", |_| {
        Vec::new()
    }),
    ("passives affected are conquered by the abyssal", |_| {
        Vec::new()
    }),
    ("historic", |_| Vec::new()),
    // Tattoos
    (
        "+(%d+) to maximum life per allocated journey tattoo of the body",
        |c| {
            vec![
                base("Life", c.num(1)).tag(mult("JourneyTattooBody")),
                base("Multiplier:JourneyTattooBody", 1.0),
            ]
        },
    ),
    (
        "+(%d+) to maximum energy shield per allocated journey tattoo of the soul",
        |c| {
            vec![
                base("EnergyShield", c.num(1)).tag(mult("JourneyTattooSoul")),
                base("Multiplier:JourneyTattooSoul", 1.0),
            ]
        },
    ),
    (
        "+(%d+) to maximum mana per allocated journey tattoo of the mind",
        |c| {
            vec![
                base("Mana", c.num(1)).tag(mult("JourneyTattooMind")),
                base("Multiplier:JourneyTattooMind", 1.0),
            ]
        },
    ),
];
