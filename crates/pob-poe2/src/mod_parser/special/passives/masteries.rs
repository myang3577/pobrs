//! Accuracy, defense, exerted attack, and Aftershock lines of passives.

use pob_core::mod_db::ModFlags;

use crate::mod_parser::modifiers::{base, flag, inc, max, more};
use crate::mod_parser::tags::{TagFields, condition, enemy_condition, skill_type, stat_at_least};

special_lines! {
    pub(in crate::mod_parser) static MASTERIES |c| {
        "(%d+)%% chance to defend with double armour" => [
            max("ArmourDefense", 100.0).with_tag(condition("ArmourMax")),
            max("ArmourDefense", (c.num(1) / 100.0).min(1.0) * 100.0)
                .with_tag(condition("ArmourAvg")),
            max("ArmourDefense", ((c.num(1) / 100.0).floor()).min(1.0) * 100.0)
                .with_tag(condition("ArmourMax").negated())
                .with_tag(condition("ArmourAvg").negated()),
        ],
        "hits have (%d+)%% chance to treat enemy monster elemental resistance values as inverted" => [
            base("HitsInvertEleResChance", c.num(1) / 100.0),
        ],
        "off hand accuracy is equal to main hand accuracy while wielding a sword" => [
            flag("Condition:OffHandAccuracyIsMainHandAccuracy").with_tag(condition("UsingSword")),
        ],
        "(%d+)%% increased accuracy rating at close range" => [
            inc("AccuracyVsEnemy", c.num(1)).with_tag(condition("AtCloseRange")),
        ],
        "(%d+)%% more accuracy rating at close range" => [
            more("AccuracyVsEnemy", c.num(1)).with_tag(condition("AtCloseRange")),
        ],
        "(%d+)%% increased accuracy rating against unique enemies" => [
            inc("AccuracyVsEnemy", c.num(1)).with_tag(enemy_condition("RareOrUnique")),
        ],
        "(%d+)%% more accuracy rating against unique enemies" => [
            more("AccuracyVsEnemy", c.num(1)).with_tag(enemy_condition("RareOrUnique")),
        ],
        "(%d+)%% chance to defend with (%d+)%% of armour" => [
            max("ArmourDefense", c.num(2) - 100.0).with_tag(condition("ArmourMax")),
            max("ArmourDefense", (c.num(1) / 100.0).min(1.0) * (c.num(2) - 100.0))
                .with_tag(condition("ArmourAvg")),
            max("ArmourDefense", ((c.num(1) / 100.0).floor()).min(1.0) * (c.num(2) - 100.0))
                .with_tag(condition("ArmourMax").negated())
                .with_tag(condition("ArmourAvg").negated()),
        ],
        "defend with (%d+)%% of armour" => [max("ArmourDefense", c.num(1) - 100.0)],
        "defend with (%d+)%% of armour during effect" => [max("ArmourDefense", c.num(1) - 100.0)],
        "defend with (%d+)%% of armour while not on low energy shield" => [
            max("ArmourDefense", c.num(1) - 100.0)
                .with_tag(condition("LowEnergyShield").negated()),
        ],
        "defend with (%d+)%% of armour while you have energy shield" => [
            max("ArmourDefense", c.num(1) - 100.0).with_tag(condition("HaveEnergyShield")),
        ],
        "(%d+)%% increased armour and energy shield from equipped body armour if equipped helmet, gloves and boots all have armour and energy shield" => [
            inc("Body ArmourESAndArmour", c.num(1))
                .with_tag(stat_at_least("ArmourOnGloves", 1.0))
                .with_tag(stat_at_least("EnergyShieldOnGloves", 1.0))
                .with_tag(stat_at_least("ArmourOnHelmet", 1.0))
                .with_tag(stat_at_least("EnergyShieldOnHelmet", 1.0))
                .with_tag(stat_at_least("ArmourOnBoots", 1.0))
                .with_tag(stat_at_least("EnergyShieldOnBoots", 1.0)),
        ],
        "brands have (%d+)%% increased area of effect if (%d+)%% of attached duration expired" => [
            inc("AreaOfEffect", c.num(1))
                .with_tag(condition("BrandLastHalf"))
                .with_tag(skill_type("Brand")),
        ],
        "corrupted blood cannot be inflicted on you" => [flag("CorruptedBloodImmune")],
        "cannot be light stunned" => [flag("StunImmune")],
        "you cannot be hindered" => [flag("HinderImmune")],
        "you cannot be maimed" => [flag("MaimImmune")],
        "you cannot be impaled" => [flag("ImpaleImmune")],
        "cannot dodge roll or sprint" => [
            flag("Condition:CannotDodgeRoll"),
            flag("Condition:CannotSprint"),
        ],
        "you cannot sprint" => [flag("Condition:CannotSprint")],
        "exerted attacks deal (%d+)%% increased damage" => [
            inc("ExertIncrease", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "exerted attacks have (%d+)%% chance to deal double damage" => [
            base("ExertDoubleDamageChance", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "empowered attacks deal (%d+)%% increased damage" => [
            inc("EmpoweredIncrease", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("Empowered")),
        ],
        "ancestrally boosted attacks deal (%d+)%% increased damage" => [
            inc("AncestralBoostDamage", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "(%d+)%% increased area of effect of ancestrally boosted attacks" => [
            inc("AncestralBoostAreaOfEffect", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "every second slam skill you use yourself is ancestrally boosted" => [
            flag("AncestralEmpowerment").with_tag(skill_type("Slam")),
            flag("Condition:AncestrallyBoosted").with_tag(skill_type("Slam")),
        ],
        // Surpassing: every full 100% is a guaranteed Aftershock.
        "(%d+)%% surpassing chance for slam skills to cause an aftershock" => [
            base("AftershockChance", c.num(1)).with_tag(skill_type("Slam")),
        ],
        "(%d+)%% surpassing chance for slam skills you use yourself to cause an aftershock" => [
            base("AftershockChance", c.num(1)).with_tag(skill_type("Slam")),
        ],
        "(%d+)%% surpassing chance for mace slam skills you use yourself to cause an aftershock" => [
            base("AftershockChance", c.num(1))
                .with_flags(ModFlags::MACE)
                .with_tag(skill_type("Slam")),
        ],
        "(%d+)%% surpassing chance for shapeshift slam skills you use yourself to cause an aftershock" => [
            base("AftershockChance", c.num(1))
                .with_tag(skill_type("Slam"))
                .with_tag(skill_type("Shapeshift")),
        ],
        "(%d+)%% surpassing chance for empowered slams to cause an aftershock" => [
            base("AftershockChance", c.num(1))
                .with_tag(skill_type("Slam"))
                .with_tag(condition("Empowered")),
        ],
        "slam skills you use yourself cause an additional aftershock" => [
            base("AftershockChance", 100.0).with_tag(skill_type("Slam")),
        ],
    }
}
