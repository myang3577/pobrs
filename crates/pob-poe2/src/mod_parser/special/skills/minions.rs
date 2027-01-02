//! Minions.

use pob_core::mod_db::{ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    base, capitalize, flag, inc, list, minion, more, set, skill_mod,
};
use crate::mod_parser::tags::{
    TagFields, actor_condition, any_condition, any_skill_type, at_least, base_flag, condition,
    multiplier, per_stat, percent_stat, skill_type, stat_at_least,
};

special_lines! {
    pub(in crate::mod_parser) static MINIONS |c| {
        "minions revive (%d+)%% faster" => [inc("MinionRevivalSpeed", c.num(1))],
        "minions revive (%d+)%% slower" => [inc("MinionRevivalSpeed", -c.num(1))],
        "your strength is added to your minions" => [flag("StrengthAddedToMinions")],
        "your dexterity is added to your minions" => [flag("DexterityAddedToMinions")],
        "companions gain your dexterity" => [flag("DexterityAddedToCompanions")],
        "companions gain your strength" => [flag("StrengthAddedToCompanions")],
        "half of your strength is added to your minions" => [flag("HalfStrengthAddedToMinions")],
        "your minions are gigantic" => [minion(&flag("Gigantic"))],
        "minions created recently have (%d+)%% increased attack and cast speed" => [
            minion(&inc("Speed", c.num(1))).with_tag(condition("MinionsCreatedRecently")),
        ],
        "minions created recently have (%d+)%% increased movement speed" => [
            minion(&inc("MovementSpeed", c.num(1))).with_tag(condition("MinionsCreatedRecently")),
        ],
        "minions poison enemies on hit" => [minion(&base("PoisonChance", 100.0))],
        "minions have (%d+)%% chance to poison enemies on hit" => [
            minion(&base("PoisonChance", c.num(1))),
        ],
        "(%d+)%% increased minion damage if you have hit recently" => [
            minion(&inc("Damage", c.num(1))).with_tag(condition("HitRecently")),
        ],
        "(%d+)%% increased minion damage if you've used a minion skill recently" => [
            minion(&inc("Damage", c.num(1))).with_tag(condition("UsedMinionSkillRecently")),
        ],
        "minions deal (%d+)%% increased damage if you've used a minion skill recently" => [
            minion(&inc("Damage", c.num(1))).with_tag(condition("UsedMinionSkillRecently")),
        ],
        "minions have (%d+)%% increased attack and cast speed if you or your minions have killed recently" => [
            minion(&inc("Speed", c.num(1)))
                .with_tag(any_condition(&["KilledRecently", "MinionsKilledRecently"])),
        ],
        "minions gain (%d+)%% of their maximum life as extra maximum energy shield" => [
            minion(&base("EnergyShield", 1.0).with_tag(percent_stat("Life", c.num(1)))),
        ],
        "(%d+)%% increased minion attack speed per (%d+) dexterity" => [
            minion(&inc("Speed", c.num(1)).with_flags(ModFlags::ATTACK))
                .with_tag(per_stat("Dex").div(c.num(2))),
        ],
        "(%d+)%% increased minion movement speed per (%d+) dexterity" => [
            minion(&inc("MovementSpeed", c.num(1))).with_tag(per_stat("Dex").div(c.num(2))),
        ],
        "minions deal (%d+)%% increased damage per (%d+) dexterity" => [
            minion(&inc("Damage", c.num(1))).with_tag(per_stat("Dex").div(c.num(2))),
        ],
        "minions' resistances are equal to yours" => [
            minion(&set("FireResist", 1.0).with_tag(per_stat("FireResist").actor("parent"))),
            minion(&set("ColdResist", 1.0).with_tag(per_stat("ColdResist").actor("parent"))),
            minion(&set("LightningResist", 1.0).with_tag(per_stat("LightningResist").actor("parent"))),
            minion(&set("ChaosResist", 1.0).with_tag(per_stat("ChaosResist").actor("parent"))),
        ],
        "minions have (%d+)%% chance to deal double damage while they are on full life" => [
            minion(&base("DoubleDamageChance", c.num(1)).with_tag(condition("FullLife"))),
        ],
        "(%d+)%% increased golem damage for each type of golem you have summoned" => [
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "HavePhysicalGolem")))
                .with_tag(skill_type("Golem")),
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "HaveLightningGolem")))
                .with_tag(skill_type("Golem")),
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "HaveColdGolem")))
                .with_tag(skill_type("Golem")),
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "HaveFireGolem")))
                .with_tag(skill_type("Golem")),
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "HaveChaosGolem")))
                .with_tag(skill_type("Golem")),
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "HaveCarrionGolem")))
                .with_tag(skill_type("Golem")),
        ],
        "can summon up to (%d) additional golems? at a time" => [
            base("ActiveGolemLimit", c.num(1)),
        ],
        "%+(%d) to maximum number of sentinels of purity" => [
            base("ActiveSentinelOfPurityLimit", c.num(1)),
        ],
        "if you have 3 primordial jewels, can summon up to (%d) additional golems? at a time" => [
            base("ActiveGolemLimit", c.num(1)).with_tag(at_least("PrimordialItem", 3.0)),
        ],
        "golems regenerate (%d)%% of their maximum life per second" => [
            minion(&base("LifeRegenPercent", c.num(1))).with_tag(skill_type("Golem")),
        ],
        "summoned golems regenerate (%d)%% of their life per second" => [
            minion(&base("LifeRegenPercent", c.num(1))).with_tag(skill_type("Golem")),
        ],
        "summoned carrion golems impale on hit if you have the same number of them as summoned chaos golems" => [
            minion(&base("ImpaleChance", 100.0).with_tag(actor_condition("parent", "CarrionEqualChaosGolem")).with_tag(actor_condition("parent", "HaveChaosGolem")))
                .with_tag(ModTag::skill_name(&["Summon Carrion Golem"])),
        ],
        "summoned chaos golems impale on hit if you have the same number of them as summoned stone golems" => [
            minion(&base("ImpaleChance", 100.0).with_tag(actor_condition("parent", "ChaosEqualStoneGolem")).with_tag(actor_condition("parent", "HavePhysicalGolem")))
                .with_tag(ModTag::skill_name(&["Summon Chaos Golem"])),
        ],
        "summoned stone golems impale on hit if you have the same number of them as summoned carrion golems" => [
            minion(&base("ImpaleChance", 100.0).with_tag(actor_condition("parent", "StoneEqualCarrionGolem")).with_tag(actor_condition("parent", "HaveCarrionGolem")))
                .with_tag(ModTag::skill_name(&["Summon Stone Golem"])),
        ],
        "maximum life of summoned elemental golems is doubled" => [
            minion(&more("Life", 100.0))
                .with_tag(skill_type("Golem"))
                .with_tag(any_skill_type(&["Lightning", "Cold", "Fire"])),
        ],
        "golems summoned in the past 8 seconds deal (%d+)%% increased damage" => [
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "SummonedGolemInPast8Sec")))
                .with_tag(skill_type("Golem")),
        ],
        "raised zombies and spectres gain adrenaline for 8 seconds when raised" => [
            minion(&flag("Condition:Adrenaline"))
                .with_tag(condition("SummonedSpectreInPast8Sec"))
                .with_tag(ModTag::skill_name(&["Raise Spectre"])),
            minion(&flag("Condition:Adrenaline"))
                .with_tag(condition("SummonedZombieInPast8Sec"))
                .with_tag(ModTag::skill_name(&["Raise Zombie"])),
        ],
        "gain onslaught for 10 seconds when you cast socketed golem skill" => [
            flag("Condition:Onslaught").with_tag(condition("SummonedGolemInPast10Sec")),
        ],
        "s?u?m?m?o?n?e?d? ?raging spirits' hits always ignite" => [
            minion(&base("EnemyIgniteChance", 100.0))
                .with_tag(ModTag::skill_name(&["Summon Raging Spirit"])),
        ],
        "raised zombies have avatar of fire" => [
            minion(&list("Keystone", "Avatar of Fire".into()))
                .with_tag(ModTag::skill_name(&["Raise Zombie"])),
        ],
        "raised zombies take ([%d%.]+)%% of their maximum life per second as fire damage" => [
            minion(&base("FireDegen", 1.0).with_tag(percent_stat("Life", c.num(1))))
                .with_tag(ModTag::skill_name(&["Raise Zombie"])),
        ],
        "maximum number of summoned raging spirits is (%d+)" => [
            set("ActiveRagingSpiritLimit", c.num(1)),
        ],
        "maximum number of summoned phantasms is (%d+)" => [set("ActivePhantasmLimit", c.num(1))],
        "summoned raging spirits have diamond shrine and massive shrine buffs" => [
            minion(&flag("Condition:DiamondShrine"))
                .with_tag(ModTag::skill_name(&["Summon Raging Spirit"])),
            minion(&flag("Condition:MassiveShrine"))
                .with_tag(ModTag::skill_name(&["Summon Raging Spirit"])),
        ],
        "summoned phantasms have diamond shrine and massive shrine buffs" => [
            minion(&flag("Condition:DiamondShrine"))
                .with_tag(ModTag::skill_name(&["Summon Phantasm"])),
            minion(&flag("Condition:MassiveShrine"))
                .with_tag(ModTag::skill_name(&["Summon Phantasm"])),
        ],
        "minions deal no non%-physical damage" => [
            minion(&flag("DealNoLightning")),
            minion(&flag("DealNoCold")),
            minion(&flag("DealNoFire")),
            minion(&flag("DealNoChaos")),
        ],
        "minions deal no non%-lightning damage" => [
            minion(&flag("DealNoPhysical")),
            minion(&flag("DealNoLCold")),
            minion(&flag("DealNoFire")),
            minion(&flag("DealNoChaos")),
        ],
        "minions deal no non%-cold damage" => [
            minion(&flag("DealNoPhysical")),
            minion(&flag("DealNoLightning")),
            minion(&flag("DealNoFire")),
            minion(&flag("DealNoChaos")),
        ],
        "minions deal no non%-fire damage" => [
            minion(&flag("DealNoPhysical")),
            minion(&flag("DealNoLightning")),
            minion(&flag("DealNoCold")),
            minion(&flag("DealNoChaos")),
        ],
        "minions deal no non%-chaos damage" => [
            minion(&flag("DealNoPhysical")),
            minion(&flag("DealNoLightning")),
            minion(&flag("DealNoCold")),
            minion(&flag("DealNoFire")),
        ],
        "minions convert (%d+)%% of (.+) damage to (.+) damage" => [
            minion(&base(&format!("{}DamageConvertTo{}", capitalize(c.text(2)), capitalize(c.text(3))), c.num(1))),
        ],
        "summoned skeletons have avatar of fire" => [
            minion(&list("Keystone", "Avatar of Fire".into()))
                .with_tag(ModTag::skill_name(&["Summon Skeletons"])),
        ],
        "summoned skeletons take ([%d%.]+)%% of their maximum life per second as fire damage" => [
            minion(&base("FireDegen", 1.0).with_tag(percent_stat("Life", c.num(1))))
                .with_tag(ModTag::skill_name(&["Summon Skeletons"])),
        ],
        "summoned skeletons have (%d+)%% chance to wither enemies for (%d+) seconds on hit" => [
            skill_mod(&flag("Condition:CanWither"))
                .with_tag(ModTag::skill_name(&["Summon Skeletons"])),
        ],
        "summoned skeletons have (%d+)%% of physical damage converted to chaos damage" => [
            minion(&base("PhysicalDamageConvertToChaos", c.num(1)))
                .with_tag(ModTag::skill_name(&["Summon Skeletons"])),
        ],
        "summoned skeletons gain added chaos damage equal to (%d+)%% of maximum energy shield on your equipped shield" => [
            minion(&base("ChaosMin", 1.0).with_tag(percent_stat("EnergyShieldOnWeapon 2", c.num(1)).actor("parent"))),
            minion(&base("ChaosMax", 1.0).with_tag(percent_stat("EnergyShieldOnWeapon 2", c.num(1)).actor("parent"))),
        ],
        "skeletons gain added chaos damage equal to (%d+)%% of maximum energy shield on your equipped shield" => [
            minion(&base("ChaosMin", 1.0).with_tag(percent_stat("EnergyShieldOnWeapon 2", c.num(1)).actor("parent"))),
            minion(&base("ChaosMax", 1.0).with_tag(percent_stat("EnergyShieldOnWeapon 2", c.num(1)).actor("parent"))),
        ],
        "minions convert (%d+)%% of (.+) damage to (.+) damage per (.+) socket" => [
            minion(&base(&format!("{}DamageConvertTo{}", capitalize(c.text(2)), capitalize(c.text(3))), c.num(1)))
                .with_tag(multiplier(&format!("{}SocketIn{{SlotName}}", capitalize(c.text(4))))),
        ],
        "minions have a (%d+)%% chance to impale on hit with attacks" => [
            minion(&base("ImpaleChance", c.num(1))),
        ],
        "minions from herald skills deal (%d+)%% more damage" => [
            minion(&more("Damage", c.num(1))).with_tag(skill_type("Herald")),
        ],
        "minions have (%d+)%% increased movement speed for each herald affecting you" => [
            minion(&inc("MovementSpeed", c.num(1)).with_tag(multiplier("Herald").actor("parent"))),
        ],
        "minions deal (%d+)%% increased damage while you are affected by a herald" => [
            minion(&inc("Damage", c.num(1)).with_tag(actor_condition("parent", "AffectedByHerald"))),
        ],
        "minions have (%d+)%% increased attack and cast speed while you are affected by a herald" => [
            minion(&inc("Speed", c.num(1)).with_tag(actor_condition("parent", "AffectedByHerald"))),
        ],
        "minions have unholy might" => [minion(&flag("Condition:UnholyMight"))],
        "summoned skeleton warriors a?n?d? ?s?o?l?d?i?e?r?s? ?wield a? ?c?o?p?y? ?o?f? ?this weapon while in your main hand" => [
        ],
        "each summoned phantasm grants you phantasmal might" => [flag("Condition:PhantasmalMight")],
        "minions have (%d+)%% increased critical hit chance per maximum power charge you have" => [
            minion(&inc("CritChance", c.num(1)).with_tag(multiplier("PowerChargeMax").actor("parent"))),
        ],
        "minions' base attack critical hit chance is equal to the critical hit chance of your main hand weapon" => [
            minion(&flag("AttackCritIsEqualToParentMainHand").with_flags(ModFlags::ATTACK)),
        ],
        "minions can hear the whispers for 5 seconds after they deal a critical hit" => [
            minion(&inc("Damage", 50.0).with_tag(condition("NeverCrit").negated())),
            minion(&inc("Speed", 50.0).with_flags(ModFlags::ATTACK).with_tag(condition("NeverCrit").negated())),
            minion(&base("ChaosDegen", 1.0).with_tag(percent_stat("Life", 20.0)).with_tag(condition("NeverCrit").negated())),
        ],
        "chaos damage t?a?k?e?n? ?does not bypass minions' energy shield" => [
            minion(&flag("ChaosNotBypassEnergyShield")),
        ],
        "while minions have energy shield, their hits ignore monster elemental resistances" => [
            minion(&flag("IgnoreElementalResistances").with_tag(stat_at_least("EnergyShield", 1.0))),
        ],
        "summoned arbalists' projectiles pierce (%d+) additional targets" => [
            minion(&base("PierceCount", c.num(1)))
                .with_tag(ModTag::skill_name(&["Summon Arbalists"])),
        ],
        "summoned arbalists' projectiles fork" => [
            minion(&flag("ForkOnce")).with_tag(ModTag::skill_name(&["Summon Arbalists"])),
            minion(&base("ForkCountMax", 1.0)).with_tag(ModTag::skill_name(&["Summon Arbalists"])),
        ],
        "summoned arbalists' projectiles chain %+(%d+) times" => [
            minion(&base("ChainCountMax", c.num(1)))
                .with_tag(ModTag::skill_name(&["Summon Arbalists"])),
        ],
        "summoned arbalists have (%d+)%% chance to inflict (.+) exposure on hit" => [
            base(&format!("{}ExposureChance", capitalize(c.text(2))), c.num(1))
                .with_tag(ModTag::skill_name(&["Summon Arbalists"])),
        ],
        "summoned arbalists convert (%d+)%% of (.+) damage to (.+) damage" => [
            minion(&base(&format!("{}DamageConvertTo{}", capitalize(c.text(2)), capitalize(c.text(3))), c.num(1)))
                .with_tag(ModTag::skill_name(&["Summon Arbalists"])),
        ],
        "summoned arbalists have (%d+)%% chance to freeze, shock, and ignite" => [
            minion(&base("EnemyFreezeChance", c.num(1)))
                .with_tag(ModTag::skill_name(&["Summon Arbalists"])),
            minion(&base("EnemyShockChance", c.num(1)))
                .with_tag(ModTag::skill_name(&["Summon Arbalists"])),
            minion(&base("EnemyIgniteChance", c.num(1)))
                .with_tag(ModTag::skill_name(&["Summon Arbalists"])),
        ],
        "skeleton warriors are permanent minions and follow you" => [
            flag("RaisedSkeletonPermanentDuration")
                .with_tag(ModTag::skill_name(&["Summon Skeletons"])),
        ],
        "summoned skeleton warriors are permanent and follow you" => [
            flag("RaisedSkeletonPermanentDuration")
                .with_tag(ModTag::skill_name(&["Summon Skeletons"])),
        ],
        "minions recoup (%d+)%% of damage taken as life" => [minion(&base("LifeRecoup", c.num(1)))],
        "temporary minion skills have %+(%d+) to limit of minions summoned" => [
            base("ActiveMinionLimit", c.num(1)).with_tag(base_flag("duration")),
        ],
        "every five rage also grants you (%d+)%% increased movement speed" => [
            inc("MovementSpeed", c.num(1)).with_tag(per_stat("Rage").div(5.0)),
        ],
        "every rage also grants you (%d+)%% increased minion damage" => [
            minion(&inc("Damage", c.num(1)).with_tag(multiplier("RageEffect").actor("player"))),
        ],
        "every five rage also grants you (%d+)%% increased minion attack speed" => [
            minion(
                &inc("Speed", c.num(1))
                    .with_flags(ModFlags::ATTACK)
                    .with_tag(multiplier("RageEffect").div(5.0).actor("player")),
            ),
        ],
        "every rage also grants you (%d+)%% increased minion attack speed" => [
            minion(&inc("Speed", c.num(1)).with_flags(ModFlags::ATTACK).with_tag(multiplier("RageEffect").actor("player"))),
        ],
    }
}
