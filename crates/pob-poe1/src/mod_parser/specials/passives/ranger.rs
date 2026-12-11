//! Lines of the Deadeye, the Pathfinder, the Raider, and the Warden.

use pob_core::mod_db::{KeywordFlags as KF, Mod, ModFlags as MF};

use crate::mod_parser::modifier::{ModFields, aura, base, enemy, flag, inc, more, over};
use crate::mod_parser::skill_type::{CHANNEL, PROJECTILE, TRIGGERED};
use crate::mod_parser::specials::Special;
use crate::mod_parser::tag::{
    TagFields, cond, distance_ramp, enemy_cond, global_limit, mult, mult_at_most, not_cond,
    not_skill_type, per_stat, percent_stat, skill_type, skills, slot, stat_at_least_stat,
};

use crate::mod_parser::scan::Captures;
pub(super) static RANGER: &[Special] = &[
    // Deadeye
    ("projectiles pierce all nearby targets", |_| {
        vec![flag("PierceAllTargets")]
    }),
    ("gain %+(%d+) life when you hit a bleeding enemy", |c| {
        vec![
            base("LifeOnHit", c.num(1))
                .flags(MF::HIT)
                .tag(enemy_cond("Bleeding")),
        ]
    }),
    (
        "(%d+)%% increased blink arrow and mirror arrow cooldown recovery speed",
        |c| vec![inc("CooldownRecovery", c.num(1)).tag(skills(&["Blink Arrow", "Mirror Arrow"]))],
    ),
    (
        "critical strikes which inflict bleeding also inflict rupture",
        |_| vec![flag("Condition:CanInflictRupture").tag(not_cond("NeverCrit"))],
    ),
    ("gain %d+ gale force when you use a skill", |_| {
        vec![flag("Condition:CanGainGaleForce")]
    }),
    (
        "if you've used a skill recently, you and nearby allies have tailwind",
        |_| vec![aura(flag("Condition:Tailwind")).tag(cond("UsedSkillRecently"))],
    ),
    ("you and nearby allies have tailwind", |_| {
        vec![aura(flag("Condition:Tailwind"))]
    }),
    (
        "projectiles deal (%d+)%% more damage for each remaining chain",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .flags(MF::PROJECTILE)
                    .tag(per_stat("ChainRemaining")),
            ]
        },
    ),
    (
        "projectiles deal (%d+)%% increased damage with hits and ailments for each remaining chain",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(per_stat("ChainRemaining"))
                    .tag(skill_type(PROJECTILE)),
            ]
        },
    ),
    (
        "projectiles deal (%d+)%% increased damage with hits and ailments for each remaining chain, up to a maximum of (%d+)%%",
        damage_per_remaining_chain,
    ),
    (
        "projectiles deal (%d+)%% increased damage with hits and ailments for each remaining chain, up to (%d+)%%",
        damage_per_remaining_chain,
    ),
    (
        "projectiles deal (%d+)%% increased damage for each remaining chain",
        |c| {
            vec![
                inc("Damage", c.num(1))
                    .flags(MF::PROJECTILE)
                    .tag(per_stat("ChainRemaining")),
            ]
        },
    ),
    ("far shot", |_| vec![flag("FarShot")]),
    (
        "projectiles gain damage as they travel farther, dealing up to (%d+)%% more damage with hits and ailments",
        |c| {
            vec![
                more("Damage", c.num(1))
                    .keywords(KF::HIT | KF::AILMENT)
                    .tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
            ]
        },
    ),
    ("(%d+)%% increased mirage archer duration", |c| {
        vec![inc("MirageArcherDuration", c.num(1))]
    }),
    (
        "([%-%+]%d+) to maximum number of summoned mirage archers",
        |c| vec![base("MirageArcherMaxCount", c.num(1))],
    ),
    ("([%-%+]%d+) to maximum number of sacred wisps", |c| {
        vec![base("SacredWispsMaxCount", c.num(1))]
    }),
    // Pathfinder
    ("always poison on hit while using a flask", |_| {
        vec![base("PoisonChance", 100.0).tag(cond("UsingFlask"))]
    }),
    (
        "poisons you inflict during any flask effect have (%d+)%% chance to deal (%d+)%% more damage",
        |c| {
            vec![
                more("Damage", c.num(2) * c.num(1) / 100.0)
                    .keywords(KF::POISON)
                    .tag(cond("UsingFlask")),
            ]
        },
    ),
    (
        "immun[ei]t?y? to elemental ailments during any flask effect",
        |_| vec![flag("ElementalAilmentImmune").tag(cond("UsingFlask"))],
    ),
    (
        "grant bonuses to non%-channelling skills you use by consuming (%d+) charges from a flask of each of the following types, if possible:",
        |_| Vec::new(),
    ),
    (
        "if diamond flask charges are consumed, (%d+)%% increased critical strike chance",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .tag(not_skill_type(TRIGGERED))
                    .tag(not_skill_type(CHANNEL))
                    .tag(cond("HaveDiamondFlask")),
            ]
        },
    ),
    (
        "if diamond flask charges are consumed, %+(%d+)%% to critical strike multiplier",
        |c| {
            vec![
                base("CritMultiplier", c.num(1))
                    .tag(not_skill_type(TRIGGERED))
                    .tag(not_skill_type(CHANNEL))
                    .tag(cond("HaveDiamondFlask")),
            ]
        },
    ),
    (
        "if bismuth flask charges are consumed, penetrate (%d+)%% elemental resistances",
        |c| {
            vec![
                base("ElementalPenetration", c.num(1))
                    .tag(not_skill_type(TRIGGERED))
                    .tag(not_skill_type(CHANNEL))
                    .tag(cond("HaveBismuthFlask")),
            ]
        },
    ),
    (
        "if amethyst flask charges are consumed, (%d+)%% of physical damage as extra chaos damage",
        |c| {
            vec![
                base("PhysicalDamageGainAsChaos", c.num(1))
                    .tag(not_skill_type(TRIGGERED))
                    .tag(not_skill_type(CHANNEL))
                    .tag(cond("HaveAmethystFlask")),
            ]
        },
    ),
    // Raider
    (
        "nearby enemies have (%d+)%% less accuracy rating while you have phasing",
        |c| vec![enemy(more("Accuracy", -c.num(1))).tag(cond("Phasing"))],
    ),
    ("immun[ei]t?y? to elemental ailments while phasing", |_| {
        vec![flag("ElementalAilmentImmune").tag(cond("Phasing"))]
    }),
    (
        "nearby enemies have fire, cold and lightning exposure while you have phasing, applying %-(%d+)%% to those resistances",
        |c| {
            vec![
                enemy(base("FireExposure", -c.num(1))).tag(cond("Phasing")),
                enemy(base("ColdExposure", -c.num(1))).tag(cond("Phasing")),
                enemy(base("LightningExposure", -c.num(1))).tag(cond("Phasing")),
            ]
        },
    ),
    (
        "nearby enemies have fire, cold and lightning exposure while you have phasing",
        |_| {
            vec![
                enemy(base("FireExposure", -10.0)).tag(cond("Phasing")),
                enemy(base("ColdExposure", -10.0)).tag(cond("Phasing")),
                enemy(base("LightningExposure", -10.0)).tag(cond("Phasing")),
            ]
        },
    ),
    // Warden
    (
        "prevent %+(%d+)%% of suppressed spell damage per bark below maximum",
        |c| vec![base("SpellSuppressionEffect", c.num(1)).tag(mult("MissingBarkskinStacks"))],
    ),
    ("hits that would ignite instead scorch", |_| {
        vec![flag("IgniteCanScorch"), flag("CannotIgnite")]
    }),
    ("you can inflict an additional scorch on each enemy", |_| {
        vec![flag("ScorchCanStack"), base("ScorchStacksMax", 1.0)]
    }),
    (
        "maximum effect of shock is (%d+)%% increased damage taken",
        |c| vec![over("ShockMax", c.num(1))],
    ),
    ("you can apply up to (%d+) shocks to each enemy", |c| {
        vec![flag("ShockCanStack"), over("ShockStacksMax", c.num(1))]
    }),
    (
        "hits that fail to freeze due to insufficient freeze duration inflict hoarfrost",
        |_| vec![flag("HitsCanInflictHoarfrost")],
    ),
    (
        "your hits always inflict freeze, shock and ignite while unbound",
        |_| {
            vec![
                base("EnemyFreezeChance", 100.0).tag(cond("Unbound")),
                base("EnemyShockChance", 100.0).tag(cond("Unbound")),
                base("EnemyIgniteChance", 100.0).tag(cond("Unbound")),
            ]
        },
    ),
    ("(%d+)%% more elemental damage while unbound", |c| {
        vec![more("ElementalDamage", c.num(1)).tag(cond("Unbound"))]
    }),
    // Warden (Affliction)
    (
        "defences from equipped body armour are doubled if it has no socketed gems",
        |_| {
            vec![
                more("Defences", 100.0)
                    .tag(mult_at_most("SocketedGemsInBody Armour", 0.0))
                    .tag(cond("UsingBody Armour"))
                    .tag(slot("Body Armour"))
                    .tag([
                        mult("OathOfTheMajiDoubled"),
                        global_limit(100.0, "OathOfTheMajiLimit"),
                    ]),
                over("Multiplier:OathOfTheMajiDoubled", 1.0).tag(slot("Body Armour")),
            ]
        },
    ),
    (
        "([%+%-]%d+)%% to all elemental resistances if you have an equipped helmet with no socketed gems",
        |c| {
            vec![
                base("ElementalResist", c.num(1))
                    .tag(mult_at_most("SocketedGemsInHelmet", 0.0))
                    .tag(cond("UsingHelmet")),
            ]
        },
    ),
    (
        "(%d+)%% increased maximum life if you have equipped gloves with no socketed gems",
        |c| {
            vec![
                inc("Life", c.num(1))
                    .tag(mult_at_most("SocketedGemsInGloves", 0.0))
                    .tag(cond("UsingGloves")),
            ]
        },
    ),
    (
        "(%d+)%% increased movement speed if you have equipped boots with no socketed gems",
        |c| {
            vec![
                inc("MovementSpeed", c.num(1))
                    .tag(mult_at_most("SocketedGemsInBoots", 0.0))
                    .tag(cond("UsingBoots")),
            ]
        },
    ),
    // Warlock
    (
        "spells you cast yourself gain added physical damage equal to (%d+)%% of life cost, if life cost is not higher than the maximum you could spend",
        |c| {
            vec![
                base("PhysicalMin", 1.0)
                    .tag(percent_stat("LifeCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("LifeUnreserved", "LifeCost")),
                base("PhysicalMax", 1.0)
                    .tag(percent_stat("LifeCost", c.num(1)).floor())
                    .tag(stat_at_least_stat("LifeUnreserved", "LifeCost")),
            ]
        },
    ),
    (
        "gain maximum life instead of maximum energy shield from equipped armour items",
        |_| vec![flag("ConvertArmourESToLife")],
    ),
];

fn damage_per_remaining_chain(c: &Captures) -> Vec<Mod> {
    vec![
        inc("Damage", c.num(1))
            .keywords(KF::HIT | KF::AILMENT)
            .tag([
                per_stat("ChainRemaining"),
                global_limit(c.num(2), "FollowThrough"),
            ])
            .tag(skill_type(PROJECTILE)),
    ]
}
