//! Lines that only show text, and lines that upstream lists last.

use pob_core::mod_db::KeywordFlags as KF;

use crate::mod_parser::modifier::{ModFields, ally_aura, base, flag, inc, over};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, global_unscalable, mult_at_least, per_stat, percent_stat,
    stat_at_most,
};
use crate::mod_parser::text::{pascal, title};

pub(super) static DISPLAY: &[Special] = &[
    // Display-only modifiers
    ("extra gore", |_| Vec::new()),
    ("prefixes:", |_| Vec::new()),
    ("suffixes:", |_| Vec::new()),
    (
        "while your passive skill tree connects to a class' starting location, you gain:",
        |_| Vec::new(),
    ),
    (
        "socketed lightning spells [hd][ae][va][el] (%d+)%% increased spell damage if triggered",
        |_| Vec::new(),
    ),
    (
        "manifeste?d? dancing dervishe?s? disables both weapon slots",
        |_| Vec::new(),
    ),
    (
        "manifeste?d? dancing dervishe?s? dies? when rampage ends",
        |_| Vec::new(),
    ),
    ("survival", |_| Vec::new()),
    (
        "you can have two different banners at the same time",
        |_| Vec::new(),
    ),
    ("[%+%-](%d+) prefix modifiers? allowed", |_| Vec::new()),
    ("[%+%-](%d+) suffix modifiers? allowed", |_| Vec::new()),
    ("can have a second enchantment modifier", |_| Vec::new()),
    ("can have (%d+) additional enchantment modifiers", |_| {
        Vec::new()
    }),
    ("this item can be anointed by cassia", |_| Vec::new()),
    ("can be anointed", |_| Vec::new()),
    ("implicit modifiers cannot be changed", |_| Vec::new()),
    ("has a crucible passive skill tree", |_| Vec::new()),
    ("has elder, shaper and all conqueror influences", |_| {
        Vec::new()
    }),
    ("has a two handed sword crucible passive skill tree", |_| {
        Vec::new()
    }),
    (
        "has a crucible passive skill tree with only support passive skills",
        |_| Vec::new(),
    ),
    (
        "crucible passive skill tree is removed if this modifier is removed",
        |_| Vec::new(),
    ),
    ("all sockets are white", |_| Vec::new()),
    ("cannot roll (%a+) modifiers", |_| Vec::new()),
    ("cannot roll modifiers of non%-(%a+) damage types", |_| {
        Vec::new()
    }),
    (
        "every (%d+) seconds, regenerate (%d+)%% of life over one second",
        |c| {
            vec![
                base("LifeRegenPercent", c.num(2)).tag(cond("LifeRegenBurstFull")),
                base("LifeRegenPercent", c.num(2) / c.num(1)).tag(cond("LifeRegenBurstAvg")),
            ]
        },
    ),
    (
        "every (%d+) seconds, regenerate (%d+)%% of life over one second if (%d+) (%a+) items are equipped",
        |c| {
            vec![
                base("LifeRegenPercent", c.num(2))
                    .tag(cond("LifeRegenBurstFull"))
                    .tag(mult_at_least(
                        &format!("{}Item", title(c.text(4))),
                        c.num(3),
                    )),
                base("LifeRegenPercent", c.num(2) / c.num(1))
                    .tag(cond("LifeRegenBurstAvg"))
                    .tag(mult_at_least(
                        &format!("{}Item", title(c.text(4))),
                        c.num(3),
                    )),
            ]
        },
    ),
    ("take no extra damage from critical strikes", |_| {
        vec![base("ReduceCritExtraDamage", 100.0).tag(global_unscalable())]
    }),
    (
        "take no extra damage from critical strikes if you've cast (.-) in the past (%d+) seconds",
        |c| {
            vec![
                base("ReduceCritExtraDamage", 100.0)
                    .tag(global_unscalable())
                    .tag(cond(&format!("SelfCast{}", pascal(c.text(1))))),
            ]
        },
    ),
    (
        "take no extra damage from critical strikes if you have a magic ring in left slot",
        |_| {
            vec![
                base("ReduceCritExtraDamage", 100.0)
                    .tag(global_unscalable())
                    .tag(cond("MagicItemInRing 1")),
            ]
        },
    ),
    (
        "take no extra damage from critical strikes if energy shield recharge started recently",
        |_| vec![base("ReduceCritExtraDamage", 100.0).tag(cond("EnergyShieldRechargeRecently"))],
    ),
    (
        "you take (%d+)%% reduced extra damage from critical strikes while affected by determination",
        |c| vec![base("ReduceCritExtraDamage", c.num(1)).tag(cond("AffectedByDetermination"))],
    ),
    (
        "you take (%d+)%% reduced extra damage from critical strikes",
        |c| vec![base("ReduceCritExtraDamage", c.num(1))],
    ),
    (
        "you take (%d+)%% increased extra damage from critical strikes",
        |c| vec![base("ReduceCritExtraDamage", -c.num(1))],
    ),
    (
        "you take (%d+)%% reduced extra damage from critical strikes while you have no power charges",
        |c| vec![base("ReduceCritExtraDamage", c.num(1)).tag(stat_at_most("PowerCharges", 0.0))],
    ),
    (
        "you take (%d+)%% reduced extra damage from critical strikes by poisoned enemies",
        |c| vec![base("ReduceCritExtraDamage", c.num(1)).tag(enemy_cond("Poisoned"))],
    ),
    (
        "you take (%d+)%% reduced extra damage from critical strikes by cursed enemies",
        |c| vec![base("ReduceCritExtraDamage", c.num(1)).tag(enemy_cond("Cursed"))],
    ),
    (
        "nearby allies have (%d+)%% chance to block attack damage per (%d+) strength you have",
        |c| vec![ally_aura(base("BlockChance", c.num(1))).tag(per_stat("Str").div(c.num(2)))],
    ),
    (
        "physical skills have (%d+)%% increased duration per (%d+) intelligence",
        |c| {
            vec![
                inc("Duration", c.num(1))
                    .keywords(KF::PHYSICAL)
                    .tag(per_stat("Int").div(c.num(2))),
            ]
        },
    ),
    (
        "y?o?u?r? ?maximum energy shield is equal to (%d+)%% of y?o?u?r? ?maximum life",
        |c| vec![over("EnergyShield", 1.0).tag(percent_stat("Life", c.num(1)))],
    ),
    ("immun[ei]t?y? to elemental ailments while bleeding", |_| {
        vec![flag("ElementalAilmentImmune").tag(cond("Bleeding"))]
    }),
    (
        "mana is increased by (%d+)%% of overcapped lightning resistance",
        |c| {
            vec![
                flag("ManaIncreasedByOvercappedLightningRes"),
                inc("Mana", c.num(1) / 100.0).tag(per_stat("LightningResistOverCap")),
            ]
        },
    ),
    // Item parsing handles these.
    (
        "%d+%% [ir][ne][cd][ru][ec][ae][sd]e?d? ?[%a%s]* modifier magnitudes",
        |_| Vec::new(),
    ),
    (
        "%d+%% [ir][ne][cd][ru][ec][ae][sd]e?d? effect of [sp][ur][fe]fixes",
        |_| Vec::new(),
    ),
    ("[%a%s]* modifier magnitudes are doubled", |_| Vec::new()),
    // The items tab handles these.
    ("can be modified while corrupted", |_| {
        vec![base("CorruptImplicitCount", 5.0)]
    }),
    (
        "can have up to 5 implicit modifiers while item has this modifier",
        |_| Vec::new(),
    ),
];
