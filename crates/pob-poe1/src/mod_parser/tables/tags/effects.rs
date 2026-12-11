//! Phrases that depend on effects on the player and its summons.

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{
    TagFields, any_cond, cond, mult, mult_at_least, not_cond, stat_at_least,
};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static EFFECTS: &[PartEntry] = &[
    ("during soul gain prevention", |_| {
        part().tag(cond("SoulGainPrevention"))
    }),
    ("if you detonated mines recently", |_| {
        part().tag(cond("DetonatedMinesRecently"))
    }),
    ("if you detonated a mine recently", |_| {
        part().tag(cond("DetonatedMinesRecently"))
    }),
    ("if you[' ]h?a?ve detonated a mine recently", |_| {
        part().tag(cond("DetonatedMinesRecently"))
    }),
    ("when your mine is detonated targeting an enemy", |_| {
        part().tag(cond("DetonatedMinesRecently"))
    }),
    ("when your trap is triggered by an enemy", |_| {
        part().tag(cond("TriggeredTrapsRecently"))
    }),
    ("if energy shield recharge has started recently", |_| {
        part().tag(cond("EnergyShieldRechargeRecently"))
    }),
    (
        "if energy shield recharge has started in the past 2 seconds",
        |_| part().tag(cond("EnergyShieldRechargePastTwoSec")),
    ),
    ("when cast on frostbolt", |_| {
        part().tag(cond("CastOnFrostbolt"))
    }),
    ("branded enemy's", |_| {
        part().tag(mult_at_least("BrandsAttachedToEnemy", 1.0))
    }),
    ("to enemies they're attached to", |_| {
        part().tag(mult_at_least("BrandsAttachedToEnemy", 1.0))
    }),
    (
        "for each hit you've taken recently up to a maximum of (%d+)%%",
        |c| part().tag(mult("BeenHitRecently").limit(c.num(1)).limit_total()),
    ),
    ("per enemy hit taken recently", |_| {
        part().tag(mult("BeenHitRecently"))
    }),
    ("for each nearby enemy, up to (%d+)%%", |c| {
        part().tag(mult("NearbyEnemies").limit(c.num(1)).limit_total())
    }),
    ("for each nearby enemy, up to a maximum of (%d+)%%", |c| {
        part().tag(mult("NearbyEnemies").limit(c.num(1)).limit_total())
    }),
    ("while you have iron reflexes", |_| {
        part().tag(cond("HaveIronReflexes"))
    }),
    ("while you do not have iron reflexes", |_| {
        part().tag(not_cond("HaveIronReflexes"))
    }),
    ("while you have elemental overload", |_| {
        part().tag(cond("HaveElementalOverload"))
    }),
    ("while you do not have elemental overload", |_| {
        part().tag(not_cond("HaveElementalOverload"))
    }),
    ("while you have resolute technique", |_| {
        part().tag(cond("HaveResoluteTechnique"))
    }),
    ("while you do not have resolute technique", |_| {
        part().tag(not_cond("HaveResoluteTechnique"))
    }),
    ("while you have avatar of fire", |_| {
        part().tag(cond("HaveAvatarOfFire"))
    }),
    ("while you do not have avatar of fire", |_| {
        part().tag(not_cond("HaveAvatarOfFire"))
    }),
    ("if you have a summoned golem", |_| {
        part().tag(any_cond(&[
            "HavePhysicalGolem",
            "HaveLightningGolem",
            "HaveColdGolem",
            "HaveFireGolem",
            "HaveChaosGolem",
            "HaveCarrionGolem",
        ]))
    }),
    ("while you have a summoned golem", |_| {
        part().tag(any_cond(&[
            "HavePhysicalGolem",
            "HaveLightningGolem",
            "HaveColdGolem",
            "HaveFireGolem",
            "HaveChaosGolem",
            "HaveCarrionGolem",
        ]))
    }),
    ("if a minion has died recently", |_| {
        part().tag(cond("MinionsDiedRecently"))
    }),
    ("if a minion has been killed recently", |_| {
        part().tag(cond("MinionsDiedRecently"))
    }),
    ("while you have sacrificial zeal", |_| {
        part().tag(cond("SacrificialZeal"))
    }),
    ("while sane", |_| part().tag(not_cond("Insane"))),
    ("while insane", |_| part().tag(cond("Insane"))),
    ("while you have defiance", |_| {
        part().tag(mult_at_least("Defiance", 1.0))
    }),
    ("while affected by glorious madness", |_| {
        part().tag(cond("AffectedByGloriousMadness"))
    }),
    ("if you have reserved life and mana", |_| {
        part()
            .tag(stat_at_least("LifeReserved", 1.0))
            .tag(stat_at_least("ManaReserved", 1.0))
    }),
    ("if you've shattered an enemy recently", |_| {
        part().tag(cond("ShatteredEnemyRecently"))
    }),
    ("while affected by no flasks?", |_| {
        part().tag(not_cond("UsingFlask"))
    }),
    ("while affected by flasks?", |_| {
        part().tag(cond("UsingFlask"))
    }),
];
