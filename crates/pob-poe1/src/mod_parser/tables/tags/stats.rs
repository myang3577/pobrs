//! Phrases that depend on a stat.

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{
    TagFields, cond, distance_ramp, global_limit, mult_at_least, per_stat, per_stats,
    stat_at_least, stat_at_most,
};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static STATS: &[PartEntry] = &[
    // Per stat
    ("per (%d+)%% of maximum mana they reserve", |c| {
        part().tag(per_stat("ManaReservedPercent").div(c.num(1)))
    }),
    ("for each (%d+)%% of life reserved", |c| {
        part().tag(per_stat("LifeReservedPercent").div(c.num(1)))
    }),
    ("per (%d+) strength", |c| {
        part().tag(per_stat("Str").div(c.num(1)))
    }),
    ("per dexterity", |_| part().tag(per_stat("Dex"))),
    ("per (%d+) dexterity", |c| {
        part().tag(per_stat("Dex").div(c.num(1)))
    }),
    ("per (%d+) intelligence", |c| {
        part().tag(per_stat("Int").div(c.num(1)))
    }),
    ("per (%d+) omniscience", |c| {
        part().tag(per_stat("Omni").div(c.num(1)))
    }),
    ("per (%d+) total attributes", |c| {
        part().tag(per_stats(&["Str", "Dex", "Int"]).div(c.num(1)))
    }),
    ("per (%d+) of your lowest attribute", |c| {
        part().tag(per_stat("LowestAttribute").div(c.num(1)))
    }),
    ("per (%d+) reserved life", |c| {
        part().tag(per_stat("LifeReserved").div(c.num(1)))
    }),
    ("per (%d+) unreserved maximum mana", |c| {
        part().tag(per_stat("ManaUnreserved").div(c.num(1)))
    }),
    ("per (%d+) unreserved maximum mana, up to (%d+)%%", |c| {
        part().tag(
            per_stat("ManaUnreserved")
                .div(c.num(1))
                .limit(c.num(2))
                .limit_total(),
        )
    }),
    ("per (%d+) armour", |c| {
        part().tag(per_stat("Armour").div(c.num(1)))
    }),
    ("per (%d+) evasion rating", |c| {
        part().tag(per_stat("Evasion").div(c.num(1)))
    }),
    ("per (%d+) evasion rating, up to (%d+)%%", |c| {
        part().tag(
            per_stat("Evasion")
                .div(c.num(1))
                .limit(c.num(2))
                .limit_total(),
        )
    }),
    ("per (%d+) maximum energy shield", |c| {
        part().tag(per_stat("EnergyShield").div(c.num(1)))
    }),
    ("per (%d+) player maximum energy shield", |c| {
        part().tag(per_stat("EnergyShield").actor("player").div(c.num(1)))
    }),
    ("per (%d+) maximum life", |c| {
        part().tag(per_stat("Life").div(c.num(1)))
    }),
    (
        "per (%d+) of maximum life or maximum mana, whichever is lower",
        |c| part().tag(per_stat("LowestOfMaximumLifeAndMaximumMana").div(c.num(1))),
    ),
    ("per (%d+) player maximum life", |c| {
        part().tag(per_stat("Life").actor("player").div(c.num(1)))
    }),
    ("per (%d+) maximum mana", |c| {
        part().tag(per_stat("Mana").div(c.num(1)))
    }),
    ("per (%d+) maximum mana, up to (%d+)%%", |c| {
        part().tag(per_stat("Mana").div(c.num(1)).limit(c.num(2)).limit_total())
    }),
    ("per (%d+) maximum mana, up to a maximum of (%d+)%%", |c| {
        part().tag(per_stat("Mana").div(c.num(1)).limit(c.num(2)).limit_total())
    }),
    ("per soul required", |_| part().tag(per_stat("SoulCost"))),
    ("per (%d+) accuracy rating", |c| {
        part().tag(per_stat("Accuracy").div(c.num(1)))
    }),
    ("per (%d+)%% block chance", |c| {
        part().tag(per_stat("BlockChance").div(c.num(1)))
    }),
    ("per (%d+)%% chance to block on equipped shield", |c| {
        part().tag(per_stat("ShieldBlockChance").div(c.num(1)))
    }),
    ("per (%d+)%% chance to block attack damage", |c| {
        part().tag(per_stat("BlockChance").div(c.num(1)))
    }),
    ("per (%d+)%% chance to block spell damage", |c| {
        part().tag(per_stat("SpellBlockChance").div(c.num(1)))
    }),
    (
        "per (%d+) of the lowest of armour and evasion rating",
        |c| part().tag(per_stat("LowestOfArmourAndEvasion").div(c.num(1))),
    ),
    ("per (%d+) energy shield on equipped gloves", |c| {
        part().tag(per_stat("EnergyShieldOnGloves").div(c.num(1)))
    }),
    ("per (%d+) maximum energy shield on helmet", |c| {
        part().tag(per_stat("EnergyShieldOnHelmet").div(c.num(1)))
    }),
    ("per (%d+) maximum energy shield on equipped helmet", |c| {
        part().tag(per_stat("EnergyShieldOnHelmet").div(c.num(1)))
    }),
    ("per (%d+) energy shield on equipped helmet", |c| {
        part().tag(per_stat("EnergyShieldOnHelmet").div(c.num(1)))
    }),
    ("per (%d+) energy shield on equipped boots", |c| {
        part().tag(per_stat("EnergyShieldOnBoots").div(c.num(1)))
    }),
    ("per (%d+) energy shield on equipped body armour", |c| {
        part().tag(per_stat("EnergyShieldOnBody Armour").div(c.num(1)))
    }),
    ("per (%d+) maximum energy shield on equipped shield", |c| {
        part().tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(1)))
    }),
    ("per (%d+) maximum energy shield on shield", |c| {
        part().tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(1)))
    }),
    ("per (%d+) evasion rating on equipped gloves", |c| {
        part().tag(per_stat("EvasionOnGloves").div(c.num(1)))
    }),
    ("per (%d+) evasion rating on equipped helmet", |c| {
        part().tag(per_stat("EvasionOnHelmet").div(c.num(1)))
    }),
    ("per (%d+) evasion on equipped boots", |c| {
        part().tag(per_stat("EvasionOnBoots").div(c.num(1)))
    }),
    ("per (%d+) evasion on boots", |c| {
        part().tag(per_stat("EvasionOnBoots").div(c.num(1)))
    }),
    ("per (%d+) evasion rating on equipped boots", |c| {
        part().tag(per_stat("EvasionOnBoots").div(c.num(1)))
    }),
    ("per (%d+) evasion rating on body armour", |c| {
        part().tag(per_stat("EvasionOnBody Armour").div(c.num(1)))
    }),
    ("per (%d+) evasion rating on equipped body armour", |c| {
        part().tag(per_stat("EvasionOnBody Armour").div(c.num(1)))
    }),
    ("per (%d+) evasion rating on equipped shield", |c| {
        part().tag(per_stat("EvasionOnWeapon 2").div(c.num(1)))
    }),
    ("per (%d+) armour on gloves", |c| {
        part().tag(per_stat("ArmourOnGloves").div(c.num(1)))
    }),
    ("per (%d+) armour on equipped gloves", |c| {
        part().tag(per_stat("ArmourOnGloves").div(c.num(1)))
    }),
    ("per (%d+) armour on equipped helmet", |c| {
        part().tag(per_stat("ArmourOnHelmet").div(c.num(1)))
    }),
    ("per (%d+) armour on equipped boots", |c| {
        part().tag(per_stat("ArmourOnBoots").div(c.num(1)))
    }),
    ("per (%d+) armour on equipped body armour", |c| {
        part().tag(per_stat("ArmourOnBody Armour").div(c.num(1)))
    }),
    ("per (%d+) armour on equipped shield", |c| {
        part().tag(per_stat("ArmourOnWeapon 2").div(c.num(1)))
    }),
    ("per (%d+) armour or evasion rating on shield", |c| {
        part().tag(per_stats(&["ArmourOnWeapon 2", "EvasionOnWeapon 2"]).div(c.num(1)))
    }),
    (
        "per (%d+) armour or evasion rating on equipped shield",
        |c| part().tag(per_stats(&["ArmourOnWeapon 2", "EvasionOnWeapon 2"]).div(c.num(1))),
    ),
    ("per (%d+)%% cold resistance", |c| {
        part().tag(per_stat("ColdResist").div(c.num(1)))
    }),
    ("per (%d+)%% fire resistance", |c| {
        part().tag(per_stat("FireResist").div(c.num(1)))
    }),
    ("per (%d+)%% lightning resistance", |c| {
        part().tag(per_stat("LightningResist").div(c.num(1)))
    }),
    ("per (%d+)%% chaos resistance", |c| {
        part().tag(per_stat("ChaosResist").div(c.num(1)))
    }),
    ("per (%d+)%% cold resistance above 75%%", |c| {
        part().tag(per_stat("ColdResistOver75").div(c.num(1)))
    }),
    ("per (%d+)%% lightning resistance above 75%%", |c| {
        part().tag(per_stat("LightningResistOver75").div(c.num(1)))
    }),
    ("per (%d+)%% fire resistance above 75%%", |c| {
        part().tag(per_stat("FireResistOver75").div(c.num(1)))
    }),
    (
        "per (%d+)%% fire, cold, or lightning resistance above 75%%",
        |c| {
            part().tag(
                per_stats(&[
                    "FireResistOver75",
                    "ColdResistOver75",
                    "LightningResistOver75",
                ])
                .div(c.num(1)),
            )
        },
    ),
    ("per (%d+) devotion", |c| {
        part().tag(per_stat("Devotion").actor("parent").div(c.num(1)))
    }),
    (
        "per (%d+)%% missing fire resistance, up to a maximum of (%d+)%%",
        |c| {
            part().tag([
                per_stat("MissingFireResist").div(c.num(1)),
                global_limit(c.num(2), "ReplicaNebulisFire"),
            ])
        },
    ),
    (
        "per (%d+)%% missing cold resistance, up to a maximum of (%d+)%%",
        |c| {
            part().tag([
                per_stat("MissingColdResist").div(c.num(1)),
                global_limit(c.num(2), "ReplicaNebulisCold"),
            ])
        },
    ),
    (
        "per (%d+)%% missing fire, cold, or lightning resistance, up to a maximum of (%d+)%%",
        |c| {
            part().tag([
                per_stats(&[
                    "MissingFireResist",
                    "MissingColdResist",
                    "MissingLightningResist",
                ])
                .div(c.num(1)),
                global_limit(c.num(2), "ReplicaNebulisCold"),
            ])
        },
    ),
    ("per endurance, frenzy or power charge", |_| {
        part().tag(per_stat("TotalCharges"))
    }),
    ("per fortification", |_| {
        part().tag(per_stat("FortificationStacks"))
    }),
    ("per two fortification on you", |_| {
        part().tag(per_stat("FortificationStacks").actor("player").div(2.0))
    }),
    ("per fortification above 20", |_| {
        part().tag(per_stat("FortificationStacksOver20"))
    }),
    ("per totem", |_| part().tag(per_stat("TotemsSummoned"))),
    ("per summoned totem", |_| {
        part().tag(per_stat("TotemsSummoned"))
    }),
    ("for each summoned totem", |_| {
        part().tag(per_stat("TotemsSummoned"))
    }),
    ("per maximum number of summoned totems", |_| {
        part().tag(per_stat("ActiveTotemLimit"))
    }),
    ("for each time they have chained", |_| {
        part().tag(per_stat("Chain"))
    }),
    ("for each time it has chained", |_| {
        part().tag(per_stat("Chain"))
    }),
    ("for each summoned golem", |_| {
        part().tag(per_stat("ActiveGolemLimit"))
    }),
    ("for each golem you have summoned", |_| {
        part().tag(per_stat("ActiveGolemLimit"))
    }),
    ("per summoned golem", |_| {
        part().tag(per_stat("ActiveGolemLimit"))
    }),
    ("per summoned sentinel of purity", |_| {
        part().tag(per_stat("ActiveSentinelOfPurityLimit"))
    }),
    ("per summoned void spawn", |_| {
        part().tag(per_stat("ActiveVoidSpawnLimit"))
    }),
    ("per summoned skeleton", |_| {
        part().tag(per_stat("ActiveSkeletonLimit"))
    }),
    ("per skeleton you own", |_| {
        part().tag(per_stat("ActiveSkeletonLimit").actor("parent"))
    }),
    ("per summoned raging spirit", |_| {
        part().tag(per_stat("ActiveRagingSpiritLimit"))
    }),
    ("per summoned phantasm", |_| {
        part().tag(per_stat("ActivePhantasmLimit"))
    }),
    ("per animated weapon", |_| {
        part().tag(per_stat("ActiveAnimatedWeaponLimit").actor("parent"))
    }),
    ("for each raised zombie", |_| {
        part().tag(per_stat("ActiveZombieLimit"))
    }),
    ("per zombie you own", |_| {
        part().tag(per_stat("ActiveZombieLimit").actor("parent"))
    }),
    ("per raised zombie", |_| {
        part().tag(per_stat("ActiveZombieLimit"))
    }),
    ("per raised spectre", |_| {
        part().tag(per_stat("ActiveSpectreLimit"))
    }),
    ("per spectre you own", |_| {
        part().tag(per_stat("ActiveSpectreLimit").actor("parent"))
    }),
    ("for each remaining chain", |_| {
        part().tag(per_stat("ChainRemaining"))
    }),
    ("for each remaining chain, up to (%d+)%%", |c| {
        part().tag([
            per_stat("ChainRemaining"),
            global_limit(c.num(1), "FollowThrough"),
        ])
    }),
    ("for each enemy pierced", |_| {
        part().tag(per_stat("PiercedCount"))
    }),
    ("for each time they've pierced", |_| {
        part().tag(per_stat("PiercedCount"))
    }),
    // Stat conditions
    ("with (%d+) or more strength", |c| {
        part().tag(stat_at_least("Str", c.num(1)))
    }),
    ("with at least (%d+) strength", |c| {
        part().tag(stat_at_least("Str", c.num(1)))
    }),
    ("w?h?i[lf]e? you have at least (%d+) strength", |c| {
        part().tag(stat_at_least("Str", c.num(1)))
    }),
    ("w?h?i[lf]e? you have at least (%d+) dexterity", |c| {
        part().tag(stat_at_least("Dex", c.num(1)))
    }),
    ("w?h?i[lf]e? you have at least (%d+) intelligence", |c| {
        part().tag(stat_at_least("Int", c.num(1)))
    }),
    ("w?h?i[lf]e? strength is below (%d+)", |c| {
        part().tag(stat_at_most("Str", c.num(1) - 1.0))
    }),
    ("w?h?i[lf]e? dexterity is below (%d+)", |c| {
        part().tag(stat_at_most("Dex", c.num(1) - 1.0))
    }),
    ("w?h?i[lf]e? intelligence is below (%d+)", |c| {
        part().tag(stat_at_most("Int", c.num(1) - 1.0))
    }),
    ("at least (%d+) intelligence", |c| {
        part().tag(stat_at_least("Int", c.num(1)))
    }),
    ("if dexterity is higher than intelligence", |_| {
        part().tag(cond("DexHigherThanInt"))
    }),
    ("if strength is higher than intelligence", |_| {
        part().tag(cond("StrHigherThanInt"))
    }),
    (
        "w?h?i[lf]e? you have at least (%d+) maximum energy shield",
        |c| part().tag(stat_at_least("EnergyShield", c.num(1))),
    ),
    ("against targets they pierce", |_| {
        part().tag(stat_at_least("PierceCount", 1.0))
    }),
    ("against pierced targets", |_| {
        part().tag(stat_at_least("PierceCount", 1.0))
    }),
    ("against enemies within ([%d%.]+) metres?", |c| {
        part().tag(distance_ramp(&[
            (c.num(1) * 10.0, 1.0),
            (c.num(1) * 10.0, 0.0),
        ]))
    }),
    ("to targets they pierce", |_| {
        part().tag(stat_at_least("PierceCount", 1.0))
    }),
    ("that fire a single projectile", |_| {
        part().tag(stat_at_most("ProjectileCount", 1.0))
    }),
    ("w?h?i[lf]e? you have at least (%d+) devotion", |c| {
        part().tag(stat_at_least("Devotion", c.num(1)))
    }),
    ("while you have at least (%d+) rage", |c| {
        part().tag(mult_at_least("Rage", c.num(1)))
    }),
    ("while affected by a unique abyss jewel", |_| {
        part().tag(mult_at_least("UniqueAbyssJewels", 1.0))
    }),
    ("while affected by a rare abyss jewel", |_| {
        part().tag(mult_at_least("RareAbyssJewels", 1.0))
    }),
    ("while affected by a magic abyss jewel", |_| {
        part().tag(mult_at_least("MagicAbyssJewels", 1.0))
    }),
    ("while affected by a normal abyss jewel", |_| {
        part().tag(mult_at_least("NormalAbyssJewels", 1.0))
    }),
    ("while you have at least (%d+) nearby all[yi]e?s?", |c| {
        part().tag(mult_at_least("NearbyAlly", c.num(1)))
    }),
];
