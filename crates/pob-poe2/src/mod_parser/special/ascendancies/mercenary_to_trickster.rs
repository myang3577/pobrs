//! Lines of the ascendancies from Mercenary to Trickster.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    allies_aura, aura, base, capitalize, enemy, entry, flag, inc, list, max, minion, more, set,
    skill_data, skill_mod,
};
use crate::mod_parser::tags::{
    TagFields, at_least, condition, enemy_condition, global_effect, item_condition, multiplier,
    per_stat, percent_stat, skill_type,
};

special_lines! {
    pub(in crate::mod_parser) static MERCENARY_TO_TRICKSTER |c, game| {
        "%+(%d) weapon set passive skill points" => [base("WeaponSetPassivePoints", c.num(1))],
        "(%d+) passive skill points become weapon set skill points" => [
            base("PassivePointsToWeaponSetPoints", c.num(1)),
        ],
        "gain an additional weapon set" => [flag("AdditionalWeaponSet")],
        "your offering skills also affect you" => [
            skill_mod(&skill_data("buffNotPlayer", false.into()))
                .with_tag(ModTag::skill_name(&["Bone Offering", "Flesh Offering", "Spirit Offering", "Blood Offering"])),
        ],
        "your offerings have (%d+)%% reduced effect on you" => [
            skill_mod(&inc("BuffEffectOnPlayer", -c.num(1)))
                .with_tag(ModTag::skill_name(&["Bone Offering", "Flesh Offering", "Spirit Offering", "Blood Offering"])),
        ],
        "your offerings have (%d+)%% increased effect on you" => [
            skill_mod(&inc("BuffEffectOnPlayer", c.num(1)))
                .with_tag(ModTag::skill_name(&["Bone Offering", "Flesh Offering", "Spirit Offering", "Blood Offering"])),
        ],
        "if you've consumed a corpse recently, you and your minions have (%d+)%% increased area of effect" => [
            inc("AreaOfEffect", c.num(1)).with_tag(condition("ConsumedCorpseRecently")),
            minion(&inc("AreaOfEffect", c.num(1))).with_tag(condition("ConsumedCorpseRecently")),
        ],
        "with at least one nearby corpse, you and nearby allies deal (%d+)%% more damage" => [
            aura(&more("Damage", c.num(1))).with_tag(at_least("NearbyCorpse", 1.0)),
        ],
        "with at least one nearby corpse, nearby enemies deal (%d+)%% reduced damage" => [
            enemy(&inc("Damage", -c.num(1))).with_tag(at_least("NearbyCorpse", 1.0)),
        ],
        "for each nearby corpse, you and nearby allies regenerate ([%d%.]+)%% of energy shield per second, up to ([%d%.]+)%% per second" => [
            aura(&base("EnergyShieldRegenPercent", c.num(1)))
                .with_tag(multiplier("NearbyCorpse").limit(c.num(2)).limit_total()),
        ],
        "for each nearby corpse, you and nearby allies regenerate (%d+) mana per second, up to (%d+) per second" => [
            aura(&base("ManaRegen", c.num(1)))
                .with_tag(multiplier("NearbyCorpse").limit(c.num(2)).limit_total()),
        ],
        "(%d+)%% increased attack and cast speed for each corpse consumed recently, up to a maximum of (%d+)%%" => [
            inc("Speed", c.num(1))
                .with_tag(multiplier("CorpseConsumedRecently").limit(c.num(2) / c.num(1))),
        ],
        "enemies near corpses you spawned recently are chilled and shocked" => [
            enemy(&flag("Condition:Chilled")).with_tag(condition("SpawnedCorpseRecently")),
            enemy(&flag("Condition:Shocked")).with_tag(condition("SpawnedCorpseRecently")),
            base("ChillBase", 30.0).with_tag(condition("SpawnedCorpseRecently")),
            base("ShockBase", game?.base_shock_magnitude).with_tag(condition("SpawnedCorpseRecently")),
        ],
        "regenerate (%d+)%% of energy shield over 2 seconds when you consume a corpse" => [
            base("EnergyShieldRegenPercent", c.num(1) / 2.0)
                .with_tag(condition("ConsumedCorpseInPast2Sec")),
        ],
        "regenerate (%d+)%% of mana over 2 seconds when you consume a corpse" => [
            base("ManaRegen", 1.0)
                .with_tag(percent_stat("Mana", c.num(1) / 2.0))
                .with_tag(condition("ConsumedCorpseInPast2Sec")),
        ],
        "corpses you spawn have (%d+)%% increased maximum life" => [inc("CorpseLife", c.num(1))],
        "corpses you spawn have (%d+)%% reduced maximum life" => [inc("CorpseLife", -c.num(1))],
        "minions gain added physical damage equal to (%d+)%% of maximum energy shield on your equipped helmet" => [
            minion(&base("PhysicalMin", 1.0).with_tag(percent_stat("EnergyShieldOnHelmet", c.num(1)).actor("parent"))),
            minion(&base("PhysicalMax", 1.0).with_tag(percent_stat("EnergyShieldOnHelmet", c.num(1)).actor("parent"))),
        ],
        "when you kill an enemy, for each curse on that enemy, gain (%d+)%% of non%-chaos damage as extra chaos damage for 4 seconds" => [
            base("NonChaosDamageGainAsChaos", c.num(1))
                .with_tag(condition("KilledRecently"))
                .with_tag(multiplier("CurseOnEnemy")),
        ],
        "cannot be stunned while you have energy shield" => [
            flag("StunImmune").with_tag(condition("HaveEnergyShield")),
        ],
        "every second, inflict withered on nearby enemies for (%d+) seconds" => [
            flag("Condition:CanWither"),
        ],
        "unwithered enemies are withered for 8 seconds when they enter your presence" => [
            flag("Condition:CanWither"),
        ],
        "nearby hindered enemies deal (%d+)%% reduced damage over time" => [
            enemy(&inc("DamageOverTime", -c.num(1))).with_tag(enemy_condition("Hindered")),
        ],
        "nearby chilled enemies deal (%d+)%% reduced damage with hits" => [
            enemy(&inc("Damage", -c.num(1))).with_tag(enemy_condition("Chilled")),
        ],
        "always poison on hit while using a flask" => [
            base("PoisonChance", 100.0).with_tag(condition("UsingFlask")),
        ],
        "poisons you inflict during any flask effect have (%d+)%% chance to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::POISON)
                .with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to elemental ailments during any flask effect" => [
            flag("ElementalAilmentImmune").with_tag(condition("UsingFlask")),
        ],
        "grant bonuses to non%-channelling skills you use by consuming (%d+) charges from a flask of each of the following types, if possible:" => [
        ],
        "if diamond flask charges are consumed, (%d+)%% increased critical hit chance" => [
            inc("CritChance", c.num(1))
                .with_tag(skill_type("Triggered").negated())
                .with_tag(skill_type("Channel").negated())
                .with_tag(condition("UsingDiamondFlask")),
        ],
        "if bismuth flask charges are consumed, penetrate (%d+)%% elemental resistances" => [
            base("ElementalPenetration", c.num(1))
                .with_tag(skill_type("Triggered").negated())
                .with_tag(skill_type("Channel").negated())
                .with_tag(condition("UsingBismuthFlask")),
        ],
        "if amethyst flask charges are consumed, (%d+)%% of physical damage as extra chaos damage" => [
            base("PhysicalDamageGainAsChaos", c.num(1))
                .with_tag(skill_type("Triggered").negated())
                .with_tag(skill_type("Channel").negated())
                .with_tag(condition("UsingAmethystFlask")),
        ],
        "double the number of your poisons that targets can be affected by at the same time" => [
            flag("PoisonCanStack"),
            more("PoisonStacks", 100.0),
        ],
        "your speed is unaffected by slows" => [flag("UnaffectedBySlows")],
        "(%d+)%% of evasion rating also grants elemental damage reduction" => [
            base("EvasionAppliesToFireDamageTaken", c.num(1)),
            base("EvasionAppliesToColdDamageTaken", c.num(1)),
            base("EvasionAppliesToLightningDamageTaken", c.num(1)),
        ],
        "(%d+)%% of evasion rating also grants chaos damage reduction" => [
            base("EvasionAppliesToChaosDamageTaken", c.num(1)),
        ],
        "cannot be heavy stunned while sprinting" => [
            flag("StunImmune").with_tag(condition("Sprinting")),
        ],
        // Traveller's Wisdom: the attribute nodes offer the options (`PassiveSpec.lua`).
        "attribute passive skills can instead grant (%d+)%% increased damage" => [],
        "attribute passive skills can instead grant (%d+)%% increased defences" => [],
        "attribute passive skills can instead grant (%d+)%% increased cost efficiency" => [],
        "nearby enemies have (%d+)%% less accuracy rating while you have phasing" => [
            enemy(&more("Accuracy", -c.num(1))).with_tag(condition("Phasing")),
        ],
        "immun[ei]t?y? to elemental ailments while phasing" => [
            flag("ElementalAilmentImmune").with_tag(condition("Phasing")),
        ],
        "nearby enemies have fire, cold and lightning exposure while you have phasing, applying %-(%d+)%% to those resistances" => [
            enemy(&base("FireExposure", c.num(1))).with_tag(condition("Phasing")),
            enemy(&base("ColdExposure", c.num(1))).with_tag(condition("Phasing")),
            enemy(&base("LightningExposure", c.num(1))).with_tag(condition("Phasing")),
        ],
        "nearby enemies have fire, cold and lightning exposure while you have phasing" => [
            enemy(&base("FireExposure", 20.0)).with_tag(condition("Phasing")),
            enemy(&base("ColdExposure", 20.0)).with_tag(condition("Phasing")),
            enemy(&base("LightningExposure", 20.0)).with_tag(condition("Phasing")),
        ],
        "hits have (%d+)%% chance to deal (%d+)%% more area damage" => [
            more("Damage", c.num(1) * c.num(2) / 100.0).with_flags(ModFlags::AREA | ModFlags::HIT),
        ],
        "immun[ei]t?y? to ignite and shock" => [flag("IgniteImmune"), flag("ShockImmune")],
        "you gain (%d+)%% increased damage for each trap" => [
            inc("Damage", c.num(1)).with_tag(per_stat("ActiveTrapLimit")),
        ],
        "you gain (%d+)%% increased area of effect for each mine" => [
            inc("AreaOfEffect", c.num(1)).with_tag(per_stat("ActiveMineLimit")),
        ],
        "cannot be stunned while leeching" => [flag("StunImmune").with_tag(condition("Leeching"))],
        "you are immune to bleeding while leeching" => [
            flag("BleedImmune").with_tag(condition("Leeching")),
        ],
        "life leech effects are not removed at full life" => [flag("CanLeechLifeOnFullLife")],
        "life leech effects are not removed when unreserved life is filled" => [
            flag("CanLeechLifeOnFullLife"),
        ],
        "energy shield leech effects from attacks are not removed at full energy shield" => [
            flag("CanLeechEnergyShieldOnFullEnergyShield"),
        ],
        "cannot take reflected physical damage" => [
            more("PhysicalReflectedDamageTaken", -100.0).with_tag(ModTag::Unscalable),
        ],
        "gain (%d+)%% increased movement speed for 20 seconds when you kill an enemy" => [
            inc("MovementSpeed", c.num(1)).with_tag(condition("KilledRecently")),
        ],
        "gain (%d+)%% increased attack speed for 20 seconds when you kill a rare or unique enemy" => [
            inc("Speed", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("KilledUniqueEnemy")),
        ],
        "kill enemies that have (%d+)%% or lower life when hit by your skills" => [
            max("CullPercent", c.num(1)),
        ],
        "you are unaffected by bleeding while leeching" => [
            more("SelfBleedEffect", -100.0).with_tag(condition("Leeching")),
        ],
        "allies in your presence gain added attack damage equal to (%d+)%% of your main hand weapon's damage" => [
            allies_aura(&flag("GainMainHandDmgFromParent")),
            base("Multiplier:MainHandDamageToAllies", c.num(1)),
        ],
        "projectile damage builds pin" => [flag("CanPin").with_flags(ModFlags::PROJECTILE)],
        "totems you place grant embankment auras" => [flag("Condition:StrategicEmbankments")],
        "grants skill: sorcery ward" => [
            flag("Condition:SorceryWard"),
            list("ExtraSkill", entry(&[("skillId", "SorceryWardPlayer".into()), ("level", 1.0.into())])),
        ],
        "sorcery ward's barrier can also take physical and chaos damage from hits" => [
            flag("Condition:CeremonialAblution"),
        ],
        "body armour grants armour also applies to (%a+) damage taken from hits" => [
            base(&format!("ArmourAppliesTo{}DamageTaken", capitalize(c.text(1))), 100.0)
                .with_tag(item_condition("Body Armour").rarity("NORMAL")),
        ],
        "body armour grants %+(%d+)%% of armour also applies to (%a+) damage" => [
            base(&format!("ArmourAppliesTo{}DamageTaken", capitalize(c.text(2))), c.num(1))
                .with_tag(item_condition("Body Armour").rarity("NORMAL")),
        ],
        "body armour grants hits against you have (%d+)%% reduced critical damage bonus" => [
            base("ReduceCritExtraDamage", c.num(1))
                .with_tag(item_condition("Body Armour").rarity("NORMAL")),
        ],
        "body armour grants unaffected by ignite" => [
            more("SelfIgniteEffect", -100.0)
                .with_tag(item_condition("Body Armour").rarity("NORMAL")),
        ],
        "body armour grants unaffected by damaging ailments" => [
            more("SelfBleedEffect", -100.0)
                .with_tag(item_condition("Body Armour").rarity("NORMAL")),
            more("SelfIgniteEffect", -100.0)
                .with_tag(item_condition("Body Armour").rarity("NORMAL")),
            more("SelfPoisonEffect", -100.0)
                .with_tag(item_condition("Body Armour").rarity("NORMAL")),
        ],
        "current energy shield also grants elemental damage reduction" => [
            base("EnergyShieldAppliesToColdDamageTaken", 1.0)
                .with_tag(multiplier("CurrentEnergyShield").limit(150.0))
                .with_tag(condition("UseCurrentEnergyShield")),
            base("EnergyShieldAppliesToFireDamageTaken", 1.0)
                .with_tag(multiplier("CurrentEnergyShield").limit(150.0))
                .with_tag(condition("UseCurrentEnergyShield")),
            base("EnergyShieldAppliesToLightningDamageTaken", 1.0)
                .with_tag(multiplier("CurrentEnergyShield").limit(150.0))
                .with_tag(condition("UseCurrentEnergyShield")),
        ],
        "defend against hits as though you had (%d+)%% more armour per (%d+)%% current energy shield" => [
            max("ArmourDefense", c.num(1))
                .with_tag(multiplier("CurrentEnergyShield").div(c.num(2)).limit(150.0))
                .with_tag(condition("UseCurrentEnergyShield")),
        ],
        "(%d+)%% increased effect of small passive skills" => [
            inc("SmallPassiveSkillEffect", c.num(1)),
        ],
        "carry a chest which adds (%d+) inventory slots" => [],
        "ignore warcry cooldowns" => [set("CooldownRecovery", 0.0).with_tag(skill_type("Warcry"))],
        "break armour equal to (%d+)%% of hit damage dealt" => [
            flag("Condition:CanArmourBreak").with_tag(global_effect("Buff", "ArmourBreak")),
        ],
        "you can break enemy armour to below 0" => [
            flag("Condition:CanArmourBreakBelowZero")
                .with_tag(global_effect("Buff", "ImplodingImpacts")),
        ],
        "fully broken armour you inflict increases all damage taken from hits instead" => [
            flag("FullyBrokenArmourIncreasesAllDamageFromHits")
                .with_tag(global_effect("Buff", "ImplodingImpacts")),
        ],
        "trigger ancestral spirits when you summon a totem" => [],
        "(%d+)%% chance to gain (%d+)%% of non%-chaos damage with hits as extra chaos damage" => [
            base("NonChaosDamageGainAsChaos", c.num(1) / 100.0 * c.num(2)),
        ],
        "movement skills cost no mana" => [
            more("ManaCost", -100.0).with_keyword_flags(KeywordFlags::MOVEMENT),
        ],
        "cannot be stunned while you have ghost shrouds" => [
            flag("StunImmune").with_tag(at_least("GhostShroud", 1.0)),
        ],
        "your action speed is at least (%d+)%% of base value" => [
            max("MinimumActionSpeed", c.num(1)),
        ],
        "nearby enemy monsters' action speed is at most (%d+)%% of base value" => [
            enemy(&max("MaximumActionSpeedReduction", 100.0 - c.num(1))),
        ],
        "prevent %+(%d+)%% of suppressed spell damage while on full energy shield" => [
            base("SpellSuppressionEffect", c.num(1)).with_tag(condition("FullEnergyShield")),
        ],
        "energy shield leech effects are not removed when energy shield is filled" => [
            flag("CanLeechEnergyShieldOnFullEnergyShield"),
        ],
        "take (%d+)%% less damage from hits for (%d+) seconds" => [
            more("DamageTakenWhenHit", -c.num(1)).with_tag(condition("HeartstopperHIT")),
            more("DamageTakenWhenHit", -c.num(1) * c.num(2) / 10.0)
                .with_tag(condition("HeartstopperAVERAGE")),
        ],
        "take (%d+)%% less damage over time for (%d+) seconds" => [
            more("DamageTakenOverTime", -c.num(1)).with_tag(condition("HeartstopperDOT")),
            more("DamageTakenOverTime", -c.num(1) * c.num(2) / 10.0)
                .with_tag(condition("HeartstopperAVERAGE")),
        ],
    }
}
