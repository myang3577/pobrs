//! Lines of the ascendancies from Warden to Oracle.

use pob_core::mod_db::{Mod, ModFlags, ModType};

use crate::mod_parser::modifiers::{base, capitalize, enemy, flag, more, set};
use crate::mod_parser::tags::{
    TagFields, any_skill_type, condition, enemy_condition, global_effect, percent_stat, skill_type,
    stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static WARDEN_TO_ORACLE |c, game| {
        "hits that would ignite instead scorch" => [flag("IgniteCanScorch"), flag("CannotIgnite")],
        "you can inflict an additional scorch on each enemy" => [
            flag("ScorchCanStack"),
            base("ScorchStacksMax", 1.0),
        ],
        "maximum effect of shock is (%d+)%% increased damage taken" => [set("ShockMax", c.num(1))],
        "you can apply up to (%d+) shocks to each enemy" => [
            flag("ShockCanStack"),
            set("ShockStacksMax", c.num(1)),
        ],
        "hits that fail to freeze due to insufficient freeze duration inflict hoarfrost" => [
            flag("HitsCanInflictHoarfrost"),
        ],
        "your hits always inflict freeze, shock and ignite while unbound" => [
            base("EnemyFreezeChance", 100.0).with_tag(condition("Unbound")),
            base("EnemyShockChance", 100.0).with_tag(condition("Unbound")),
            base("EnemyIgniteChance", 100.0).with_tag(condition("Unbound")),
        ],
        "attribute requirements of gems can be sat%a+ by your highest attribute" => [
            flag("GemAttributeRequirementsSatisfiedByHighestAttribute"),
        ],
        "(%d+)%% more elemental damage while unbound" => [
            more("ElementalDamage", c.num(1)).with_tag(condition("Unbound")),
        ],
        "spells you cast yourself gain added physical damage equal to (%d+)%% of life cost, if life cost is not higher than the maximum you could spend" => [
            base("PhysicalMin", 1.0)
                .with_tag(percent_stat("LifeCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("LifeUnreserved", "LifeCost")),
            base("PhysicalMax", 1.0)
                .with_tag(percent_stat("LifeCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("LifeUnreserved", "LifeCost")),
        ],
        "attacks gain added physical damage equal to (%d+)%% of their life cost" => [
            base("PhysicalMin", 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("LifeCost", c.num(1)).floor()),
            base("PhysicalMax", 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("LifeCost", c.num(1)).floor()),
        ],
        "gain maximum life instead of maximum energy shield from equipped armour items" => [
            flag("ConvertArmourESToLife"),
        ],
        "gem quality grants socketed skills an additional effect" => [flag("GemlingQuality")],
        "you can use two copies of the same support gem in different skills" => [
            set("MaxSupportGemCopies", 2.0),
        ],
        "you can use each type of support gem an additional time in different skills" => [
            set("MaxSupportGemCopies", 2.0),
        ],
        "skills have (%d+)%% increased critical hit chance per connected blue support gem" => [
            Mod::new("SkillCritChanceIncreasedPerBlueSupport", ModType::Flag, c.num(1).into()),
        ],
        "skills deal (%d+)%% increased damage per connected red support gem" => [
            Mod::new("SkillDamageIncreasedPerRedSupport", ModType::Flag, c.num(1).into()),
        ],
        "skills have (%d+)%% increased skill speed per connected green support gem" => [
            Mod::new("SkillSpeedIncreasedPerGreenSupport", ModType::Flag, c.num(1).into()),
        ],
        "for each colour of socketed support gem that is most numerous, gain:" => [],
        "red: hits against you have no critical damage bonus" => [
            base("ReduceCritExtraDamage", 100.0)
                .with_tag(condition("MostNumerousRedSocketedSupports")),
        ],
        "blue: skills have (%d+)%% less cost" => [
            more("Cost", -c.num(1)).with_tag(condition("MostNumerousBlueSocketedSupports")),
        ],
        "green: (%d+)%% less movement speed penalty from using skills while moving" => [
            more("MovementSpeedPenalty", -c.num(1))
                .with_tag(condition("MostNumerousGreenSocketedSupports")),
        ],
        "targets can be affected by two of your shocks at the same time" => [
            flag("ShockCanStack"),
            set("ShockStacksMax", 2.0),
        ],
        "targets can be affected by two of your chills at the same time" => [
            flag("ChillCanStack"),
            set("ChillStacksMax", 2.0),
        ],
        "your chills can slow targets by up to a maximum of (%d+)%%" => [set("ChillMax", c.num(1))],
        "%+(%d+) to limit for elemental skills" => [
            base("SkillLimit", c.num(1))
                .with_tag(any_skill_type(&["Cold", "Fire", "Lightning"])),
        ],
        "base maximum nightguard is (%d+)" => [flag("PlayerHasNightguard"), base("Nightguard", c.num(1))],
        "removes all spirit" => [set("Spirit", 0.0)],
        "(%d+)%% chance to gain (%d+)%% of damage with hits as extra (%a+) damage" => [
            base(&format!("DamageGainAs{}", capitalize(c.text(3))), c.num(2) * (c.num(1) / 100.0))
                .with_flags(ModFlags::HIT),
        ],
        "effect and duration of flames of chayula on you is doubled" => [
            flag("BreachFlameEffectDoubled"),
        ],
        "all flames of chayula that you manifest are red" => [flag("BreachFlameOnlyRed")],
        "all flames of chayula that you manifest are blue" => [flag("BreachFlameOnlyBlue")],
        "all flames of chayula that you manifest are purple" => [flag("BreachFlameOnlyPurple")],
        "mana leech recovers based on other damage types damage as well as physical damage" => [
            flag("ManaLeechBasedOnElementalDamage"),
            flag("ManaLeechBasedOnChaosDamage"),
        ],
        "grants unravelling" => [flag("Unravelling")],
        "critical hits ignore non%-negative enemy monster elemental resistances" => [
            flag("IgnoreNonNegativeEleRes").with_tag(condition("CriticalStrike")),
        ],
        "(%d+)%% chance on shocking enemies to created shocked ground" => [
            base("ShockBase", game?.base_shock_magnitude).with_tag(enemy_condition("OnShockedGround")),
        ],
        "on freezing enemies create chilled ground" => [
            base("ChillBase", 30.0).with_tag(enemy_condition("OnChilledGround")),
        ],
        "physical damage reduction from armour is based on your combined armour and evasion rating" => [
            base("EvasionAppliesToPhysicalDamageTaken", 100.0),
        ],
        "skills have (%d+)%% chance to not consume a cooldown when used" => [
            base("CooldownChanceNotConsume", c.num(1) / 100.0).with_tag(skill_type("Cooldown")),
        ],
        "every (%d+) seconds, gain (%d+)%% more cast speed for (%d+) seconds" => [
            more("Speed", c.num(2))
                .with_flags(ModFlags::CAST)
                .with_tag(global_effect("Buff", "Quicksand Hourglass"))
                .with_tag(condition("QuicksandHourglass")),
            flag("Condition:CanGainQuicksandHourglass"),
        ],
        "demonflame has no maximum" => [base("Multiplier:DemonFlameMaximum", 999.0)],
        "enemies in your presence have exposure" => [
            enemy(&base("FireExposure", 30.0).with_tag(enemy_condition("EnemyInPresence"))),
            enemy(&base("ColdExposure", 30.0).with_tag(enemy_condition("EnemyInPresence"))),
            enemy(&base("LightningExposure", 30.0).with_tag(enemy_condition("EnemyInPresence"))),
        ],
        "inevitable critical hits" => [flag("InevitableCriticalHits")],
        "inevitable attack critical hits" => [
            flag("InevitableCriticalHits").with_flags(ModFlags::ATTACK),
        ],
        "walk the paths not taken" => [],
        "gain the benefits of bonded modifiers on runes and idols" => [flag("CanUseBonded")],
        "other idols socketed in this item gain the benefits of their bonded modifiers" => [
            flag("SocketedIdolsUseBondedModifiers"),
        ],
        "idols socketed in this item gain the benefits of their bonded modifiers" => [
            flag("SocketedIdolsUseBondedModifiers"),
        ],
    }
}
