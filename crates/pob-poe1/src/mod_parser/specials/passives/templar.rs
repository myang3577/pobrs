//! Lines of the Guardian, the Hierophant, and the Inquisitor.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF};

use crate::mod_parser::modifier::{
    ModFields, ally_aura, aura, base, enemy, flag, inc, max, more, wrapped,
};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::non_damaging_ailments;
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, global_unscalable, mult, mult_at_least, not_cond, per_stat,
};
use crate::mod_parser::text::title;

pub(super) static TEMPLAR: &[Special] = &[
    // Guardian
    (
        "grants armour equal to (%d+)%% of your reserved life to you and nearby allies",
        |c| {
            vec![wrapped(
                "GrantReservedLifeAsAura",
                base("Armour", c.num(1) / 100.0),
            )]
        },
    ),
    (
        "grants armour equal to (%d+)%% of your reserved mana to you and nearby allies",
        |c| {
            vec![wrapped(
                "GrantReservedManaAsAura",
                base("Armour", c.num(1) / 100.0),
            )]
        },
    ),
    (
        "grants maximum energy shield equal to (%d+)%% of your reserved mana to you and nearby allies",
        |c| {
            vec![wrapped(
                "GrantReservedManaAsAura",
                base("EnergyShield", c.num(1) / 100.0),
            )]
        },
    ),
    ("warcries cost no mana", |_| {
        vec![more("ManaCost", -100.0).keywords(KF::WARCRY)]
    }),
    (
        "%+(%d+)%% chance to block attack damage for %d seconds? every %d seconds",
        |c| vec![base("BlockChance", c.num(1)).tag(cond("BastionOfHopeActive"))],
    ),
    (
        "if you've blocked in the past %d+ seconds, you and nearby allies cannot be stunned",
        |_| {
            vec![
                aura(flag("StunImmune"))
                    .tag(cond("BlockedRecently"))
                    .tag(global_unscalable()),
            ]
        },
    ),
    (
        "if you've attacked recently, you and nearby allies have %+(%d+)%% chance to block attack damage",
        |c| vec![aura(base("BlockChance", c.num(1))).tag(cond("AttackedRecently"))],
    ),
    (
        "if you've cast a spell recently, you and nearby allies have %+(%d+)%% chance to block spell damage",
        |c| vec![aura(base("SpellBlockChance", c.num(1))).tag(cond("CastSpellRecently"))],
    ),
    (
        "while there is at least one nearby ally, you and nearby allies deal (%d+)%% more damage",
        |c| vec![aura(more("Damage", c.num(1))).tag(mult_at_least("NearbyAlly", 1.0))],
    ),
    (
        "while there are at least five nearby allies, you and nearby allies have onslaught",
        |_| vec![aura(flag("Onslaught")).tag(mult_at_least("NearbyAlly", 5.0))],
    ),
    (
        "linked targets and allies in your link beams have %+(%d+)%% to all maximum elemental resistances",
        |c| {
            vec![
                ally_aura(base("ElementalResistMax", c.num(1)).tag(not_cond("AffectedByLink")))
                    .tag(mult_at_least("LinkedTargets", 1.0)),
                wrapped(
                    "ExtraLinkEffect",
                    base("ElementalResistMax", c.num(1)).tag(global_unscalable()),
                ),
            ]
        },
    ),
    (
        "enemies in your link beams cannot apply elemental ailments",
        |_| vec![flag("ElementalAilmentImmune").tag(enemy_cond("BetweenYouAndLinkedTarget"))],
    ),
    (
        "(%d+)%% of damage from hits is taken from your sentinel of radiance's life before you",
        |c| vec![base("takenFromRadianceSentinelBeforeYou", c.num(1))],
    ),
    ("you can inflict %+(%d+) hallowing flame on enemies", |c| {
        vec![base("Multiplier:HallowingFlameMax", c.num(1))]
    }),
    (
        "gain (%d+)%% of (%a+) damage as extra (%a+) damage for each of your hallowing flames that have been removed by an allied hit recently, up to (%d+)%%",
        |c| {
            vec![
                base(
                    &format!("{}DamageGainAs{}", title(c.text(2)), title(c.text(3))),
                    c.num(1),
                )
                .tag(enemy_cond("HallowingFlame"))
                .tag(mult("HallowingFlameStacksRemovedByAlly").limit(c.num(4) / c.num(1))),
            ]
        },
    ),
    (
        "(%d+)%% increased magnitude of hallowing flame you inflict",
        |c| vec![inc("HallowingFlameMagnitude", c.num(1))],
    ),
    // Hierophant
    (
        "you and your totems regenerate ([%d%.]+)%% of life per second for each summoned totem",
        |c| {
            vec![
                base("LifeRegenPercent", c.num(1)).tag(per_stat("TotemsSummoned")),
                base("LifeRegenPercent", c.num(1)).keywords(KF::TOTEM),
            ]
        },
    ),
    (
        "enemies take (%d+)%% increased damage for each of your brands attached to them",
        |c| {
            vec![enemy(
                inc("DamageTaken", c.num(1)).tag(mult("BrandsAttached")),
            )]
        },
    ),
    (
        "non%-damaging ailments have (%d+)%% reduced effect on you while you have arcane surge",
        |c| {
            non_damaging_ailments()
                .map(|ailment| {
                    inc(&format!("Self{ailment}Effect"), -c.num(1))
                        .tag(cond("AffectedByArcaneSurge"))
                })
                .collect()
        },
    ),
    (
        "immun[ei]t?y? to elemental ailments while you have arcane surge",
        |_| vec![flag("ElementalAilmentImmune").tag(cond("AffectedByArcaneSurge"))],
    ),
    (
        "brands have (%d+)%% more activation frequency if (%d+)%% of attached duration expired",
        |c| vec![more("BrandActivationFrequency", c.num(1)).tag(cond("BrandLastQuarter"))],
    ),
    (
        "arcane surge a?l?s?o? ?grants (%d+)%% more spell damage to you",
        |c| vec![max("ArcaneSurgeDamage", c.num(1))],
    ),
    // Inquisitor
    (
        "critical strikes ignore enemy monster elemental resistances",
        |_| vec![flag("IgnoreElementalResistances").tag(cond("CriticalStrike"))],
    ),
    (
        "non%-critical strikes penetrate (%d+)%% of enemy elemental resistances",
        |c| vec![base("ElementalPenetration", c.num(1)).tag(not_cond("CriticalStrike"))],
    ),
    (
        "consecrated ground you create applies (%d+)%% increased damage taken to enemies",
        |c| {
            vec![enemy(
                inc("DamageTakenConsecratedGround", c.num(1)).tag(cond("OnConsecratedGround")),
            )]
        },
    ),
    (
        "you have consecrated ground around you while stationary",
        |_| vec![flag("Condition:OnConsecratedGround").tag(cond("Stationary"))],
    ),
    (
        "consecrated ground you create grants immun[ei]t?y? to elemental ailments to you and allies",
        |_| {
            vec![aura(
                flag("ElementalAilmentImmune").tag(cond("OnConsecratedGround")),
            )]
        },
    ),
    (
        "gain fanaticism for (%d+) seconds on reaching maximum fanatic charges",
        |_| vec![flag("Condition:CanGainFanaticism")],
    ),
    (
        "(%d+)%% increased critical strike chance per point of strength or intelligence, whichever is lower",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .tag(per_stat("Str"))
                    .tag(cond("IntHigherThanStr")),
                inc("CritChance", c.num(1))
                    .tag(per_stat("Int"))
                    .tag(not_cond("IntHigherThanStr")),
            ]
        },
    ),
    (
        "consecrated ground you create causes life regeneration to also recover energy shield for you and allies",
        |_| {
            vec![aura(
                flag("LifeRegenerationRecoversEnergyShield").tag(cond("OnConsecratedGround")),
            )]
        },
    ),
    (
        "(%d+)%% more attack damage for each non%-instant spell you've cast in the past 8 seconds, up to a maximum of (%d+)%%",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(mult("CastLast8Seconds").limit(c.num(2)).limit_total()),
            ]
        },
    ),
];
