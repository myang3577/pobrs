//! Lines of keystones.

use pob_core::mod_db::{ModFlags, ModTag, ModType};

use crate::mod_parser::modifiers::{
    base, capitalize, enemy, entry, flag, inc, leech_rate, list, max, minion, more, set, skill_data,
};
use crate::mod_parser::special::captured::armor_from_strength_requirements;
use crate::mod_parser::tags::{
    TagFields, any_condition, at_least, condition, multiplier, per_stat, percent_stat, skill_type,
};

special_lines! {
    pub(in crate::mod_parser) static KEYSTONES |c| {
        "dodge roll cannot avoid damage" => [],
        "(%d+)%% faster dodge roll" => [inc("DodgeRollSpeed", c.num(1))],
        "take (%d+)%% less damage from hits while dodge rolling" => [
            more("DamageTakenWhenHit", -c.num(1)).with_tag(condition("InDodgeRoll")),
        ],
        "(%d+)%% more skill speed while off hand is empty and you have a one%-handed martial weapon equipped in your main hand" => [
            more("Speed", c.num(1))
                .with_tag(condition("UsingOneHandedWeapon"))
                .with_tag(condition("OffHandIsEmpty")),
            more("WarcrySpeed", c.num(1))
                .with_tag(condition("UsingOneHandedWeapon"))
                .with_tag(condition("OffHandIsEmpty")),
            more("TotemPlacementSpeed", c.num(1))
                .with_tag(condition("UsingOneHandedWeapon"))
                .with_tag(condition("OffHandIsEmpty")),
        ],
        "(%d+) rage regenerated for every (%d+) mana regeneration per second" => [
            base("RageRegen", c.num(1)).with_tag(per_stat("ManaRegen").div(c.num(2))),
            flag("Condition:CanGainRage"),
        ],
        "(%w+) recovery from regeneration is not applied" => [
            flag(&format!("UnaffectedBy{}Regen", capitalize(c.text(1)))),
        ],
        "(%w+) recovery from non%-instant leech is not applied" => [
            flag(&format!("UnaffectedByNonInstant{}Leech", capitalize(c.text(1)))),
        ],
        "modifiers to chance to suppress spell damage instead apply to chance to dodge spell hits at 50%% of their value" => [
            flag("ConvertSpellSuppressionToSpellDodge"),
            set("SpellSuppressionChance", 0.0),
        ],
        "maximum chance to dodge spell hits is (%d+)%%" => [set("SpellDodgeChanceMax", c.num(1))],
        "inherent life granted by strength is halved" => [flag("HalvesLifeFromStrength")],
        "dexterity provides no bonus to evasion rating" => [flag("NoDexBonusToEvasion")],
        "dexterity provides no inherent bonus to evasion rating" => [flag("NoDexBonusToEvasion")],
        "your hits can't be evaded" => [flag("CannotBeEvaded")],
        "minion hits can't be evaded" => [minion(&flag("CannotBeEvaded"))],
        "never deal critical hits" => [flag("NeverCrit"), flag("Condition:NeverCrit")],
        "minions never deal critical hits" => [
            minion(&flag("NeverCrit")),
            minion(&flag("Condition:NeverCrit")),
        ],
        "never deal critical hits with spells" => [
            flag("NeverCrit").with_flags(ModFlags::SPELL),
            flag("Condition:NeverCrit").with_flags(ModFlags::SPELL),
        ],
        "never deal critical hits with attacks" => [
            flag("NeverCrit").with_flags(ModFlags::ATTACK),
            flag("Condition:NeverCrit").with_flags(ModFlags::ATTACK),
        ],
        "cannot deal critical hits" => [flag("NeverCrit"), flag("Condition:NeverCrit")],
        "cannot deal critical hits with spells" => [
            flag("NeverCrit").with_flags(ModFlags::SPELL),
            flag("Condition:NeverCrit").with_flags(ModFlags::SPELL),
        ],
        "cannot deal critical hits with attacks" => [
            flag("NeverCrit").with_flags(ModFlags::ATTACK),
            flag("Condition:NeverCrit").with_flags(ModFlags::ATTACK),
        ],
        "no critical damage bonus" => [flag("NoCritMultiplier")],
        "ailments never count as being from critical hits" => [flag("AilmentsAreNeverFromCrit")],
        "converts all evasion rating to armour" => [
            flag("IronReflexes"),
            base("EvasionConvertToArmour", 100.0),
        ],
        "30%% chance to dodge attack hits%. 50%% less armour, 30%% less energy shield, 30%% less chance to block spell and attack damage" => [
            base("AttackDodgeChance", 30.0),
            more("Armour", -50.0),
            more("EnergyShield", -30.0),
            more("BlockChance", -30.0),
            more("SpellBlockChance", -30.0),
        ],
        "(%d+)%% global chance to blind enemies on hit" => [base("BlindChance", c.num(1))],
        "(%d+)%% increased blind effect" => [enemy(&inc("BlindEffect", c.num(1)))],
        "(%d+)%% increased effect of blind from melee weapons" => [
            enemy(&inc("BlindEffect", c.num(1))),
        ],
        "%+(%d+)%% chance to block spell damage for each (%d+)%% overcapped chance to block attack damage" => [
            base("SpellBlockChance", c.num(1))
                .with_tag(per_stat("BlockChanceOverCap").div(c.num(2))),
        ],
        "maximum life becomes 1, immune to chaos damage" => [
            flag("ChaosInoculation"),
            more("ChaosDamageTaken", -100.0),
        ],
        "immune to chaos damage" => [flag("ChaosInoculation"), more("ChaosDamageTaken", -100.0)],
        "immune to chaos damage and bleeding" => [
            flag("ChaosInoculation"),
            more("ChaosDamageTaken", -100.0),
            flag("BleedImmune"),
        ],
        "leech ([%a ]+) (%d+)%% faster" => { leech_rate(c.text(1), ModType::Inc, c.num(2)) },
        "leech ([%a ]+) (%d+)%% slower" => { leech_rate(c.text(1), ModType::Inc, -c.num(2)) },
        "leech ([%a ]+) (%d+)%% more quickly" => { leech_rate(c.text(1), ModType::More, c.num(2)) },
        "leech ([%a ]+) (%d+)%% less quickly" => {
            leech_rate(c.text(1), ModType::More, -c.num(2))
        },
        "leech (%d+)%% faster" => [
            inc("LifeLeechRate", c.num(1)),
            inc("ManaLeechRate", c.num(1)),
            inc("EnergyShieldLeechRate", c.num(1)),
        ],
        "life regeneration is applied to energy shield instead" => [flag("ZealotsOath")],
        "mana recovery from regeneration is also applied to runic ward" => [
            flag("ManaRegenerationRecoversWard"),
        ],
        "excess life recovery from regeneration is applied to energy shield" => [
            flag("ZealotsOath").with_tag(condition("FullLife")),
        ],
        "life regeneration has no effect" => [flag("NoLifeRegen")],
        "life recharges instead of energy shield" => [
            flag("EnergyShieldRechargeAppliesToLife"),
            flag("NoEnergyShieldRecharge"),
        ],
        "life recharges" => [flag("EnergyShieldRechargeAppliesToLife")],
        "deal no non%-fire damage" => [
            flag("DealNoPhysical"),
            flag("DealNoLightning"),
            flag("DealNoCold"),
            flag("DealNoChaos"),
        ],
        "blade vortex and blade blast deal no non%-physical damage" => [
            flag("DealNoLightning").with_tag(ModTag::skill_name(&["Blade Vortex", "Blade Blast"])),
            flag("DealNoCold").with_tag(ModTag::skill_name(&["Blade Vortex", "Blade Blast"])),
            flag("DealNoFire").with_tag(ModTag::skill_name(&["Blade Vortex", "Blade Blast"])),
            flag("DealNoChaos").with_tag(ModTag::skill_name(&["Blade Vortex", "Blade Blast"])),
        ],
        "(%d+)%% of physical, cold and lightning damage converted to fire damage" => [
            base("PhysicalDamageConvertToFire", c.num(1)),
            base("LightningDamageConvertToFire", c.num(1)),
            base("ColdDamageConvertToFire", c.num(1)),
        ],
        "all elemental damage converted to chaos damage" => [
            base("ColdDamageConvertToChaos", 100.0),
            base("FireDamageConvertToChaos", 100.0),
            base("LightningDamageConvertToChaos", 100.0),
        ],
        "all damage is taken from mana before life" => [
            base("DamageTakenFromManaBeforeLife", 100.0),
        ],
        "removes all mana%. spend life instead of mana for skills" => [
            set("Mana", 0.0),
            flag("CostLifeInsteadOfMana"),
        ],
        "removes all mana" => [set("Mana", 0.0)],
        "you have no mana" => [set("Mana", 0.0)],
        "d?o?u?b?l?e?s? ?mana costs ?a?r?e? ?d?o?u?b?l?e?d?" => [more("ManaCost", 100.0)],
        "removes all energy shield" => [set("EnergyShield", 0.0)],
        "converts all energy shield to mana" => [base("EnergyShieldConvertToMana", 100.0)],
        "convert (%d+)%% of maximum energy shield to maximum mana" => [
            base("EnergyShieldConvertToMana", c.num(1)),
        ],
        "convert all armour to evasion rating" => [base("ArmourConvertToEvasion", 100.0)],
        "skills cost life instead of mana" => [flag("CostLifeInsteadOfMana")],
        "skills reserve life instead of mana" => [flag("BloodMagicReserved")],
        "non%-aura skills cost no mana or life while focus?sed" => [
            more("ManaCost", -100.0)
                .with_tag(condition("Focused"))
                .with_tag(skill_type("Aura").negated()),
            more("LifeCost", -100.0)
                .with_tag(condition("Focused"))
                .with_tag(skill_type("Aura").negated()),
        ],
        "spend life instead of mana for effects of skills" => [],
        "skills cost %+(%d+) rage" => [base("RageCostBase", c.num(1))],
        "skills have %+(%d+) to rage cost" => [
            base("RageCostBase", c.num(1)),
            flag("Condition:CanGainRage"),
        ],
        "non%-aura vaal skills require (%d+)%% reduced souls per use during effect" => [
            inc("SoulCost", -c.num(1))
                .with_tag(condition("UsingFlask"))
                .with_tag(skill_type("Aura").negated())
                .with_tag(skill_type("Vaal")),
        ],
        "non%-aura vaal skills require (%d+)%% reduced souls per use" => [
            inc("SoulCost", -c.num(1))
                .with_tag(skill_type("Aura").negated())
                .with_tag(skill_type("Vaal")),
        ],
        "vaal skills used during effect have (%d+)%% reduced soul gain prevention duration" => [
            inc("SoulGainPreventionDuration", -c.num(1))
                .with_tag(condition("UsingFlask"))
                .with_tag(skill_type("Vaal")),
        ],
        "vaal volcanic fissure and vaal molten strike have (%d+)%% reduced soul gain prevention duration" => [
            inc("SoulGainPreventionDuration", -c.num(1))
                .with_tag(ModTag::skill_name(&["Volcanic Fissure", "Molten Strike"]))
                .with_tag(skill_type("Vaal")),
        ],
        "vaal attack skills cost rage instead of requiring souls to use" => [
            flag("CostRageInsteadOfSouls")
                .with_flags(ModFlags::ATTACK)
                .with_tag(skill_type("Vaal")),
        ],
        "vaal attack skills you use yourself cost rage instead of requiring souls" => [
            flag("CostRageInsteadOfSouls")
                .with_flags(ModFlags::ATTACK)
                .with_tag(skill_type("Vaal")),
        ],
        "you cannot gain rage during soul gain prevention" => [
            more("RageRegen", -100.0).with_tag(condition("SoulGainPrevention")),
        ],
        "hits that deal elemental damage remove exposure to those elements and inflict exposure to other elements exposure inflicted this way applies (%-%d+)%% to resistances" => [
            flag("ElementalEquilibrium"),
            enemy(&base("FireExposure", c.num(1)).with_tag(any_condition(&["HitByColdDamage", "HitByLightningDamage"]))),
            enemy(&base("ColdExposure", c.num(1)).with_tag(any_condition(&["HitByFireDamage", "HitByLightningDamage"]))),
            enemy(&base("LightningExposure", c.num(1)).with_tag(any_condition(&["HitByFireDamage", "HitByColdDamage"]))),
        ],
        "projectile attack hits deal up to 30%% more damage to targets at the start of their movement, dealing less damage to targets as the projectile travels farther" => [
            flag("PointBlank"),
        ],
        "life leech is converted to energy shield leech" => [flag("GhostReaver")],
        "minions explode when reduced to low life, dealing 33%% of their maximum life as fire damage to surrounding enemies" => [
            list("ExtraMinionSkill", entry(&[("skillId", "MinionInstability".into())])),
        ],
        "minions explode when reduced to low life, dealing 33%% of their life as fire damage to surrounding enemies" => [
            list("ExtraMinionSkill", entry(&[("skillId", "MinionInstability".into())])),
        ],
        "all bonuses from ?a?n? equipped amulet apply to your minions instead of you" => [],
        "spend energy shield before mana for skill m?a?n?a? ?costs" => [],
        "you have perfect agony if you've dealt a critical hit recently" => [
            list("Keystone", "Perfect Agony".into()).with_tag(condition("CritRecently")),
        ],
        "energy shield protects mana instead of life" => [flag("EnergyShieldProtectsMana")],
        "modifiers to critical damage bonus also apply to damage over time multiplier for ailments from critical hits at (%d+)%% of their value" => [
            base("CritMultiplierAppliesToDegen", c.num(1)),
        ],
        "damage over time multiplier for ailments is equal to critical damage bonus" => [
            flag("DotMultiplierIsCritMultiplier"),
        ],
        "your bleeding does not deal extra damage while the enemy is moving" => [
            flag("Condition:NoExtraBleedDamageToMovingEnemy"),
        ],
        "your bleeding does not deal extra damage while the enemy is moving and cannot be aggravated" => [
            flag("Condition:NoExtraBleedDamageToMovingEnemy"),
            flag("Condition:CannotAggravate"),
        ],
        "you and enemies in your presence count as moving while affected by elemental ailments" => [
            enemy(&flag("Condition:Moving").with_tag(any_condition(&["Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped"]))),
            flag("Condition:Moving")
                .with_tag(any_condition(&["Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped"])),
        ],
        "you can inflict bleeding on an enemy up to (%d+) times?" => [
            set("BleedStacksMax", c.num(1)),
            flag("Condition:HaveCrimsonDance"),
        ],
        "base (%a+) duration is (%d+) seconds?" => [
            set(&format!("{}DurationBase", capitalize(&c.text(1).replace("ing", ""))), c.num(2)),
        ],
        "bleeding you inflict is aggravated" => [enemy(&flag("Condition:BleedAggravated"))],
        "bleeding you inflict on pinned enemies is aggravated" => [
            enemy(&flag("Condition:BleedAggravated").with_tag(condition("Pinned"))),
        ],
        "your minions spread caustic ground on death, dealing 20%% of their maximum life as chaos damage per second" => [
            list("ExtraMinionSkill", entry(&[("skillId", "SiegebreakerCausticGround".into())])),
        ],
        "your minions spread burning ground on death, dealing 20%% of their maximum life as fire damage per second" => [
            list("ExtraMinionSkill", entry(&[("skillId", "ReplicaSiegebreakerBurningGround".into())])),
        ],
        "you can have an additional brand attached to an enemy" => [
            base("BrandsAttachedLimit", 1.0),
        ],
        "gain (%d+) grasping vines each second while stationary" => [
            base("Multiplier:GraspingVinesCount", c.num(1))
                .with_tag(multiplier("StationarySeconds").limit(10.0).limit_total())
                .with_tag(condition("Stationary")),
        ],
        "all damage inflicts poison against enemies affected by at least (%d+) grasping vines" => [
            base("PoisonChance", 100.0)
                .with_tag(at_least("GraspingVinesAffectingEnemy", c.num(1))),
            flag("FireCanPoison").with_tag(at_least("GraspingVinesAffectingEnemy", c.num(1))),
            flag("ColdCanPoison").with_tag(at_least("GraspingVinesAffectingEnemy", c.num(1))),
            flag("LightningCanPoison").with_tag(at_least("GraspingVinesAffectingEnemy", c.num(1))),
        ],
        "attack projectiles always inflict bleeding and maim, and knock back enemies" => [
            base("BleedChance", 100.0).with_flags(ModFlags::ATTACK | ModFlags::PROJECTILE),
            base("EnemyKnockbackChance", 100.0)
                .with_flags(ModFlags::ATTACK | ModFlags::PROJECTILE),
        ],
        "projectiles cannot pierce, fork or chain" => [
            flag("CannotPierce").with_flags(ModFlags::PROJECTILE),
            flag("CannotChain").with_flags(ModFlags::PROJECTILE),
            flag("CannotFork").with_flags(ModFlags::PROJECTILE),
        ],
        "critical hits inflict scorch, brittle and sapped" => [flag("CritAlwaysAltAilments")],
        "you take (%d+)%% of damage from blocked hits" => [base("BlockEffect", c.num(1))],
        "ignore attribute requirements" => [flag("IgnoreAttributeRequirements")],
        "gain no inherent bonuses from attributes" => [flag("NoAttributeBonuses")],
        "gain no inherent bonuses from strength" => [flag("NoStrengthAttributeBonuses")],
        "gain no inherent bonuses from dexterity" => [flag("NoDexterityAttributeBonuses")],
        "gain no inherent bonuses from intelligence" => [flag("NoIntelligenceAttributeBonuses")],
        "all damage taken bypasses energy shield" => [
            set("PhysicalEnergyShieldBypass", 100.0),
            set("LightningEnergyShieldBypass", 100.0),
            set("ColdEnergyShieldBypass", 100.0),
            set("FireEnergyShieldBypass", 100.0),
            set("ChaosEnergyShieldBypass", 100.0),
        ],
        "physical damage taken bypasses energy shield" => [
            base("PhysicalEnergyShieldBypass", 100.0),
        ],
        "(%d+)%% of damage taken bypasses energy shield" => [
            base("PhysicalEnergyShieldBypass", c.num(1)),
            base("LightningEnergyShieldBypass", c.num(1)),
            base("ColdEnergyShieldBypass", c.num(1)),
            base("FireEnergyShieldBypass", c.num(1)),
            base("ChaosEnergyShieldBypass", c.num(1)),
        ],
        "auras from your skills do not affect allies" => [flag("SelfAuraSkillsCannotAffectAllies")],
        "auras from your skills have (%d+)%% more effect on you" => [
            more("SkillAuraEffectOnSelf", c.num(1)),
        ],
        "auras from your skills have (%d+)%% increased effect on you" => [
            inc("SkillAuraEffectOnSelf", c.num(1)),
        ],
        "increases and reductions to mana regeneration rate instead apply to rage regeneration rate" => [
            flag("ManaRegenToRageRegen"),
        ],
        "increases and reductions to maximum energy shield instead apply to ward" => [
            flag("EnergyShieldToWard"),
        ],
        "all damage taken bypasses runic ward" => [base("WardBypass", 100.0)],
        "maximum energy shield is (%d+)" => [set("EnergyShield", c.num(1))],
        "cannot have energy shield" => [flag("CannotHaveES")],
        "regenerate ([%d%.]+) life per second per maximum energy shield" => [
            base("LifeRegen", c.num(1)).with_tag(per_stat("MaximumEnergyShield").div(1.0)),
        ],
        "while not on full life, sacrifice ([%d%.]+)%% of ?m?a?x?i?m?u?m? mana per second to recover that much life" => [
            base("ManaDegenPercent", c.num(1)).with_tag(condition("FullLife").negated()),
            base("LifeRecovery", 1.0)
                .with_tag(percent_stat("Mana", c.num(1)))
                .with_tag(condition("FullLife").negated()),
        ],
        "(%d+)%% increased maximum energy shield" => [inc("EnergyShield", c.num(1))],
        "you are blind" => [
            flag("Condition:Blinded").with_tag(condition("CannotBeBlinded").negated()),
        ],
        "armour applies to fire, cold and lightning damage taken from hits instead of physical damage" => [
            base("ArmourAppliesToFireDamageTaken", 100.0),
            base("ArmourAppliesToColdDamageTaken", 100.0),
            base("ArmourAppliesToLightningDamageTaken", 100.0),
            flag("ArmourDoesNotApplyToPhysicalDamageTaken"),
        ],
        "(%d+)%% of armour applies to fire, cold and lightning damage taken from hits" => [
            base("ArmourAppliesToFireDamageTaken", c.num(1)),
            base("ArmourAppliesToColdDamageTaken", c.num(1)),
            base("ArmourAppliesToLightningDamageTaken", c.num(1)),
        ],
        "armour applies to elemental damage" => [
            base("ArmourAppliesToFireDamageTaken", 100.0),
            base("ArmourAppliesToColdDamageTaken", 100.0),
            base("ArmourAppliesToLightningDamageTaken", 100.0),
        ],
        "%+?(%d+)%% of armour (a?l?s?o? ?)applies to elemental damage" => [
            base("ArmourAppliesToFireDamageTaken", c.num(1)),
            base("ArmourAppliesToColdDamageTaken", c.num(1)),
            base("ArmourAppliesToLightningDamageTaken", c.num(1)),
        ],
        "armour also applies to (%a+) damage taken from hits" => [
            base(&format!("ArmourAppliesTo{}DamageTaken", capitalize(c.text(1))), 100.0),
        ],
        "armour also applies to (%a+) damage" => [
            base(&format!("ArmourAppliesTo{}DamageTaken", capitalize(c.text(1))), 100.0),
        ],
        "%+?(%d+)%% of armour also applies to (%a+) damage taken from hits" => [
            base(&format!("ArmourAppliesTo{}DamageTaken", capitalize(c.text(2))), c.num(1)),
        ],
        "%+?(%d+)%% of armour also applies to (%a+) damage" => [
            base(&format!("ArmourAppliesTo{}DamageTaken", capitalize(c.text(2))), c.num(1)),
        ],
        "%+?(%d+)%% of armour also applies to (%a+) damage while on full energy shield" => [
            base(&format!("ArmourAppliesTo{}DamageTaken", capitalize(c.text(2))), c.num(1))
                .with_tag(condition("FullEnergyShield")),
        ],
        "maximum damage reduction for any damage type is (%d+)%%" => [
            max("DamageReductionMax", c.num(1)),
        ],
        "maximum (%a+) damage reduction is (%d+)%%" => [
            max(&format!("{}DamageReductionMax", capitalize(c.text(1))), c.num(2)),
        ],
        "gain additional elemental damage reduction equal to half your chaos resistance" => [
            base("ElementalDamageReduction", 1.0).with_tag(per_stat("ChaosResist").div(2.0)),
        ],
        "life recovery from flasks also applies to energy shield" => [
            flag("LifeFlaskAppliesToEnergyShield"),
        ],
        "life recovery from flasks applies to energy shield instead" => [
            flag("LifeFlaskAppliesToEnergyShield"),
            flag("LifeFlaskDoesNotApply"),
        ],
        "(%d+)%% life recovery from flasks also applies to runic ward" => [
            base("LifeFlaskRecoveryAppliesToWard", c.num(1)),
        ],
        "non%-instant mana recovery from flasks is also recovered as life" => [
            flag("ManaFlaskAppliesToLife"),
        ],
        "life leech effects recover energy shield instead while on full life" => [
            flag("ImmortalAmbition")
                .with_tag(condition("FullLife"))
                .with_tag(condition("LeechingLife")),
        ],
        "shepherd of souls" => [more("Damage", -30.0).with_tag(skill_type("Vaal").negated())],
        "(%d+)%% more attack damage if accuracy rating is higher than maximum life" => [
            more("Damage", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("MainHandAccRatingHigherThanMaxLife"))
                .with_tag(condition("MainHandAttack")),
            more("Damage", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("OffHandAccRatingHigherThanMaxLife"))
                .with_tag(condition("OffHandAttack")),
        ],
        "your hexes have infinite duration" => [
            base("Duration", f64::INFINITY).with_tag(skill_type("AppliesCurse")),
        ],
        "your curses have infinite duration" => [
            base("Duration", f64::INFINITY).with_tag(skill_type("AppliesCurse")),
        ],
        "(%d+)%% chance to defend with double your armour for each time you've been hit by an enemy recently, up to (%d+)%%" => [
            max("ArmourDefense", 100.0).with_tag(condition("ArmourMax")),
            max("ArmourDefense", (c.num(1) / 100.0).min(1.0) * 100.0)
                .with_tag(condition("ArmourAvg"))
                .with_tag(multiplier("BeenHitRecently").limit(c.num(2) / c.num(1))),
            max("ArmourDefense", ((c.num(1) / 100.0).floor()).min(1.0) * 100.0)
                .with_tag(condition("ArmourMax").negated())
                .with_tag(condition("ArmourAvg").negated())
                .with_tag(multiplier("BeenHitRecently").limit(c.num(2) / c.num(1))),
        ],
        "you can wield two%-handed axes, maces and swords in one hand" => [flag("GiantsBlood")],
        "you can equip a wand while wielding a bow" => [flag("ArcaneArchery")],
        "you can equip a focus while wielding a staff" => [flag("InstrumentsOfPower")],
        "you can equip a non%-unique sceptre while wielding a talisman" => [flag("LordOfTheWilds")],
        "gain armour equal to (%d+)%% of total strength requirements of equipped boots, gloves and helmet" => {
            armor_from_strength_requirements(c.num(1))
        },
        "(%d+)%% of strength requirements from boots, gloves and helmets also added to armour" => {
            armor_from_strength_requirements(c.num(1))
        },
        "iron grip" => [
            inc("Damage", 1.0).with_flags(ModFlags::SPELL).with_tag(per_stat("Str").div(2.0)),
            flag("NoStrBonusToLife"),
        ],
        "iron will" => [
            inc("Damage", 1.0)
                .with_flags(ModFlags::PROJECTILE | ModFlags::ATTACK)
                .with_tag(per_stat("Str").div(2.0)),
            flag("NoStrBonusToLife"),
        ],
        "(%a+) spells convert (%d+)%% of (%a+) damage to (%a+) damage" => [
            base(&format!("{}DamageConvertTo{}", capitalize(c.text(3)), capitalize(c.text(4))), c.num(2))
                .with_tag(skill_type("Spell"))
                .with_tag(skill_type(&capitalize(c.text(1)))),
        ],
        "(%a+) skills convert (%d+)%% of (%a+) damage to (%a+) damage" => [
            base(&format!("{}DamageConvertTo{}", capitalize(c.text(3)), capitalize(c.text(4))), c.num(2))
                .with_tag(skill_type(&capitalize(c.text(1)))),
        ],
        "(%a+) damage from (%a+) spells contributes to flammability and ignite magnitudes" => [
            flag(&format!("{}CanIgnite", capitalize(c.text(1))))
                .with_tag(skill_type("Spell"))
                .with_tag(skill_type(&capitalize(c.text(2)))),
        ],
        "ignite inflicted with (%a+) spells deals chaos damage instead of fire damage" => [
            flag("IgniteToChaos")
                .with_tag(skill_type("Spell"))
                .with_tag(skill_type(&capitalize(c.text(1)))),
            skill_data("IgniteToChaos", true.into())
                .with_tag(skill_type("Spell"))
                .with_tag(skill_type(&capitalize(c.text(1)))),
        ],
        "chaos incarnate" => [
            base("NonChaosDamageConvertToChaos", 100.0).with_tag(skill_type("Attack")),
            flag("ChaosCanIgnite").with_tag(skill_type("Attack")),
            flag("IgniteToChaos").with_tag(skill_type("Attack")),
            skill_data("IgniteToChaos", true.into()).with_tag(skill_type("Attack")),
        ],
        "mana leech recovers based on elemental damage types instead of physical damage" => [
            flag("ManaLeechBasedOnElementalDamage"),
            flag("Condition:NoManaLeechFromPhysicalDamage"),
        ],
    }
}
