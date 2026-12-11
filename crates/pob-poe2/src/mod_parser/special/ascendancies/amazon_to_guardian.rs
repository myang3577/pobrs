//! Lines of the ascendancies from Amazon to Guardian.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModValue};

use crate::mod_parser::modifiers::{
    allies_aura, aura, base, capitalize, enemy, entry, flag, inc, list, max, minion, more, nested,
    set,
};
use crate::mod_parser::tags::{
    TagFields, any_slot, at_least, condition, distance_ramp, enemy_condition, global_effect,
    global_limit, item_condition, multiplier, own_condition, per_stat, percent_stat, skill_type,
    slot_name, stat_at_least_stat,
};

special_lines! {
    /// Lines of the ascendancies from Amazon to Guardian.
    pub(in crate::mod_parser) static AMAZON_TO_GUARDIAN |c| {
        "chance to hit with attacks can exceed 100%%" => [
            flag("Condition:HitChanceCanExceed100").with_tag(skill_type("Attack")),
        ],
        "gain additional critical hit chance equal to (%d+)%% of excess chance to hit with attacks" => [
            base("CritChance", 0.01 * c.num(1))
                .with_tag(multiplier("ExcessHitChance"))
                .with_tag(skill_type("Attack")),
        ],
        "attacks using your weapons have added (%a+) damage equal to (%d+)%% of the accuracy rating on the weapon" => [
            base(&format!("{}Min", capitalize(c.text(1))), 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("AccuracyOnWeapon 1", c.num(2)))
                .with_tag(skill_type("NonWeaponAttack").negated())
                .with_tag(condition("MainHandAttack")),
            base(&format!("{}Max", capitalize(c.text(1))), 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("AccuracyOnWeapon 1", c.num(2)))
                .with_tag(skill_type("NonWeaponAttack").negated())
                .with_tag(condition("MainHandAttack")),
            base(&format!("{}Min", capitalize(c.text(1))), 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("AccuracyOnWeapon 2", c.num(2)))
                .with_tag(skill_type("NonWeaponAttack").negated())
                .with_tag(condition("OffHandAttack")),
            base(&format!("{}Max", capitalize(c.text(1))), 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("AccuracyOnWeapon 2", c.num(2)))
                .with_tag(skill_type("NonWeaponAttack").negated())
                .with_tag(condition("OffHandAttack")),
        ],
        "evasion rating from equipped helmet, gloves and boots is doubled" => [
            more("Evasion", 100.0).with_tag(any_slot(&["Helmet", "Boots", "Gloves"])),
        ],
        "evasion rating from equipped body armour is halved" => [
            more("Evasion", -50.0).with_tag(slot_name("Body Armour")),
        ],
        "grants (%d+) passive skill points?" => [base("ExtraPoints", c.num(1))],
        "can allocate passives from the (%a+)'s starting point" => [
            list("AlternateClassStart", ModValue::Text(capitalize(c.text(1)).into())),
        ],
        "can allocate passive skills from the (%a+)'s starting point" => [
            list("AlternateClassStart", ModValue::Text(capitalize(c.text(1)).into())),
        ],
        "projectiles gain damage as they travel farther, dealing up to (%d+)%% increased damage with hits to targets" => [
            inc("Damage", c.num(1))
                .with_flags(ModFlags::HIT | ModFlags::PROJECTILE)
                .with_tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
        ],
        "(%d+)%% chance to gain elusive on kill" => [flag("Condition:CanBeElusive")],
        "immun[ei]t?y? to elemental ailments while on consecrated ground" => [
            flag("ElementalAilmentImmune").with_tag(condition("OnConsecratedGround")),
        ],
        "poison you inflict with critical hits deals (%d+)%% more damage" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::POISON)
                .with_tag(condition("CriticalStrike")),
        ],
        "(%d+)%% chance to gain elusive on critical hit" => [flag("Condition:CanBeElusive")],
        "(%d+)%% more damage while there is at most one rare or unique enemy nearby" => [
            more("Damage", c.num(1)).with_tag(condition("AtMostOneNearbyRareOrUniqueEnemy")),
        ],
        "(%d+)%% reduced damage taken while there are at least two rare or unique enemies nearby" => [
            inc("DamageTaken", -c.num(1)).with_tag(at_least("NearbyRareOrUniqueEnemies", 2.0)),
        ],
        "you take no extra damage from critical hits while elusive" => [
            base("ReduceCritExtraDamage", 100.0).with_tag(condition("Elusive")),
        ],
        "gain %d+ rage when you kill an enemy" => [flag("Condition:CanGainRage")],
        "gain %d+ rage when you use a warcry" => [flag("Condition:CanGainRage")],
        "you and nearby party members gain %d+ rage when you warcry" => [
            flag("Condition:CanGainRage"),
        ],
        "gain %d+ rage on hit with attacks, no more than once every [%d%.]+ seconds" => [
            flag("Condition:CanGainRage"),
        ],
        "gain %d+ rage on attack hit" => [flag("Condition:CanGainRage")],
        "gain %d+ rage on hit with axes or swords" => [flag("Condition:CanGainRage")],
        "gain %d+ rage on melee hit" => [flag("Condition:CanGainRage")],
        "gain %d+ rage on melee weapon hit" => [flag("Condition:CanGainRage")],
        "gain %d+ rage on ([%D]+)" => [flag("Condition:CanGainRage")],
        "grants %d+ rage on ([%D]+)" => [flag("Condition:CanGainRage")],
        "gain %d+ rage on hit with axes" => [flag("Condition:CanGainRage")],
        "gain %d+ rage when hit by an enemy" => [flag("Condition:CanGainRage")],
        "gain %d+ rage on hit with retaliation skills" => [flag("Condition:CanGainRage")],
        "while a unique enemy is in your presence, gain %d+ rage on hit with attacks, no more than once every [%d%.]+ seconds" => [
            flag("Condition:CanGainRage").with_tag(enemy_condition("RareOrUnique")),
        ],
        "while a pinnacle atlas boss is in your presence, gain %d+ rage on hit with attacks, no more than once every [%d%.]+ seconds" => [
            flag("Condition:CanGainRage").with_tag(enemy_condition("PinnacleBoss")),
        ],
        "no rage effect" => [set("RageEffect", 0.0)],
        "inherent effects from having rage are tripled" => [more("RageEffect", 200.0)],
        "inherent effects from having rage are doubled" => [more("RageEffect", 100.0)],
        "cannot be stunned while you have at least (%d+) rage" => [
            flag("StunImmune").with_tag(at_least("Rage", c.num(1))),
        ],
        "lose ([%d%.]+)%% of life per second per rage while you are not losing rage" => [
            base("LifeDegen", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(multiplier("RageEffect")),
        ],
        "if you've warcried recently, you and nearby allies have (%d+)%% increased attack speed" => [
            aura(inc("Speed", c.num(1)).with_flags(ModFlags::ATTACK))
                .with_tag(condition("UsedWarcryRecently")),
        ],
        "gain (%d+)%% increased armour per (%d+) power for 8 seconds when you warcry, up to a maximum of (%d+)%%" => [
            inc("Armour", c.num(1))
                .with_tag(multiplier("WarcryPower").div(c.num(2)))
                .with_tag(global_limit(c.num(3), "WarningCall"))
                .with_tag(condition("UsedWarcryInPast8Seconds")),
        ],
        "warcries grant (%d+) rage per (%d+) power if you have less than (%d+) rage" => [
            flag("Condition:CanGainRage"),
        ],
        "warcries grant (%d+) rage per (%d+) enemy power, up to (%d+)" => [
            flag("Condition:CanGainRage"),
        ],
        "exerted attacks deal (%d+)%% more attack damage if a warcry sacrificed rage recently" => [
            more("ExertAttackIncrease", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "deal (%d+)%% less damage" => [more("Damage", -c.num(1))],
        "warcries exert twice as many attacks" => [more("ExtraExertedAttacks", 100.0)],
        "skills gain a base life cost equal to base mana cost" => [
            base("BaseManaCostAsLifeCost", 100.0),
        ],
        "gain energy shield from equipped body armour as extra maximum life" => [
            base("Life", 1.0).with_tag(per_stat("EnergyShieldOnBody Armour").div(1.0)),
        ],
        "gain additional maximum life equal to (%d+)%% of the (i?t?e?m? ?)energy shield on equipped body armour" => [
            base("Life", 1.0).with_tag(percent_stat("EnergyShieldOnBody Armour", c.num(1))),
        ],
        "bleeding you inflict on cursed targets is aggravated" => [
            enemy(flag("Condition:BleedAggravated").with_tag(condition("Cursed"))),
        ],
        "critical hits ignore monster armour" => [
            flag("IgnoreEnemyArmour").with_tag(condition("CriticalStrike")),
        ],
        "(%d+)%% of life loss from hits is prevented, then that much life is lost over 4 seconds instead" => [
            base("LifeLossPrevented", c.num(1)),
        ],
        "cannot be stunned while you have fortify" => [
            flag("StunImmune").with_tag(condition("Fortified")),
        ],
        "cannot be stunned while fortified" => [
            flag("StunImmune").with_tag(condition("Fortified")),
        ],
        "you cannot be stunned while at maximum endurance charges" => [
            flag("StunImmune")
                .with_tag(stat_at_least_stat("EnduranceCharges", "EnduranceChargesMax")),
        ],
        "fortify" => [flag("Condition:Fortified")],
        "you have (%d+) fortification" => [base("MinimumFortification", c.num(1))],
        "nearby allies count as having fortification equal to yours" => [
            allies_aura(flag("YourFortifyEqualToParent").with_tag(ModTag::Unscalable)),
        ],
        "enemies taunted by you cannot evade attacks" => [
            enemy(flag("CannotEvade").with_tag(condition("Taunted"))),
        ],
        "targets that are blinded, maimed, and bleeding cannot evade your hits" => [
            enemy(flag("CannotEvade").with_tag(own_condition("Blinded")).with_tag(own_condition("Maimed")).with_tag(own_condition("Bleeding"))),
        ],
        "if you've impaled an enemy recently, you and nearby allies have %+(%d+) to armour" => [
            aura(base("Armour", c.num(1))).with_tag(condition("ImpaledRecently")),
        ],
        "your hits permanently intimidate enemies that are on full life" => [
            enemy(flag("Condition:Intimidated").with_tag(condition("ChampionIntimidate"))),
        ],
        "you and allies affected by your placed banners regenerate ([%d%.]+)%% of life per second for each stage" => [
            aura(base("LifeRegenPercent", c.num(1)).with_tag(condition("AffectedByPlacedBanner")).with_tag(multiplier("BannerValour"))),
        ],
        "you and allies near your banner regenerate ([%d%.]+)%% of life per second for each valour consumed for that banner" => [
            aura(base("LifeRegenPercent", c.num(1)).with_tag(condition("AffectedByPlacedBanner")).with_tag(multiplier("BannerValour"))),
        ],
        "enemies near your totems take (%d+)%% increased physical and fire damage" => [
            enemy(inc("PhysicalDamageTaken", c.num(1))),
            enemy(inc("FireDamageTaken", c.num(1))),
        ],
        "every (%d+) seconds, gain (%d+)%% of physical damage as extra fire damage for (%d+) seconds" => [
            base("PhysicalDamageGainAsFire", c.num(2)).with_tag(condition("NgamahuFlamesAdvance")),
        ],
        "(%d+)%% more damage for each endurance charge lost recently, up to (%d+)%%" => [
            more("Damage", c.num(1))
                .with_tag(multiplier("EnduranceChargesLostRecently").limit(c.num(2)).limit_total()),
        ],
        "(%d+)%% more damage if you've lost an endurance charge in the past 8 seconds" => [
            more("Damage", c.num(1)).with_tag(condition("LostEnduranceChargeInPast8Sec")),
        ],
        "non%-unique jewels cause increases and reductions to other damage types in a (%a+) radius to be transformed to apply to (%a+) damage" => [
            list("ExtraJewelFunc", entry(&[("radius", ModValue::Text(capitalize(c.text(1)).into())), ("type", "Other".into())]))
                .with_tag(item_condition("{SlotName}").rarity("UNIQUE").negated()),
        ],
        "non%-unique jewels cause small and notable passive skills in a (%a+) radius to also grant %+(%d+) to (%a+)" => [
            list("ExtraJewelFunc", entry(&[("radius", ModValue::Text(capitalize(c.text(1)).into())), ("type", "Other".into())]))
                .with_tag(item_condition("{SlotName}").rarity("UNIQUE").negated()),
        ],
        "enemies in your presence are slowed by (%d+)%%" => [
            enemy(inc("ActionSpeed", c.num(1) * -1.0)).with_tag(condition("EnemyInPresence")),
        ],
        "projectiles pierce all nearby targets" => [flag("PierceAllTargets")],
        "you have no accuracy penalty at distance" => [flag("NoAccuracyDistancePenalty")],
        "enemies have an accuracy penalty against you based on distance" => [
            flag("EnemyAccuracyDistancePenalty"),
        ],
        "has no accuracy penalty from range" => [
            flag("NoAccuracyDistancePenalty").with_tag(condition("{Hand}Attack")),
        ],
        "gain %+(%d+) life when you hit a bleeding enemy" => [
            base("LifeOnHit", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(enemy_condition("Bleeding")),
        ],
        "(%d+)%% increased blink arrow and mirror arrow cooldown recovery speed" => [
            inc("CooldownRecovery", c.num(1))
                .with_tag(ModTag::skill_name(&["Blink Arrow", "Mirror Arrow"])),
        ],
        "critical hits which inflict bleeding also inflict rupture" => [
            flag("Condition:CanInflictRupture").with_tag(condition("NeverCrit").negated()),
        ],
        "projectiles deal (%d+)%% more damage for each remaining chain" => [
            more("Damage", c.num(1))
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(per_stat("ChainRemaining")),
        ],
        "projectiles deal (%d+)%% increased damage with hits and ailments for each remaining chain" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(per_stat("ChainRemaining"))
                .with_tag(skill_type("Projectile")),
        ],
        "projectiles deal (%d+)%% increased damage for each remaining chain" => [
            inc("Damage", c.num(1))
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(per_stat("ChainRemaining")),
        ],
        "far shot" => [flag("FarShot")],
        "projectiles gain damage as they travel farther, dealing up to (%d+)%% more damage with hits and ailments" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
        ],
        "(%d+)%% increased mirage archer duration" => [inc("MirageArcherDuration", c.num(1))],
        "([%-%+]%d+) to maximum number of summoned mirage archers" => [
            base("MirageArcherMaxCount", c.num(1)),
        ],
        "([%-%+]%d+) to maximum number of sacred wisps" => [base("SacredWispsMaxCount", c.num(1))],
        "projectiles deal (%d+)%% more hit damage to targets in the first ([%d%.]+) metres of their movement, scaling [du][op]w?n? with distance travelled to reach (%d+)%% after ([%d%.]+) metres" => [
            more("Damage", 100.0)
                .with_flags(ModFlags::HIT | ModFlags::PROJECTILE)
                .with_tag(distance_ramp(&[(10.0 * c.num(2), c.num(1) / 100.0), (10.0 * c.num(4), c.num(3) / 100.0)])),
        ],
        "benefits from consuming (%a+) charges for your skills have (%d+)%% chance to be doubled" => [
            base(&format!("Multiplier:Consumed{}ChargeEffect", capitalize(c.text(1))), c.num(2)),
        ],
        "companions gain added attack damage equal to (%d+)%% of your main hand weapon's damage" => [
            minion(flag("GainMainHandDmgFromParent")).with_tag(skill_type("CreatesCompanion")),
            base("Multiplier:MainHandDamageToAllies", c.num(1)),
        ],
        "(%d+)%% of your current energy shield is added to your armour for determining your physical damage reduction from armour" => [
            base("EnergyShieldAppliesToPhysicalDamageTaken", c.num(1)),
        ],
        "gain (%d+)%% increased area of effect for %d+ seconds" => [
            inc("AreaOfEffect", c.num(1)).with_tag(condition("PendulumOfDestructionAreaOfEffect")),
        ],
        "gain (%d+)%% increased elemental damage for %d+ seconds" => [
            inc("ElementalDamage", c.num(1))
                .with_tag(condition("PendulumOfDestructionElementalDamage")),
        ],
        "for each element you've been hit by damage of recently, (%d+)%% increased damage of that element" => [
            inc("FireDamage", c.num(1)).with_tag(condition("HitByFireDamageRecently")),
            inc("ColdDamage", c.num(1)).with_tag(condition("HitByColdDamageRecently")),
            inc("LightningDamage", c.num(1)).with_tag(condition("HitByLightningDamageRecently")),
        ],
        "for each element you've been hit by damage of recently, (%d+)%% reduced damage taken of that element" => [
            inc("FireDamageTaken", -c.num(1)).with_tag(condition("HitByFireDamageRecently")),
            inc("ColdDamageTaken", -c.num(1)).with_tag(condition("HitByColdDamageRecently")),
            inc("LightningDamageTaken", -c.num(1))
                .with_tag(condition("HitByLightningDamageRecently")),
        ],
        "gain convergence when you hit a unique enemy, no more than once every %d+ seconds" => [
            flag("Condition:CanGainConvergence"),
        ],
        "(%d+)%% increased area of effect while you don't have convergence" => [
            inc("AreaOfEffect", c.num(1)).with_tag(condition("Convergence").negated()),
        ],
        "exposure you inflict applies an extra (%-?%d+)%% to the affected resistance" => [
            base("ExtraExposure", -c.num(1)),
        ],
        "exposure you inflict lowers the affected resistance by an additional (%-?%d+)%%" => [
            base("ExtraExposure", c.num(1)),
        ],
        "exposure you inflict lowers resistances by an additional (%-?%d+)%%" => [
            base("ExtraExposure", c.num(1)),
        ],
        "cannot take reflected elemental damage" => [
            more("ElementalReflectedDamageTaken", -100.0).with_tag(ModTag::Unscalable),
        ],
        "every %d+ seconds:" => [],
        "gain chilling conflux for %d seconds" => [
            flag("PhysicalCanChill").with_tag(condition("ChillingConflux")),
            flag("LightningCanChill").with_tag(condition("ChillingConflux")),
            flag("FireCanChill").with_tag(condition("ChillingConflux")),
            flag("ChaosCanChill").with_tag(condition("ChillingConflux")),
        ],
        "gain shocking conflux for %d seconds" => [
            base("EnemyShockChance", 100.0).with_tag(condition("ShockingConflux")),
            flag("PhysicalCanShock").with_tag(condition("ShockingConflux")),
            flag("ColdCanShock").with_tag(condition("ShockingConflux")),
            flag("FireCanShock").with_tag(condition("ShockingConflux")),
            flag("ChaosCanShock").with_tag(condition("ShockingConflux")),
        ],
        "gain igniting conflux for %d seconds" => [
            base("EnemyIgniteChance", 100.0).with_tag(condition("IgnitingConflux")),
            flag("PhysicalCanIgnite").with_tag(condition("IgnitingConflux")),
            flag("LightningCanIgnite").with_tag(condition("IgnitingConflux")),
            flag("ColdCanIgnite").with_tag(condition("IgnitingConflux")),
            flag("ChaosCanIgnite").with_tag(condition("IgnitingConflux")),
        ],
        "gain chilling, shocking and igniting conflux for %d seconds" => [],
        "you have igniting, chilling and shocking conflux while affected by glorious madness" => [
            flag("PhysicalCanChill").with_tag(condition("AffectedByGloriousMadness")),
            flag("LightningCanChill").with_tag(condition("AffectedByGloriousMadness")),
            flag("FireCanChill").with_tag(condition("AffectedByGloriousMadness")),
            flag("ChaosCanChill").with_tag(condition("AffectedByGloriousMadness")),
            base("EnemyIgniteChance", 100.0).with_tag(condition("AffectedByGloriousMadness")),
            flag("PhysicalCanIgnite").with_tag(condition("AffectedByGloriousMadness")),
            flag("LightningCanIgnite").with_tag(condition("AffectedByGloriousMadness")),
            flag("ColdCanIgnite").with_tag(condition("AffectedByGloriousMadness")),
            flag("ChaosCanIgnite").with_tag(condition("AffectedByGloriousMadness")),
            base("EnemyShockChance", 100.0).with_tag(condition("AffectedByGloriousMadness")),
            flag("PhysicalCanShock").with_tag(condition("AffectedByGloriousMadness")),
            flag("ColdCanShock").with_tag(condition("AffectedByGloriousMadness")),
            flag("FireCanShock").with_tag(condition("AffectedByGloriousMadness")),
            flag("ChaosCanShock").with_tag(condition("AffectedByGloriousMadness")),
        ],
        "immun[ei]t?y? to elemental ailments while affected by glorious madness" => [
            flag("ElementalAilmentImmune").with_tag(condition("AffectedByGloriousMadness")),
        ],
        "immun[ei]t?y? to elemental ailments while focus?sed" => [
            flag("ElementalAilmentImmune").with_tag(condition("Focused")),
        ],
        "summoned golems are immune to elemental damage" => [
            minion(flag("Elemancer")).with_tag(skill_type("Golem")),
            minion(more("ElementalDamageTaken", -100.0)).with_tag(skill_type("Golem")),
        ],
        "(%d+)%% increased golem damage per summoned golem" => [
            minion(inc("Damage", c.num(1)))
                .with_tag(skill_type("Golem"))
                .with_tag(per_stat("ActiveGolemLimit")),
        ],
        "shocks from your hits always increase damage taken by at least (%d+)%%" => [
            base("ShockMinimum", c.num(1)),
        ],
        "chills from your hits always reduce action speed by at least (%d+)%%" => [
            base("ChillBase", c.num(1)),
        ],
        "(%d+)%% more damage with ignites you inflict with hits for which the highest damage type is fire" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::IGNITE)
                .with_tag(condition("FireIsHighestDamageType")),
            flag("ChecksHighestDamage"),
        ],
        "(%d+)%% more effect of cold ailments you inflict with hits for which the highest damage type is cold" => [
            more("EnemyChillMagnitude", c.num(1)).with_tag(condition("ColdIsHighestDamageType")),
            flag("ChecksHighestDamage"),
        ],
        "(%d+)%% more effect of lightning ailments you inflict with hits if the highest damage type is lightning" => [
            more("EnemyShockMagnitude", c.num(1))
                .with_tag(condition("LightningIsHighestDamageType")),
            flag("ChecksHighestDamage"),
        ],
        "your chills can reduce action speed by up to a maximum of (%d+)%%" => [
            set("ChillMax", c.num(1)),
        ],
        "your hits always ignite" => [base("EnemyIgniteChance", 100.0)],
        "hits always ignite" => [base("EnemyIgniteChance", 100.0)],
        "your hits always shock" => [base("EnemyShockChance", 100.0)],
        "hits always shock" => [base("EnemyShockChance", 100.0)],
        "always freeze, shock and ignite" => [
            base("EnemyFreezeChance", 100.0),
            base("EnemyShockChance", 100.0),
            base("EnemyIgniteChance", 100.0),
        ],
        "all damage ?w?i?t?h? ?h?i?t?s? can (%a+)" => [
            flag(&format!("Can{}", capitalize(c.text(1)))),
        ],
        "all damage from hits contributes to shock chance" => [
            flag("PhysicalCanShock"),
            flag("FireCanShock"),
            flag("ColdCanShock"),
            flag("ChaosCanShock"),
        ],
        "fire damage from hits contributes to shock chance instead of flammability and ignite magnitudes" => [
            flag("FireCanShock"),
            flag("FireCannotIgnite"),
        ],
        "cold damage from hits contributes to flammability and ignite magnitudes instead of chill magnitude or freeze buildup" => [
            flag("ColdCanIgnite"),
            flag("ColdCannotChill"),
            flag("ColdCannotFreeze"),
        ],
        "lightning damage from hits contributes to freeze buildup instead of shock chance" => [
            flag("LightningCanFreeze"),
            flag("LightningCannotShock"),
        ],
        "all damage from hits contributes to (%a+) magnitude" => [
            flag(&format!("Can{}", capitalize(c.text(1)))),
        ],
        "all damage from hits with this weapon contributes to (%a+) magnitude" => [
            flag(&format!("Can{}", capitalize(c.text(1))))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "all damage from hits against (%a+) targets contributes to (%a+) magnitude" => [
            flag(&format!("Can{}", capitalize(c.text(2))))
                .with_tag(enemy_condition(&capitalize(c.text(1)))),
        ],
        "primal aegis can take (%d+) elemental damage per allocated notable passive skill" => [
            max("ElementalAegisValue", c.num(1))
                .with_tag(multiplier("AllocatedNotable"))
                .with_tag(global_effect("Buff", ""))
                .with_tag(ModTag::Unscalable),
        ],
        "chance to block spell damage is equal to chance to block attack damage" => [
            flag("SpellBlockChanceIsBlockChance"),
        ],
        "maximum chance to block spell damage is equal to maximum chance to block attack damage" => [
            flag("SpellBlockChanceMaxIsBlockChanceMax"),
        ],
        "attack damage is lucky if you[' ]h?a?ve blocked in the past (%d+) seconds" => [
            base("LuckyHitsChance", 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("BlockedRecently")),
        ],
        "attack damage while dual wielding is lucky if you[' ]h?a?ve blocked in the past (%d+) seconds" => [
            base("LuckyHitsChance", 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("BlockedRecently"))
                .with_tag(condition("DualWielding")),
        ],
        "hits ignore enemy monster physical damage reduction if you[' ]h?a?ve blocked in the past (%d+) seconds" => [
            flag("IgnoreEnemyPhysicalDamageReduction").with_tag(condition("BlockedRecently")),
        ],
        "(%d+)%% more attack and movement speed per challenger charge" => [
            more("Speed", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(multiplier("ChallengerCharge")),
            more("MovementSpeed", c.num(1)).with_tag(multiplier("ChallengerCharge")),
        ],
        "gain (%d+)%% chance to block from equipped shield instead of the shield's value" => [
            set("ReplaceShieldBlock", c.num(1)).with_tag(condition("UsingShield")),
        ],
        "gain (%d+)%% base chance to block from equipped shield instead of the shield's value" => [
            set("ReplaceShieldBlock", c.num(1)).with_tag(condition("UsingShield")),
        ],
        "deal (%d+)%% more damage with hits and ailments to rare and unique enemies for each second they've ever been in your presence, up to a maximum of (%d+)%%" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(multiplier("EnemyPresenceSeconds").actor("enemy").limit(c.num(2)))
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "deal (%d+)%% more damage with hits and ailments to rare and unique enemies for every (%d+) seconds they've ever been in your presence, up to a maximum of (%d+)%%" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(multiplier("EnemyPresenceSeconds").actor("enemy").div(c.num(2)).limit(c.num(3)))
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "(%d+)%% more damage with hits and ailments against enemies that are on low life while you are wielding an axe" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("LowLife"))
                .with_tag(condition("UsingAxe")),
        ],
        "retaliation skills have (%d+)%% increased speed" => [
            inc("Speed", c.num(1)).with_tag(skill_type("Retaliation")),
            inc("WarcrySpeed", c.num(1))
                .with_keyword_flags(KeywordFlags::WARCRY)
                .with_tag(skill_type("Retaliation")),
        ],
        "grants armour equal to (%d+)%% of your reserved life to you and nearby allies" => [
            list("GrantReservedLifeAsAura", entry(&[("mod", nested(&base("Armour", c.num(1) / 100.0)))])),
        ],
        "grants armour equal to (%d+)%% of your reserved mana to you and nearby allies" => [
            list("GrantReservedManaAsAura", entry(&[("mod", nested(&base("Armour", c.num(1) / 100.0)))])),
        ],
        "grants maximum energy shield equal to (%d+)%% of your reserved mana to you and nearby allies" => [
            list("GrantReservedManaAsAura", entry(&[("mod", nested(&base("EnergyShield", c.num(1) / 100.0)))])),
        ],
        "warcries cost no mana" => [
            more("ManaCost", -100.0).with_keyword_flags(KeywordFlags::WARCRY),
        ],
        "%+(%d+)%% chance to block attack damage for %d seconds? every %d seconds" => [
            base("BlockChance", c.num(1)).with_tag(condition("BastionOfHopeActive")),
        ],
        "if you've blocked in the past %d+ seconds, you and nearby allies cannot be stunned" => [
            aura(flag("StunImmune"))
                .with_tag(condition("BlockedRecently"))
                .with_tag(ModTag::Unscalable),
        ],
        "if you've attacked recently, you and nearby allies have %+(%d+)%% chance to block attack damage" => [
            aura(base("BlockChance", c.num(1))).with_tag(condition("AttackedRecently")),
        ],
        "if you've cast a spell recently, you and nearby allies have %+(%d+)%% chance to block spell damage" => [
            aura(base("SpellBlockChance", c.num(1))).with_tag(condition("CastSpellRecently")),
        ],
        "while there is at least one nearby ally, you and nearby allies deal (%d+)%% more damage" => [
            aura(more("Damage", c.num(1))).with_tag(at_least("NearbyAlly", 1.0)),
        ],
        "while there are at least five nearby allies, you and nearby allies have onslaught" => [
            aura(flag("Onslaught")).with_tag(at_least("NearbyAlly", 5.0)),
        ],
        "linked targets and allies in your link beams have %+(%d+)%% to all maximum elemental resistances" => [
            allies_aura(base("ElementalResistMax", c.num(1)).with_tag(condition("AffectedByLink").negated()))
                .with_tag(at_least("LinkedTargets", 1.0)),
            list("ExtraLinkEffect", entry(&[("mod", nested(&base("ElementalResistMax", c.num(1)).with_tag(ModTag::Unscalable)))])),
        ],
        "enemies in your link beams cannot apply elemental ailments" => [
            flag("ElementalAilmentImmune").with_tag(enemy_condition("BetweenYouAndLinkedTarget")),
        ],
        "(%d+)%% of damage from hits is taken from your sentinel of radiance's life before you" => [
            base("takenFromRadianceSentinelBeforeYou", c.num(1)),
        ],
    }
}
