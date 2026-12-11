//! Stat lines of keystones that change how pools, costs, and defences work.

use pob_core::mod_db::{KeywordFlags as KF, ModFlags as MF, ModValue};

use crate::mod_parser::modifier::{
    ModFields, base, enemy, flag, inc, list, minion, more, over, text_list,
};
use crate::mod_parser::skill_type::APPLIES_CURSE;
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{defend, defend_per_hit, gain_no, gem_property};
use crate::mod_parser::tag::{
    TagFields, any_cond, cond, global, mult, mult_at_least, not_cond, per_stat, percent_stat,
    skill_type, socketed, stat_at_least_stat,
};

pub(super) static KEYSTONE_RULES: &[Special] = &[
    // The node itself is detected by the code that handles it
    (
        "spend energy shield before mana for skill m?a?n?a? ?costs",
        |_| Vec::new(),
    ),
    (
        "you have perfect agony if you've dealt a critical strike recently",
        |_| vec![text_list("Keystone", "Perfect Agony").tag(cond("CritRecently"))],
    ),
    ("energy shield protects mana instead of life", |_| {
        vec![flag("EnergyShieldProtectsMana")]
    }),
    (
        "modifiers to critical strike multiplier also apply to damage over time multiplier for ailments from critical strikes at (%d+)%% of their value",
        |c| vec![base("CritMultiplierAppliesToDegen", c.num(1))],
    ),
    (
        "damage over time multiplier for ailments is equal to critical strike multiplier",
        |_| vec![flag("DotMultiplierIsCritMultiplier")],
    ),
    (
        "%+(%d+)%% to cold damage over time multiplier for each (%d+)%% overcapped cold resistance",
        |c| {
            vec![
                base("ColdDotMultiplier", c.num(1))
                    .tag(per_stat("ColdResistOverCap").div(c.num(2))),
            ]
        },
    ),
    (
        "your bleeding does not deal extra damage while the enemy is moving",
        |_| vec![flag("Condition:NoExtraBleedDamageToMovingEnemy")],
    ),
    (
        "your bleeding does not deal extra damage while the enemy is moving and cannot be aggravated",
        |_| {
            vec![
                flag("Condition:NoExtraBleedDamageToMovingEnemy"),
                flag("Condition:CannotAggravate"),
            ]
        },
    ),
    (
        "you and enemies in your presence count as moving while affected by elemental ailments",
        |_| {
            vec![
                enemy(flag("Condition:Moving").tag(any_cond(&[
                    "Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped",
                ]))),
                flag("Condition:Moving").tag(any_cond(&[
                    "Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped",
                ])),
            ]
        },
    ),
    (
        "you can inflict bleeding on an enemy up to (%d+) times?",
        |c| {
            vec![
                over("BleedStacksMax", c.num(1)),
                flag("Condition:HaveCrimsonDance"),
            ]
        },
    ),
    (
        "your minions spread caustic ground on death, dealing (%d+)%% of their maximum life as chaos damage per second",
        |c| {
            vec![
                list(
                    "ExtraMinionSkill",
                    &[("skillId", ModValue::from("SiegebreakerCausticGround"))],
                ),
                minion(base(
                    "Multiplier:SiegebreakerCausticGroundPercent",
                    c.num(1),
                )),
            ]
        },
    ),
    (
        "your minions spread burning ground on death, dealing (%d+)%% of their maximum life as fire damage per second",
        |c| {
            vec![
                list(
                    "ExtraMinionSkill",
                    &[(
                        "skillId",
                        ModValue::from("ReplicaSiegebreakerBurningGround"),
                    )],
                ),
                minion(base(
                    "Multiplier:SiegebreakerBurningGroundPercent",
                    c.num(1),
                )),
            ]
        },
    ),
    (
        "you can have an additional brand attached to an enemy",
        |_| vec![base("BrandsAttachedLimit", 1.0)],
    ),
    (
        "gain (%d+) grasping vines each second while stationary",
        |c| {
            vec![
                base("Multiplier:GraspingVinesCount", c.num(1))
                    .tag(mult("StationarySeconds").limit(10.0).limit_total())
                    .tag(cond("Stationary")),
            ]
        },
    ),
    (
        "all damage inflicts poison against enemies affected by at least (%d+) grasping vines",
        |c| {
            vec![
                base("PoisonChance", 100.0)
                    .tag(mult_at_least("GraspingVinesAffectingEnemy", c.num(1))),
                flag("FireCanPoison").tag(mult_at_least("GraspingVinesAffectingEnemy", c.num(1))),
                flag("ColdCanPoison").tag(mult_at_least("GraspingVinesAffectingEnemy", c.num(1))),
                flag("LightningCanPoison")
                    .tag(mult_at_least("GraspingVinesAffectingEnemy", c.num(1))),
            ]
        },
    ),
    (
        "attack projectiles always inflict bleeding and maim, and knock back enemies",
        |_| {
            vec![
                base("BleedChance", 100.0).flags(MF::ATTACK | MF::PROJECTILE),
                base("EnemyKnockbackChance", 100.0).flags(MF::ATTACK | MF::PROJECTILE),
            ]
        },
    ),
    ("projectiles cannot pierce, fork or chain", |_| {
        vec![
            flag("CannotPierce").flags(MF::PROJECTILE),
            flag("CannotChain").flags(MF::PROJECTILE),
            flag("CannotFork").flags(MF::PROJECTILE),
        ]
    }),
    (
        "projectiles cannot continue after colliding with targets",
        |_| {
            vec![
                flag("CannotPierce").flags(MF::PROJECTILE),
                flag("CannotChain").flags(MF::PROJECTILE),
                flag("CannotFork").flags(MF::PROJECTILE),
                flag("CannotSplit").flags(MF::PROJECTILE),
            ]
        },
    ),
    (
        "critical strikes inflict scorch, brittle and sapped",
        |_| vec![flag("CritAlwaysAltAilments")],
    ),
    ("chance to block attack damage is doubled", |_| {
        vec![more("BlockChance", 100.0)]
    }),
    ("chance to block spell damage is doubled", |_| {
        vec![more("SpellBlockChance", 100.0)]
    }),
    ("you take (%d+)%% of damage from blocked hits", |c| {
        vec![base("BlockEffect", c.num(1))]
    }),
    ("ignore attribute requirements", |_| {
        vec![flag("IgnoreAttributeRequirements")]
    }),
    (
        "ignore attribute requirements of gems socketed in blue sockets",
        |_| vec![gem_property("all", "req", 0.0).tag(socketed().color("B"))],
    ),
    ("ignore attribute requirements of socketed gems", |_| {
        vec![gem_property("all", "req", 0.0).tag(socketed())]
    }),
    ("gain no inherent bonuses from attributes", |_| {
        vec![flag("NoAttributeBonuses")]
    }),
    ("gain no inherent bonuses from strength", |_| {
        vec![flag("NoStrengthAttributeBonuses")]
    }),
    ("gain no inherent bonuses from dexterity", |_| {
        vec![flag("NoDexterityAttributeBonuses")]
    }),
    ("gain no inherent bonuses from intelligence", |_| {
        vec![flag("NoIntelligenceAttributeBonuses")]
    }),
    ("gain no (.+) from equipped (.+)", |c| {
        gain_no(c.text(1), c.text(2))
    }),
    ("all damage taken bypasses energy shield", |_| {
        vec![
            over("PhysicalEnergyShieldBypass", 100.0),
            over("LightningEnergyShieldBypass", 100.0),
            over("ColdEnergyShieldBypass", 100.0),
            over("FireEnergyShieldBypass", 100.0),
            over("ChaosEnergyShieldBypass", 100.0),
        ]
    }),
    ("physical damage taken bypasses energy shield", |_| {
        vec![base("PhysicalEnergyShieldBypass", 100.0)]
    }),
    ("auras from your skills do not affect allies", |_| {
        vec![flag("SelfAuraSkillsCannotAffectAllies")]
    }),
    (
        "auras from your skills have (%d+)%% more effect on you",
        |c| vec![more("SkillAuraEffectOnSelf", c.num(1))],
    ),
    (
        "auras from your skills have (%d+)%% increased effect on you",
        |c| vec![inc("SkillAuraEffectOnSelf", c.num(1))],
    ),
    (
        "increases and reductions to mana regeneration rate instead apply to rage regeneration rate",
        |_| vec![flag("ManaRegenToRageRegen")],
    ),
    (
        "increases and reductions to maximum energy shield instead apply to ward",
        |_| vec![flag("EnergyShieldToWard")],
    ),
    ("(%d+)%% of damage taken bypasses ward", |c| {
        vec![base("WardBypass", c.num(1))]
    }),
    ("ward has a (%d+)%% chance to not break", |c| {
        vec![base("WardAvoidBreakChance", c.num(1))]
    }),
    (
        "damage taken bypasses unbroken ward if the hit deals less damage than (%d+)%% of ward",
        |c| vec![base("WardBypassBelowPercent", c.num(1))],
    ),
    ("maximum energy shield is (%d+)", |c| {
        vec![over("EnergyShield", c.num(1))]
    }),
    (
        "while not on full life, sacrifice ([%d%.]+)%% of mana per second to recover that much life",
        |c| {
            vec![
                base("ManaDegenPercent", c.num(1)).tag(not_cond("FullLife")),
                base("LifeRecovery", 1.0)
                    .tag(percent_stat("Mana", c.num(1)))
                    .tag(not_cond("FullLife")),
            ]
        },
    ),
    ("(%d+)%% increased maximum energy shield", |c| {
        vec![inc("EnergyShield", c.num(1)).tag(global())]
    }),
    // Override as increased maximum is always global
    ("you are blind", |_| {
        vec![flag("Condition:Blinded").tag(not_cond("CannotBeBlinded"))]
    }),
    (
        "armour applies to fire, cold and lightning damage taken from hits instead of physical damage",
        |_| {
            vec![
                base("ArmourAppliesToFireDamageTaken", 100.0),
                base("ArmourAppliesToColdDamageTaken", 100.0),
                base("ArmourAppliesToLightningDamageTaken", 100.0),
                flag("ArmourDoesNotApplyToPhysicalDamageTaken"),
            ]
        },
    ),
    (
        "(%d+)%% of armour also applies to chaos damage taken from hits",
        |c| vec![base("ArmourAppliesToChaosDamageTaken", c.num(1))],
    ),
    (
        "armour also applies to chaos damage taken from hits",
        |_| vec![base("ArmourAppliesToChaosDamageTaken", 100.0)],
    ),
    (
        "maximum damage reduction for any damage type is (%d+)%%",
        |c| vec![over("DamageReductionMax", c.num(1))],
    ),
    (
        "gain additional elemental damage reduction equal to half your chaos resistance",
        |_| vec![base("ElementalDamageReduction", 1.0).tag(per_stat("ChaosResist").div(2.0))],
    ),
    (
        "(%d+)%% of maximum mana is converted to twice that much armour",
        |c| vec![base("ManaConvertToArmour", c.num(1))],
    ),
    (
        "life recovery from flasks also applies to energy shield",
        |_| vec![flag("LifeFlaskAppliesToEnergyShield")],
    ),
    (
        "increases? to cast speed from arcane surge also applies to movement speed",
        |_| vec![flag("ArcaneSurgeCastSpeedToMovementSpeed")],
    ),
    (
        "arcane surge also grants (%d+)%% increased life regeneration rate to you",
        |c| vec![inc("ArcaneSurgeAlsoLifeRegen", c.num(1))],
    ),
    (
        "increases and reductions to effect of flasks applied to you also applies to effect of arcane surge on you at (%d+)%% of their value",
        |c| vec![base("FlaskEffectToArcaneSurgeEffect", c.num(1))],
    ),
    (
        "non%-instant mana recovery from flasks is also recovered as life",
        |_| vec![flag("ManaFlaskAppliesToLife")],
    ),
    (
        "life leech effects recover energy shield instead while on full life",
        |_| {
            vec![
                flag("ImmortalAmbition")
                    .tag(cond("FullLife"))
                    .tag(cond("LeechingLife")),
            ]
        },
    ),
    ("shepherd of souls", |_| vec![flag("ShepherdOfSouls")]),
    (
        "you have shepherd of souls if at least (%d+) corrupted items are equipped",
        |c| vec![flag("ShepherdOfSouls").tag(mult_at_least("CorruptedItem", c.num(1)))],
    ),
    (
        "you have everlasting sacrifice if at least (%d+) corrupted items are equipped",
        |c| {
            vec![
                flag("Condition:EverlastingSacrifice")
                    .tag(mult_at_least("CorruptedItem", c.num(1))),
            ]
        },
    ),
    (
        "adds (%d+) to (%d+) attack physical damage to melee skills per (%d+) dexterity while you are unencumbered",
        |c| {
            vec![
                base("PhysicalMin", c.num(1))
                    .flags(MF::MELEE)
                    .keywords(KF::ATTACK)
                    .tag(per_stat("Dex").div(c.num(3)))
                    .tag(cond("Unencumbered")),
                base("PhysicalMax", c.num(2))
                    .flags(MF::MELEE)
                    .keywords(KF::ATTACK)
                    .tag(per_stat("Dex").div(c.num(3)))
                    .tag(cond("Unencumbered")),
            ]
        },
    ),
    (
        "adds (%d+) to (%d+) fire damage to attacks for every (%d+)%% your light radius is above base value",
        |c| {
            vec![
                base("FireMin", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(per_stat("LightRadiusInc").div(c.num(3))),
                base("FireMax", c.num(2))
                    .flags(MF::ATTACK)
                    .tag(per_stat("LightRadiusInc").div(c.num(3))),
            ]
        },
    ),
    (
        "(%d+)%% more attack damage if accuracy rating is higher than maximum life",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(cond("MainHandAccRatingHigherThanMaxLife"))
                    .tag(cond("MainHandAttack")),
                more("Damage", c.num(1))
                    .flags(MF::ATTACK)
                    .tag(cond("OffHandAccRatingHigherThanMaxLife"))
                    .tag(cond("OffHandAttack")),
            ]
        },
    ),
    ("your hexes have infinite duration", |_| {
        vec![base("Duration", f64::INFINITY).tag(skill_type(APPLIES_CURSE))]
    }),
    (
        "(%d+)%% chance to defend with double your armour for each time you've been hit by an enemy recently, up to (%d+)%%",
        |c| defend_per_hit(c.num(1), 200.0, c.num(2)),
    ),
    (
        "(%d+)%% chance to defend with (%d+)%% of armour for each time you've been hit by an enemy recently, up to (%d+)%%",
        |c| defend_per_hit(c.num(1), c.num(2), c.num(3)),
    ),
    // Legacy support
    ("(%d+)%% chance to defend with double armour", |c| {
        defend(c.num(1), 200.0)
    }),
    ("iron reflexes while stationary", |_| {
        vec![text_list("Keystone", "Iron Reflexes").tag(cond("Stationary"))]
    }),
    (
        "you have iron reflexes while at maximum frenzy charges",
        |_| {
            vec![
                text_list("Keystone", "Iron Reflexes")
                    .tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
            ]
        },
    ),
    (
        "you have zealot's oath if you haven't been hit recently",
        |_| vec![text_list("Keystone", "Zealot's Oath").tag(not_cond("BeenHitRecently"))],
    ),
    (
        "you have far shot while you do not have iron reflexes",
        |_| vec![flag("FarShot").tag(not_cond("HaveIronReflexes"))],
    ),
    (
        "you have resolute technique while you do not have elemental overload",
        |_| {
            vec![text_list("Keystone", "Resolute Technique").tag(not_cond("HaveElementalOverload"))]
        },
    ),
];
