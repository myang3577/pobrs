//! Debuffs, curses, and the conditions that lines grant.

use pob_core::mod_db::{ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    aura, base, capitalize, enemy, entry, flag, inc, list, more, nested, pascal_case, set,
};
use crate::mod_parser::special::captured::{abyssal_wasting_condition, abyssal_wasting_resistance};
use crate::mod_parser::tags::{
    TagFields, at_least, condition, enemy_condition, per_stat, percent_stat, skill_type,
    slot_number,
};

special_lines! {
    pub(in crate::mod_parser) static DEBUFFS |c| {
        "you take (%d+) chaos damage per second for 3 seconds on kill" => [
            base("ChaosDegen", c.num(1)).with_tag(condition("KilledLast3Seconds")),
        ],
        "regenerate (%d+) life per second for each (%d+)%% uncapped fire resistance" => [
            base("LifeRegen", c.num(1)).with_tag(per_stat("FireResistTotal").div(1.0 / c.num(2))),
        ],
        "regenerate (%d+) life over 1 second for each spell you cast" => [
            base("LifeRegen", c.num(1)).with_tag(condition("CastLast1Seconds")),
        ],
        "and nearby allies regenerate (%d+) life per second" => [
            aura(&base("LifeRegen", c.num(1))).with_tag(condition("KilledPoisonedLast2Seconds")),
        ],
        "(%d+)%% increased life regeneration rate" => [inc("LifeRegen", c.num(1))],
        "every (%d+) seconds, regenerate life equal to (%d+)%% of armour and evasion rating over (%d+) second" => [
            base("LifeRegen", 1.0)
                .with_tag(condition("LifeRegenBurstFull"))
                .with_tag(percent_stat("Armour", c.num(2))),
            base("LifeRegen", 1.0 / c.num(1) * c.num(3))
                .with_tag(condition("LifeRegenBurstAvg"))
                .with_tag(percent_stat("Armour", c.num(2))),
            base("LifeRegen", 1.0)
                .with_tag(condition("LifeRegenBurstFull"))
                .with_tag(percent_stat("Evasion", c.num(2))),
            base("LifeRegen", 1.0 / c.num(1) * c.num(3))
                .with_tag(condition("LifeRegenBurstAvg"))
                .with_tag(percent_stat("Evasion", c.num(2))),
        ],
        "every (%d+) seconds, regenerate energy shield equal to (%d+)%% of evasion rating over (%d+) second" => [
            base("EnergyShieldRegen", 1.0)
                .with_tag(condition("LifeRegenBurstFull"))
                .with_tag(percent_stat("Evasion", c.num(2))),
            base("EnergyShieldRegen", 1.0 / c.num(1) * c.num(3))
                .with_tag(condition("LifeRegenBurstAvg"))
                .with_tag(percent_stat("Evasion", c.num(2))),
        ],
        "regenerate (%d+)%% of life per second for each different ailment affecting you" => [
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Bleeding")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Ignited")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Scorched")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Chilled")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Frozen")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Brittle")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Shocked")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Sapped")),
            base("LifeRegenPercent", c.num(1)).with_tag(condition("Poisoned")),
        ],
        "fire skills have a (%d+)%% chance to apply fire exposure on hit" => [
            base("FireExposureChance", c.num(1)),
        ],
        "cold skills have a (%d+)%% chance to apply cold exposure on hit" => [
            base("ColdExposureChance", c.num(1)),
        ],
        "lightning skills have a (%d+)%% chance to apply lightning exposure on hit" => [
            base("LightningExposureChance", c.num(1)),
        ],
        "(%d+)%% chance to inflict cold exposure on hit with cold damage" => [
            base("ColdExposureChance", c.num(1)),
        ],
        "inflict abyssal wasting on hit" => [
            enemy(&flag("AbyssalWasted").with_flags(ModFlags::HIT).with_tag(condition("Effective"))),
        ],
        "targets affected by abyssal wasting you inflict are (%a+)" => {
            abyssal_wasting_condition(c.text(1))
        },
        "abyssal wasting also applies %-(%d+)%% to (%a+) resistance" => {
            abyssal_wasting_resistance(c.num(1), c.text(2))
        },
        "abyssal wasting you inflict also prevents targets from dealing critical hits" => [
            list("AbyssalWastingImpliesCondition", entry(&[("condition", "Condition:NeverCrit".into()), ("applyToEnemy", true.into())])),
            list("AbyssalWastingImpliesCondition", entry(&[("condition", "NeverCrit".into()), ("applyToEnemy", true.into())])),
        ],
        "(%d+)%% chance to inflict withered with hits against targets affected by abyssal wasting" => [
            list("AbyssalWastingImpliesCondition", entry(&[("condition", "Condition:CanWither".into())])),
        ],
        "(%d+)%% of ([lm][ia][fn][ea]) leeched from targets affected by abyssal wasting is instant" => [
            list("AbyssalWastingAlsoGrants", entry(&[("mod", nested(&base(&format!("Instant{}Leech", capitalize(c.text(2))), c.num(1)))), ("unscalable", true.into())])),
        ],
        "(%d+)%% increased accuracy rating against enemies affected by abyssal wasting" => [
            list("AbyssalWastingAlsoGrants", entry(&[("mod", nested(&inc("Accuracy", c.num(1)))), ("unscalable", true.into())])),
        ],
        "(%d+)%% increased chance to inflict ailments against enemies affected by abyssal wasting" => [
            list("AbyssalWastingAlsoGrants", entry(&[("mod", nested(&inc("AilmentChance", c.num(1)))), ("unscalable", true.into())])),
        ],
        "(%d+)%% increased immobilisation buildup against targets affected by abyssal wasting" => [
            list("AbyssalWastingAlsoGrants", entry(&[("mod", nested(&inc("EnemyImmobilisationBuildup", c.num(1)))), ("unscalable", true.into())])),
        ],
        "abyssal wasting you inflict also prevents targets from inflicting elemental ailments" => [
            list("AbyssalWastingAlsoGrants", entry(&[("mod", nested(&base("AvoidElementalAilments", 100.0))), ("unscalable", true.into())])),
        ],
        "hits against you have no critical damage bonus while on consecrated ground" => [
            base("ReduceCritExtraDamage", 100.0).with_tag(condition("OnConsecratedGround")),
        ],
        "socketed skills apply fire, cold and lightning exposure on hit" => [
            base("FireExposureChance", 100.0).with_tag(condition("Effective")),
            base("ColdExposureChance", 100.0).with_tag(condition("Effective")),
            base("LightningExposureChance", 100.0).with_tag(condition("Effective")),
        ],
        "inflict fire, cold, and lightning exposure on hit" => [
            base("FireExposureChance", 100.0).with_tag(condition("Effective")),
            base("ColdExposureChance", 100.0).with_tag(condition("Effective")),
            base("LightningExposureChance", 100.0).with_tag(condition("Effective")),
        ],
        "inflict fire exposure on hit" => [
            base("FireExposureChance", 100.0).with_tag(condition("Effective")),
        ],
        "inflict cold exposure on hit" => [
            base("ColdExposureChance", 100.0).with_tag(condition("Effective")),
        ],
        "inflict lightning exposure on hit" => [
            base("LightningExposureChance", 100.0).with_tag(condition("Effective")),
        ],
        "nearby enemies have fire exposure" => [
            enemy(&base("FireExposure", 30.0)).with_tag(condition("Effective")),
        ],
        "nearby enemies have cold exposure" => [
            enemy(&base("ColdExposure", 30.0)).with_tag(condition("Effective")),
        ],
        "nearby enemies have lightning exposure" => [
            enemy(&base("LightningExposure", 30.0)).with_tag(condition("Effective")),
        ],
        "nearby enemies have fire exposure while you are affected by herald of ash" => [
            enemy(&base("FireExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("AffectedByHeraldofAsh")),
        ],
        "nearby enemies have cold exposure while you are affected by herald of ice" => [
            enemy(&base("ColdExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("AffectedByHeraldofIce")),
        ],
        "nearby enemies have lightning exposure while you are affected by herald of thunder" => [
            enemy(&base("LightningExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("AffectedByHeraldofThunder")),
        ],
        "i?n?f?l?i?c?t? ?(%a-) exposure on hit if you've cast (.-) in the past (%d+) seconds" => [
            enemy(&base(&format!("{}Exposure", capitalize(c.text(1))), 30.0))
                .with_flags(ModFlags::HIT)
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(2)))))
                .with_tag(condition("Effective")),
        ],
        "inflict fire, cold and lightning exposure on nearby enemies when used" => [
            enemy(&base("FireExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("UsingFlask")),
            enemy(&base("ColdExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("UsingFlask")),
            enemy(&base("LightningExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("UsingFlask")),
        ],
        "inflict elemental exposure on hit, lowering total elemental resistances by (%d+)%%" => [
            enemy(&base("FireExposure", c.num(1))),
            enemy(&base("ColdExposure", c.num(1))),
            enemy(&base("LightningExposure", c.num(1))),
            flag("Condition:CanApplyFireExposure"),
            flag("Condition:CanApplyColdExposure"),
            flag("Condition:CanApplyLightningExposure"),
        ],
        "enemies near your linked targets have fire, cold and lightning exposure" => [
            enemy(&base("FireExposure", 30.0).with_tag(condition("NearLinkedTarget")))
                .with_tag(condition("Effective")),
            enemy(&base("ColdExposure", 30.0).with_tag(condition("NearLinkedTarget")))
                .with_tag(condition("Effective")),
            enemy(&base("LightningExposure", 30.0).with_tag(condition("NearLinkedTarget")))
                .with_tag(condition("Effective")),
        ],
        "inflict (%w+) exposure on hit, applying %-(%d+)%% to (%w+) resistance" => [
            base(&format!("{}ExposureChance", capitalize(c.text(1))), 100.0)
                .with_tag(condition("Effective")),
            enemy(&base(&format!("{}Exposure", capitalize(c.text(3))), c.num(2)))
                .with_tag(condition("Effective")),
        ],
        "while a unique enemy is in your presence, inflict (%w+) exposure on hit, applying %-(%d+)%% to (%w+) resistance" => [
            base(&format!("{}ExposureChance", capitalize(c.text(1))), 100.0)
                .with_tag(enemy_condition("RareOrUnique"))
                .with_tag(condition("Effective")),
            enemy(&base(&format!("{}Exposure", capitalize(c.text(3))), c.num(2)).with_tag(condition("RareOrUnique")))
                .with_tag(condition("Effective")),
        ],
        "while a pinnacle atlas boss is in your presence, inflict (%w+) exposure on hit, applying %-(%d+)%% to (%w+) resistance" => [
            base(&format!("{}ExposureChance", capitalize(c.text(1))), 100.0)
                .with_tag(enemy_condition("PinnacleBoss"))
                .with_tag(condition("Effective")),
            enemy(&base(&format!("{}Exposure", capitalize(c.text(3))), c.num(2)).with_tag(condition("PinnacleBoss")))
                .with_tag(condition("Effective")),
        ],
        "fire exposure you inflict applies an extra (%-?%d+)%% to fire resistance" => [
            base("ExtraFireExposure", -c.num(1)),
        ],
        "fire exposure you inflict lowers total fire resistance by an extra (%d+)%%" => [
            base("ExtraFireExposure", c.num(1)),
        ],
        "cold exposure you inflict applies an extra (%-?%d+)%% to cold resistance" => [
            base("ExtraColdExposure", -c.num(1)),
        ],
        "cold exposure you inflict lowers total cold resistance by an extra (%d+)%%" => [
            base("ExtraColdExposure", c.num(1)),
        ],
        "lightning exposure you inflict applies an extra (%-?%d+)%% to lightning resistance" => [
            base("ExtraLightningExposure", -c.num(1)),
        ],
        "lightning exposure you inflict lowers total lightning resistance by an extra (%d+)%%" => [
            base("ExtraLightningExposure", c.num(1)),
        ],
        "exposure you inflict applies at least (%-%d+)%% to the affected resistance" => [
            set("ExposureMin", -c.num(1)),
        ],
        "enemies in your presence gain critical weakness every second" => [
            flag("ApplyCriticalWeakness"),
        ],
        "every second, inflicts critical weakness on enemies in your presence for %d+ seconds?" => [
            flag("ApplyCriticalWeakness"),
        ],
        "applies critical weakness to enemies every ([%d%.]+) seconds?" => [
            flag("ApplyCriticalWeakness"),
        ],
        "inflicts critical weakness on hit" => [flag("ApplyCriticalWeakness")],
        "apply (%d+) critical weakness to enemies when consuming a mark on them" => [
            flag("ApplyCriticalWeakness"),
        ],
        "critical hits with spells apply (%d+) stacks? of critical weakness" => [
            flag("ApplyCriticalWeakness"),
        ],
        "modifiers to minimum endurance charges instead apply to minimum brutal charges" => [
            flag("MinimumEnduranceChargesEqualsMinimumBrutalCharges"),
        ],
        "modifiers to minimum frenzy charges instead apply to minimum affliction charges" => [
            flag("MinimumFrenzyChargesEqualsMinimumAfflictionCharges"),
        ],
        "modifiers to minimum power charges instead apply to minimum absorption charges" => [
            flag("MinimumPowerChargesEqualsMinimumAbsorptionCharges"),
        ],
        "maximum brutal charges is equal to maximum endurance charges" => [
            flag("MaximumEnduranceChargesEqualsMaximumBrutalCharges"),
        ],
        "maximum affliction charges is equal to maximum frenzy charges" => [
            flag("MaximumFrenzyChargesEqualsMaximumAfflictionCharges"),
        ],
        "maximum absorption charges is equal to maximum power charges" => [
            flag("MaximumPowerChargesEqualsMaximumAbsorptionCharges"),
        ],
        "gain brutal charges instead of endurance charges" => [
            flag("EnduranceChargesConvertToBrutalCharges"),
        ],
        "gain affliction charges instead of frenzy charges" => [
            flag("FrenzyChargesConvertToAfflictionCharges"),
        ],
        "gain absorption charges instead of power charges" => [
            flag("PowerChargesConvertToAbsorptionCharges"),
        ],
        "regenerate (%d+)%% life over one second when hit while sane" => [
            base("LifeRegenPercent", c.num(1))
                .with_tag(condition("Insane").negated())
                .with_tag(condition("BeenHitRecently")),
        ],
        "you [ac][ro][eu][ n][ct][o ][na]si?d?e?r?e?d? on low (%a+) while at (%d+)%% of maximum (%a+) or below ?i?n?s?t?e?a?d?" => [
            base(&format!("Low{}Percentage", capitalize(c.text(1))), c.num(2) / 100.0),
        ],
        "you [ac][ro][eu][ n][ct][o ][na]si?d?e?r?e?d? on full (%a+) while at (%d+)%% of maximum (%a+) or above ?i?n?s?t?e?a?d?" => [
            base(&format!("Full{}Percentage", capitalize(c.text(1))), c.num(2) / 100.0),
        ],
        "(%d+)%% more maximum life if you have at least (%d+) life masteries allocated" => [
            more("Life", c.num(1)).with_tag(at_least("AllocatedLifeMastery", c.num(2))),
        ],
        "right ring slot: cover enemies in frost for 5 seconds when you freeze them" => [
            base("CoveredInFrostEffect", 20.0)
                .with_tag(slot_number(2))
                .with_tag(enemy_condition("Frozen")),
        ],
        "nearby enemies are covered in ash" => [enemy(&flag("Condition:CoveredInAsh"))],
        "enemies near targets you shatter have (%d+)%% chance to be covered in frost for (%d+) seconds" => [
            base("CoveredInFrostEffect", 20.0).with_tag(condition("ShatteredEnemyRecently")),
        ],
        "debuffs on you expire (%d+)%% faster" => [base("SelfDebuffExpirationRate", c.num(1))],
        "buffs on you expire (%d+)%% slower" => [
            inc("Duration", c.num(1)).with_tag(skill_type("Buff")),
        ],
        "warcries debilitate enemies for (%d+) seconds?" => [base("DebilitateChance", 100.0)],
        "warcries debilitate enemies" => [base("DebilitateChance", 100.0)],
        "debilitate enemies for (%d+) seconds? when you suppress their spell damage" => [
            base("DebilitateChance", 100.0),
        ],
        "debilitate nearby enemies for (%d+) seconds? when f?l?a?s?k? ?effect ends" => [
            base("DebilitateChance", 100.0),
        ],
        "counterattacks have a (%d+)%% chance to debilitate on hit for (%d+) seconds?" => [
            base("DebilitateChance", c.num(1)),
        ],
        "retaliation skills debilitate enemies for (%d+) seconds on hit" => [
            base("DebilitateChance", 100.0),
        ],
        "eat a soul when you hit a unique enemy, no more than once every second" => [
            flag("Condition:CanHaveSoulEater"),
        ],
        "eat a soul when you hit a unique enemy, no more than once every [%d%.]+ seconds" => [
            flag("Condition:CanHaveSoulEater"),
        ],
        "eat a soul when you hit an enemy with an open weakness" => [
            flag("Condition:CanHaveSoulEater"),
        ],
        "gain (%d+) satiated each second while standing on blood ground" => [
            flag("Condition:CanGainSatiated"),
        ],
        "eat a soul when you hit a rare or unique enemy, no more than once every [%d%.]+ seconds" => [
            flag("Condition:CanHaveSoulEater"),
        ],
        "(%d+)%% chance to gain soul eater for (%d+) seconds on killing blow against rare and unique enemies with double strike or dual strike" => [
            flag("Condition:CanHaveSoulEater"),
        ],
        "maximum (%d+) eaten souls" => [set("SoulEaterMax", c.num(1))],
        "([%+%-]%d+) to maximum number of eaten souls" => [base("SoulEaterMax", c.num(1))],
        "(%d+)%% increased attack and cast speed if you've killed recently" => [
            inc("Speed", c.num(1))
                .with_flags(ModFlags::CAST)
                .with_tag(condition("KilledRecently")),
            inc("Speed", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("KilledRecently")),
        ],
        "gain adrenaline for 1 second when you change stance" => [
            flag("Condition:Adrenaline").with_tag(condition("StanceChangeLastSecond")),
        ],
        "with a searching eye jewel socketed, maim enemies for (%d) seconds on hit with attacks" => [
            enemy(&flag("Condition:Maimed").with_flags(ModFlags::ATTACK))
                .with_tag(condition("HaveSearchingEyeJewelIn{SlotName}")),
        ],
        "with a searching eye jewel socketed, blind enemies for (%d) seconds on hit with attacks" => [
            enemy(&flag("Condition:Blinded").with_flags(ModFlags::ATTACK))
                .with_tag(condition("HaveSearchingEyeJewelIn{SlotName}")),
        ],
        "enemies maimed by you take (%d+)%% increased damage over time" => [
            enemy(&inc("DamageTakenOverTime", c.num(1))).with_tag(enemy_condition("Maimed")),
        ],
        "(%d+)%% increased defences while you have at least four linked targets" => [
            inc("Defences", c.num(1)).with_tag(at_least("LinkedTargets", 4.0)),
        ],
        "your movement speed is equal to the highest movement speed among linked players" => [
            flag("MovementSpeedEqualHighestLinkedPlayers")
                .with_tag(at_least("LinkedTargets", 1.0)),
        ],
        "(%d+)%% increased movement speed while you have at least two linked targets" => [
            inc("MovementSpeed", c.num(1)).with_tag(at_least("LinkedTargets", 2.0)),
        ],
        "link skills have (%d+)%% increased buff effect if you have linked to a target recently" => [
            inc("BuffEffect", c.num(1))
                .with_tag(skill_type("Link"))
                .with_tag(condition("LinkedRecently")),
        ],
        "link skills can target damageable minions" => [flag("Condition:CanLinkToMinions")],
        "curses are inflicted on you instead of linked targets" => [
            list("ExtraLinkEffect", entry(&[("mod", nested(&flag("CurseImmune")))])),
        ],
        "elemental ailments are inflicted on you instead of linked targets" => [
            list("ExtraLinkEffect", entry(&[("mod", nested(&flag("ElementalAilmentImmune")))])),
        ],
        "non%-unique utility flasks you use apply to linked targets" => [
            list("ExtraLinkEffect", entry(&[("mod", nested(&flag("ParentNonUniqueFlasksAppliedToYou").with_tag(ModTag::Unscalable)))])),
        ],
        "gain unholy might on block for (%d) seconds" => [
            flag("Condition:UnholyMight").with_tag(condition("BlockedRecently")),
        ],
        "require (%d+) fewer enemies to be surrounded" => [base("SurroundedMinimum", -c.num(1))],
        "infinite parry range" => [
            inc("ParryRangeNonProj", f64::INFINITY),
            inc("ParryRangeProj", f64::INFINITY),
        ],
    }
}
