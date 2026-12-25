//! Armor, block, and energy shield.

use pob_core::mod_db::ModTag;

use crate::mod_parser::modifiers::{
    allies_aura, base, capitalize, enemy, flag, inc, max, more, pascal_case, set,
};
use crate::mod_parser::special::captured::{
    stun_threshold_from_armor, threshold_from_energy_shield,
};
use crate::mod_parser::tags::{
    TagFields, at_least, condition, enemy_condition, multiplier, per_stat, percent_stat,
    stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static ARMOR_AND_BLOCK |c| {
        "cannot be blinded while on full life" => [
            flag("Condition:CannotBeBlinded").with_tag(condition("FullLife")),
        ],
        "cannot be knocked back" => [flag("KnockbackImmune")],
        "cannot be shocked" => [flag("ShockImmune")],
        "immun[ei]t?y? to shock" => [flag("ShockImmune")],
        "cannot be frozen" => [flag("FreezeImmune")],
        "immun[ei]t?y? to freeze" => [flag("FreezeImmune")],
        "cannot be chilled" => [flag("ChillImmune")],
        "immun[ei]t?y? to chill" => [flag("ChillImmune")],
        "cannot be ignited" => [flag("IgniteImmune")],
        "targets blinded by you cannot inflict damaging ailments" => [
            flag("IgniteImmune").with_tag(enemy_condition("Blinded")),
            flag("BleedImmune").with_tag(enemy_condition("Blinded")),
            flag("PoisonImmune").with_tag(enemy_condition("Blinded")),
        ],
        "immun[ei]t?y? to ignite" => [flag("IgniteImmune")],
        "you cannot be chilled or frozen" => [flag("ChillImmune"), flag("FreezeImmune")],
        "critical hits against you do not inherently inflict elemental ailments" => [
            flag("CritsOnYouDontAlwaysApplyElementalAilments"),
        ],
        "cannot be ignited while at maximum endurance charges" => [
            flag("IgniteImmune")
                .with_tag(stat_at_least_stat("EnduranceCharges", "EnduranceChargesMax"))
                .with_tag(ModTag::Unscalable),
        ],
        "grants immunity to ignite for (%d+) seconds if used while ignited" => [
            flag("IgniteImmune").with_tag(condition("UsingFlask")),
        ],
        "grants immunity to bleeding for (%d+) seconds if used while bleeding" => [
            flag("BleedImmune").with_tag(condition("UsingFlask")),
        ],
        "grants immunity to poison for (%d+) seconds if used while poisoned" => [
            flag("PoisonImmune").with_tag(condition("UsingFlask")),
        ],
        "grants immunity to freeze for (%d+) seconds if used while frozen" => [
            flag("FreezeImmune").with_tag(condition("UsingFlask")),
        ],
        "grants immunity to chill for (%d+) seconds if used while chilled" => [
            flag("ChillImmune").with_tag(condition("UsingFlask")),
        ],
        "grants immunity to shock for (%d+) seconds if used while shocked" => [
            flag("ShockImmune").with_tag(condition("UsingFlask")),
        ],
        "cannot be chilled while at maximum frenzy charges" => [
            flag("ChillImmune").with_tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
        ],
        "cannot be shocked while at maximum power charges" => [
            flag("ShockImmune").with_tag(stat_at_least_stat("PowerCharges", "PowerChargesMax")),
        ],
        "you cannot be shocked while at maximum endurance charges" => [
            flag("ShockImmune")
                .with_tag(stat_at_least_stat("EnduranceCharges", "EnduranceChargesMax")),
        ],
        "you cannot be shocked while chilled" => [
            flag("ShockImmune").with_tag(condition("Chilled")),
        ],
        "you cannot be shocked while frozen" => [flag("ShockImmune").with_tag(condition("Frozen"))],
        "cannot be shocked while chilled" => [flag("ShockImmune").with_tag(condition("Chilled"))],
        "cannot be shocked if intelligence is higher than strength" => [
            flag("ShockImmune").with_tag(condition("IntHigherThanStr")),
        ],
        "cannot be frozen if dexterity is higher than intelligence" => [
            flag("FreezeImmune").with_tag(condition("DexHigherThanInt")),
        ],
        "cannot be frozen if energy shield recharge has started recently" => [
            flag("FreezeImmune").with_tag(condition("EnergyShieldRechargeRecently")),
        ],
        "cannot be ignited if strength is higher than dexterity" => [
            flag("IgniteImmune").with_tag(condition("StrHigherThanDex")),
        ],
        "cannot be chilled while burning" => [flag("ChillImmune").with_tag(condition("Burning"))],
        "cannot be chilled while you have onslaught" => [
            flag("ChillImmune").with_tag(condition("Onslaught")),
        ],
        "cannot be chilled during onslaught" => [
            flag("ChillImmune").with_tag(condition("Onslaught")),
        ],
        "cannot be frozen or chilled if you've used a fire skill recently" => [
            flag("FreezeImmune").with_tag(condition("UsedFireSkillRecently")),
            flag("ChillImmune").with_tag(condition("UsedFireSkillRecently")),
        ],
        "cannot be inflicted with bleeding" => [flag("BleedImmune")],
        "bleeding cannot be inflicted on you" => [flag("BleedImmune")],
        "you are immune to bleeding" => [flag("BleedImmune")],
        "immune to bleeding if equipped helmet has higher armour than evasion rating" => [
            flag("BleedImmune").with_tag(condition("HelmetArmourHigherThanEvasion")),
        ],
        "immune to poison if equipped helmet has higher evasion rating than armour" => [
            flag("PoisonImmune").with_tag(condition("HelmetEvasionHigherThanArmour")),
        ],
        "immun[ei]t?y? to bleeding and corrupted blood during f?l?a?s?k? ?effect" => [
            flag("BleedImmune").with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to poison" => [flag("PoisonImmune")],
        "cannot be poisoned" => [flag("PoisonImmune")],
        "cannot be poisoned while bleeding" => [
            flag("PoisonImmune").with_tag(condition("Bleeding")),
        ],
        "immun[ei]t?y? to poison during f?l?a?s?k? ?effect" => [
            flag("PoisonImmune").with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to shock during f?l?a?s?k? ?effect" => [
            flag("ShockImmune").with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to freeze and chill during f?l?a?s?k? ?effect" => [
            flag("FreezeImmune").with_tag(condition("UsingFlask")),
            flag("ChillImmune").with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to freeze and chill while ignited" => [
            flag("FreezeImmune").with_tag(condition("Ignited")),
            flag("ChillImmune").with_tag(condition("Ignited")),
        ],
        "immun[ei]t?y? to ignite during f?l?a?s?k? ?effect" => [
            flag("IgniteImmune").with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to bleeding during f?l?a?s?k? ?effect" => [
            flag("BleedImmune").with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to curses during f?l?a?s?k? ?effect" => [
            flag("CurseImmune").with_tag(condition("UsingFlask")),
        ],
        "you are unaffected by (.+) if you've cast (.-) in the past (%d+) seconds" => [
            more(&format!("Self{}Effect", capitalize(c.text(1))), -100.0)
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(2)))))
                .with_tag(ModTag::Unscalable),
        ],
        "immun[ei]t?y? to (%a-)s? if you've cast (.-) in the past (%d+) seconds" => [
            flag(&format!("{}Immune", capitalize(c.text(1))))
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(2))))),
        ],
        "when you kill an enemy affected by a non%-aura hex, become immune to curses for remaining hex duration" => [
            flag("Condition:CanBeCurseImmune"),
        ],
        "when you kill an enemy cursed with a non%-aura hex, become immune to curses for remaining hex duration" => [
            flag("Condition:CanBeCurseImmune"),
        ],
        "immun[ei]t?y? to freeze, chill, curses and stuns during f?l?a?s?k? ?effect" => [
            flag("FreezeImmune").with_tag(condition("UsingFlask")),
            flag("ChillImmune").with_tag(condition("UsingFlask")),
            flag("CurseImmune").with_tag(condition("UsingFlask")),
            flag("StunImmune").with_tag(condition("UsingFlask")),
        ],
        "immun[ei]t?y? to (%a+) if a majority of your socketed support gems are (%a+)" => [
            flag(&format!("{}Immune", capitalize(c.text(1))))
                .with_tag(condition(&format!("Majority{}SocketedSupports", capitalize(c.text(2))))),
        ],
        "gain immunity to an elemental ailment if you have more socketed support gems of one colour than any other:" => [],
        "red: ignite" => [
            flag("IgniteImmune").with_tag(condition("MajorityRedSocketedSupports")),
        ],
        "green: shock" => [
            flag("ShockImmune").with_tag(condition("MajorityGreenSocketedSupports")),
        ],
        "blue: chill" => [
            flag("ChillImmune").with_tag(condition("MajorityBlueSocketedSupports")),
        ],
        "gain (%d+)%% of maximum energy shield as additional (%a+) threshold" => [
            base(&format!("{}Threshold", capitalize(c.text(2))), 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1))),
        ],
        "gain additional (%a+) threshold equal to (%d+)%% of maximum energy shield" => [
            base(&format!("{}Threshold", capitalize(c.text(1))), 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(2))),
        ],
        "add (%d+)%% of maximum energy shield to your (%a+) threshold" => [
            threshold_from_energy_shield(c.text(2), c.num(1)),
        ],
        "modifiers which add a percentage of maximum energy shield to your stun or ailment threshold add a percentage of maximum mana to your stun or ailment threshold instead" => [
            flag("IndomitableWill"),
        ],
        "(%d+)%% increased maximum life, mana and energy shield" => [
            inc("Life", c.num(1)),
            inc("Mana", c.num(1)),
            inc("EnergyShield", c.num(1)),
        ],
        "gain stun threshold equal to the lowest of evasion and armour on your helmet" => [
            base("StunThreshold", 1.0).with_tag(per_stat("LowestOfArmourAndEvasionOnHelmet")),
        ],
        "gain ailment threshold equal to the lowest of evasion and armour on your boots" => [
            base("AilmentThreshold", 1.0).with_tag(per_stat("LowestOfArmourAndEvasionOnBoots")),
        ],
        "gain (%d+)%% of (%a+) ?r?a?t?i?n?g? as extra (%a+) threshold" => [
            base(&format!("{}Threshold", capitalize(c.text(3))), 1.0)
                .with_tag(percent_stat(&pascal_case(c.text(2)), c.num(1))),
        ],
        "your stun threshold is doubled" => [more("StunThreshold", 100.0)],
        "(%d+)%% of base armour from equipment also added to stun threshold" => {
            stun_threshold_from_armor(c.num(1))
        },
        "gain additional stun threshold equal to (%d+)%% of (i?t?e?m? ?)armour on equipped armour items" => {
            stun_threshold_from_armor(c.num(1))
        },
        "enemies inflict elemental ailments on you instead of nearby allies" => [
            allies_aura(&flag("ElementalAilmentImmune")),
        ],
        "unaffected by curses" => [more("CurseEffectOnSelf", -100.0).with_tag(ModTag::Unscalable)],
        "unaffected by curses while affected by zealotry" => [
            more("CurseEffectOnSelf", -100.0)
                .with_tag(condition("AffectedByZealotry"))
                .with_tag(ModTag::Unscalable),
        ],
        "immun[ei]t?y? to curses while you have at least (%d+) rage" => [
            flag("CurseImmune").with_tag(at_least("Rage", c.num(1))),
        ],
        "you cannot be cursed with silence" => [flag("SilenceImmune")],
        "unaffected by ignite" => [more("SelfIgniteEffect", -100.0)],
        "unaffected by chill" => [more("SelfChillEffect", -100.0)],
        "unaffected by bleeding" => [more("SelfBleedEffect", -100.0)],
        "unaffected by chill while leeching mana" => [
            more("SelfChillEffect", -100.0).with_tag(condition("LeechingMana")),
        ],
        "unaffected by chill while channelling" => [
            more("SelfChillEffect", -100.0).with_tag(condition("Channelling")),
        ],
        "unaffected by freeze" => [more("SelfFreezeEffect", -100.0)],
        "unaffected by shock" => [more("SelfShockEffect", -100.0)],
        "unaffected by shock while leeching energy shield" => [
            more("SelfShockEffect", -100.0).with_tag(condition("LeechingEnergyShield")),
        ],
        "unaffected by shock while channelling" => [
            more("SelfShockEffect", -100.0).with_tag(condition("Channelling")),
        ],
        "unaffected by scorch" => [more("SelfScorchEffect", -100.0)],
        "unaffected by brittle" => [more("SelfBrittleEffect", -100.0)],
        "unaffected by sap" => [more("SelfSapEffect", -100.0)],
        "unaffected by damaging ailments" => [
            more("SelfBleedEffect", -100.0),
            more("SelfIgniteEffect", -100.0),
            more("SelfPoisonEffect", -100.0),
        ],
        "the effect of chill on you is reversed" => [flag("SelfChillEffectIsReversed")],
        "your movement speed is (%d+)%% of its base value" => [
            set("MovementSpeed", c.num(1) / 100.0),
        ],
        "action speed cannot be modified to below (%d+)%% base value" => [
            max("MinimumActionSpeed", c.num(1)),
        ],
        "action speed cannot be slowed below base value if you've cast (.-) in the past (%d+) seconds" => [
            max("MinimumActionSpeed", 100.0)
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(1))))),
        ],
        "action speed cannot be modified to below base value if you've cast (.-) in the past (%d+) seconds" => [
            max("MinimumActionSpeed", 100.0)
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(1))))),
        ],
        "nearby allies' action speed cannot be modified to below base value" => [
            allies_aura(&max("MinimumActionSpeed", 100.0).with_tag(ModTag::Unscalable)),
        ],
        "lightning resistance does not affect lightning damage taken" => [
            flag("SelfIgnoreLightningResistance"),
        ],
        "(%d+)%% increased maximum life and reduced fire resistance" => [
            inc("Life", c.num(1)),
            inc("FireResist", -c.num(1)),
        ],
        "(%d+)%% increased maximum mana and reduced cold resistance" => [
            inc("Mana", c.num(1)),
            inc("ColdResist", -c.num(1)),
        ],
        "(%d+)%% increased global maximum energy shield and reduced lightning resistance" => [
            inc("EnergyShield", c.num(1)),
            inc("LightningResist", -c.num(1)),
        ],
        "phasing while on low life" => [flag("Condition:Phasing").with_tag(condition("LowLife"))],
        "cannot be ignited while on low life" => [
            flag("IgniteImmune").with_tag(condition("LowLife")),
        ],
        "stun threshold is based on energy shield instead of life" => [
            flag("StunThresholdBasedOnEnergyShieldInsteadOfLife"),
            base("StunThresholdEnergyShieldPercent", 100.0),
        ],
        "stun threshold is based on (%d+)%% of your energy shield instead of life" => [
            flag("StunThresholdBasedOnEnergyShieldInsteadOfLife"),
            base("StunThresholdEnergyShieldPercent", c.num(1)),
        ],
        "stun threshold is based on (%d+)%% of your mana instead of life" => [
            flag("StunThresholdBasedOnManaInsteadOfLife"),
            base("StunThresholdManaPercent", c.num(1)),
        ],
        "gain 1 dark whisper every second there is a cursed enemy in your presence" => [
            flag("Condition:CanGainDarkWhispers"),
        ],
        "targets you fully armour break count as on full life" => [
            enemy(&flag("Condition:FullLife").with_tag(condition("ArmourFullyBroken"))),
        ],
        "heavy stuns enemies that are on full life" => [
            enemy(&flag("Condition:HeavyStunned").with_tag(condition("FullLife"))),
        ],
        "(%d+)%% increased armour per second you've been stationary, up to a maximum of (%d+)%%" => [
            inc("Armour", c.num(1))
                .with_tag(multiplier("StationarySeconds").limit(c.num(2) / c.num(1)))
                .with_tag(condition("Stationary")),
        ],
        "(%d+)%% of damage from hits is taken from your spectres' life before you" => [
            base("TakenFromSpectresBeforeYou", c.num(1)),
        ],
        "(%d+)%% of damage from hits is taken from your nearest totem's life before you" => [
            base("TakenFromTotemsBeforeYou", c.num(1)).with_tag(condition("HaveTotem")),
        ],
        "(%d+)%% of damage from hits is taken from your damageable companion's life before you" => [
            base("TakenFromCompanionBeforeYou", c.num(1)),
        ],
        "(%d+)%% of damage from deflected hits is taken from damageable companion's life before you" => [
            base("TakenFromCompanionBeforeYouFromDeflected", c.num(1)),
        ],
        "(%a+) resistance cannot be penetrated" => [
            flag(&format!("EnemyCannotPen{}Resistance", capitalize(c.text(1)))),
        ],
        "your base energy shield recharge delay is (%d+) seconds" => [
            set("EnergyShieldRechargeBase", c.num(1)),
        ],
    }
}
