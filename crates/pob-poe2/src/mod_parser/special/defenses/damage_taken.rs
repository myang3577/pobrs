//! Damage taken and avoidance.

use pob_core::mod_db::ModTag;

use crate::mod_parser::modifiers::{
    base, capitalize, condition_var, enemy, flag, inc, list, max, minion, more, set,
};
use crate::mod_parser::tags::{
    TagFields, any_condition, condition, multiplier, per_stat, percent_stat, slot_number,
    stat_at_least, stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static DAMAGE_TAKEN |c| {
        "chaos damage t?a?k?e?n? ?does not bypass energy shield" => [
            flag("ChaosNotBypassEnergyShield"),
        ],
        "(%d+)%% of chaos damage t?a?k?e?n? ?does not bypass energy shield" => [
            base("ChaosEnergyShieldBypass", -c.num(1)),
        ],
        "chaos damage t?a?k?e?n? ?does not bypass energy shield while not on low life" => [
            flag("ChaosNotBypassEnergyShield").with_tag(any_condition(&["LowLife"]).negated()),
        ],
        "chaos damage t?a?k?e?n? ?does not bypass energy shield while not on low life or low mana" => [
            flag("ChaosNotBypassEnergyShield")
                .with_tag(any_condition(&["LowLife", "LowMana"]).negated()),
        ],
        "chaos damage is taken from mana before life" => [
            base("ChaosDamageTakenFromManaBeforeLife", 100.0),
        ],
        "minions take (%d+)%% increased damage" => [minion(&inc("DamageTaken", c.num(1)))],
        "minions take (%d+)%% reduced damage" => [minion(&inc("DamageTaken", -c.num(1)))],
        "you and your minions take (%d+)%% reduced reflected (%w+) damage" => [
            inc(&format!("{}ReflectedDamageTaken", capitalize(c.text(2))), -c.num(1))
                .with_tag(ModTag::Unscalable),
            minion(&inc(&format!("{}ReflectedDamageTaken", capitalize(c.text(2))), -c.num(1)).with_tag(ModTag::Unscalable)),
        ],
        "you and your minions take (%d+)%% reduced reflected damage" => [
            inc("ReflectedDamageTaken", -c.num(1)).with_tag(ModTag::Unscalable),
            minion(&inc("ReflectedDamageTaken", -c.num(1)).with_tag(ModTag::Unscalable)),
        ],
        "damage cannot be reflected" => [
            more("ReflectedDamageTaken", -100.0).with_tag(ModTag::Unscalable),
        ],
        "you have mind over matter while at maximum power charges" => [
            list("Keystone", "Mind Over Matter".into())
                .with_tag(stat_at_least_stat("PowerCharges", "PowerChargesMax")),
        ],
        "cannot evade enemy attacks" => [flag("CannotEvade")],
        "attacks cannot hit you" => [flag("AlwaysEvade")],
        "attacks against you always hit" => [flag("CannotEvade")],
        "maximum chance to evade is (%d+)%%" => [max("EvadeChanceMax", c.num(1))],
        "chance to evade is unlucky" => [flag("UnluckyEvade")],
        "modifiers to maximum block chance instead apply to maximum resistances" => [
            flag("MaxBlockChanceModsApplyMaxResist"),
        ],
        "you cannot block" => [flag("CannotBlockAttacks")],
        "cannot block" => [flag("CannotBlockAttacks"), flag("CannotBlockSpells")],
        "cannot block while you have no energy shield" => [
            flag("CannotBlockAttacks").with_tag(condition("HaveEnergyShield").negated()),
            flag("CannotBlockSpells").with_tag(condition("HaveEnergyShield").negated()),
        ],
        "cannot block attacks" => [flag("CannotBlockAttacks")],
        "cannot block attack damage" => [flag("CannotBlockAttacks")],
        "cannot block spells" => [flag("CannotBlockSpells")],
        "cannot block spell damage" => [flag("CannotBlockSpells")],
        "monsters cannot block your attacks" => [enemy(&flag("CannotBlockAttacks"))],
        "damage t?a?k?e?n? from blocked hits cannot bypass energy shield" => [
            flag("BlockedDamageDoesntBypassES").with_tag(condition("EVBypass").negated()),
        ],
        "damage t?a?k?e?n? from unblocked hits always bypasses energy shield" => [
            flag("UnblockedDamageDoesBypassES").with_tag(condition("EVBypass").negated()),
        ],
        "recover (%d+) life when you block" => [base("LifeOnBlock", c.num(1))],
        "recover (%d+) runic ward when you block" => [base("WardOnBlock", c.num(1))],
        "recover (%d+) energy shield when you block spell damage" => [
            base("EnergyShieldOnSpellBlock", c.num(1)),
        ],
        "recover (%d+) energy shield when you suppress spell damage" => [
            base("EnergyShieldOnSuppress", c.num(1)),
        ],
        "recover (%d+) life when you suppress spell damage" => [base("LifeOnSuppress", c.num(1))],
        "recover (%d+)%% of  ?m?a?x?i?m?u?m? life when you block" => [
            base("LifeOnBlock", 1.0).with_tag(percent_stat("Life", c.num(1))),
        ],
        "recover (%d+)%% of  ?m?a?x?i?m?u?m? life when you block attack damage while wielding a staff" => [
            base("LifeOnBlock", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(condition("UsingStaff")),
        ],
        "recover (%d+)%% of your maximum mana when you block" => [
            base("ManaOnBlock", 1.0).with_tag(percent_stat("Mana", c.num(1))),
        ],
        "recover (%d+)%% of energy shield when you block" => [
            base("EnergyShieldOnBlock", 1.0).with_tag(percent_stat("EnergyShield", c.num(1))),
        ],
        "recover (%d+)%% of energy shield when you block spell damage while wielding a staff" => [
            base("EnergyShieldOnSpellBlock", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(condition("UsingStaff")),
        ],
        "replenishes energy shield by (%d+)%% of armour when you block" => [
            base("EnergyShieldOnBlock", 1.0).with_tag(percent_stat("Armour", c.num(1))),
        ],
        "recover energy shield equal to (%d+)%% of armour when you block" => [
            base("EnergyShieldOnBlock", 1.0).with_tag(percent_stat("Armour", c.num(1))),
        ],
        "(%d+)%% of damage taken while affected by clarity recouped as mana" => [
            base("ManaRecoup", c.num(1)).with_tag(condition("AffectedByClarity")),
        ],
        "recoup effects instead occur over 4 seconds" => [flag("4SecondRecoup")],
        "life recoup effects instead occur over 4 seconds" => [flag("4SecondLifeRecoup")],
        "damage taken recouped as (%a+) is also recouped as energy shield" => [
            flag(&format!("Add{}RecoupToEnergyShieldRecoup", capitalize(c.text(1)))),
        ],
        "([%d%).]+)%% of physical damage prevented from hits in the past (%d+) seconds is regenerated as life per second" => [
            base("PhysicalDamageMitigatedLifePseudoRecoup", c.num(1) * c.num(2)),
            base("PhysicalDamageMitigatedLifePseudoRecoupDuration", c.num(2)),
        ],
        "([%d%.]+)%% of physical damage prevented from hits recently is regenerated as energy shield per second" => [
            base("PhysicalDamageMitigatedEnergyShieldPseudoRecoup", c.num(1) * 4.0),
        ],
        "cannot leech or regenerate mana" => [flag("NoManaRegen"), flag("CannotLeechMana")],
        "right ring slot: you cannot regenerate mana" => [
            flag("NoManaRegen").with_tag(slot_number(2)),
        ],
        "cannot regenerate mana if you haven't dealt a critical hit recently" => [
            flag("NoManaRegen").with_tag(condition("CritRecently").negated()),
        ],
        "y?o?u? ?cannot recharge energy shield" => [flag("NoEnergyShieldRecharge")],
        "energy shield does not recharge" => [flag("NoEnergyShieldRecharge")],
        "you cannot regenerate energy shield" => [flag("NoEnergyShieldRegen")],
        "cannot recharge or regenerate energy shield" => [
            flag("NoEnergyShieldRecharge"),
            flag("NoEnergyShieldRegen"),
        ],
        "enemies you (%a+) cannot recharge energy shield" => [
            enemy(&flag("NoEnergyShieldRecharge")).with_tag(condition(&condition_var(c.text(1)))),
        ],
        "left ring slot: you cannot recharge or regenerate energy shield" => [
            flag("NoEnergyShieldRecharge").with_tag(slot_number(1)),
            flag("NoEnergyShieldRegen").with_tag(slot_number(1)),
        ],
        "cannot gain energy shield" => [flag("CannotGainEnergyShield")],
        "cannot gain life" => [flag("CannotGainLife")],
        "cannot gain mana" => [flag("CannotGainMana")],
        "cannot recover life other than from leech" => [
            flag("CannotRecoverLifeOutsideLeech"),
            flag("NoLifeRegen"),
        ],
        "cannot gain energy shield during f?l?a?s?k? ?effect" => [
            flag("CannotGainEnergyShield").with_tag(condition("UsingFlask")),
        ],
        "cannot gain life during f?l?a?s?k? ?effect" => [
            flag("CannotGainLife").with_tag(condition("UsingFlask")),
        ],
        "cannot gain mana during f?l?a?s?k? ?effect" => [
            flag("CannotGainMana").with_tag(condition("UsingFlask")),
        ],
        "cannot gain spirit from equipment" => [flag("CannotGainSpiritFromEquipment")],
        "life that would be lost by taking damage is instead reserved" => [
            flag("DamageInsteadReservesLife"),
        ],
        "you have no armour or energy shield" => [set("Armour", 0.0), set("EnergyShield", 0.0)],
        "you have no armour or maximum energy shield" => [
            set("Armour", 0.0),
            set("EnergyShield", 0.0),
        ],
        "defences are zero" => [
            set("Armour", 0.0),
            set("EnergyShield", 0.0),
            set("Evasion", 0.0),
            set("Ward", 0.0),
        ],
        "you have no intelligence" => [set("Int", 0.0)],
        "elemental resistances are zero" => [
            set("FireResist", 0.0),
            set("ColdResist", 0.0),
            set("LightningResist", 0.0),
        ],
        "you have no spirit" => [set("Spirit", 0.0)],
        "you have no lightning resistance" => [set("LightningResist", 0.0)],
        "gain 1 leviathan scale every 4 seconds" => [
            more("Armour", 4.0).with_tag(multiplier("LeviathanScale").limit(10.0)),
            base("ArmourAppliesToLightningDamageTaken", 25.0)
                .with_tag(multiplier("LeviathanScale").limit(10.0)),
        ],
        "gain 3 leviathan scales for each endurance charge you consume" => [],
        "you have no elemental resistances" => [
            set("FireResist", 0.0),
            set("ColdResist", 0.0),
            set("LightningResist", 0.0),
        ],
        "chaos resistance is zero" => [set("ChaosResist", 0.0)],
        "nearby enemies' chaos resistance is (%d+)" => [enemy(&set("ChaosResist", c.num(1)))],
        "your maximum resistances are (%d+)%%" => [
            set("FireResistMax", c.num(1)),
            set("ColdResistMax", c.num(1)),
            set("LightningResistMax", c.num(1)),
            set("ChaosResistMax", c.num(1)),
        ],
        "fire resistance is (%d+)%%" => [set("FireResist", c.num(1))],
        "cold resistance is (%d+)%%" => [set("ColdResist", c.num(1))],
        "lightning resistance is (%d+)%%" => [set("LightningResist", c.num(1))],
        "elemental resistances are capped by your highest maximum elemental resistance instead" => [
            flag("ElementalResistMaxIsHighestResistMax"),
        ],
        "nearby enemies have (%d+)%% increased fire and cold resistances" => [
            enemy(&inc("FireResist", c.num(1))),
            enemy(&inc("ColdResist", c.num(1))),
        ],
        "nearby enemies are blinded while physical aegis is not depleted" => [
            enemy(&flag("Condition:Blinded"))
                .with_tag(condition("PhysicalAegisDepleted").negated()),
        ],
        "armour is increased by uncapped fire resistance" => [
            flag("ArmourIncreasedByUncappedFireRes"),
        ],
        "armour is increased by overcapped fire resistance" => [
            flag("ArmourIncreasedByOvercappedFireRes"),
        ],
        "minion life is increased by t?h?e?i?r? ?overcapped fire resistance" => [
            minion(&inc("Life", 1.0).with_tag(per_stat("FireResistOverCap").div(1.0))),
        ],
        "(%d+)%% to maximum fire resistance for each (%d+)%% uncapped fire resistance" => [
            base("FireResistMax", c.num(1)).with_tag(per_stat("FireResistTotal").div(c.num(2))),
        ],
        "evasion rating is increased by uncapped cold resistance" => [
            flag("EvasionRatingIncreasedByUncappedColdRes"),
        ],
        "evasion rating is increased by uncapped lightning resistance" => [
            flag("EvasionRatingIncreasedByUncappedLightningRes"),
        ],
        "evasion rating is increased by overcapped cold resistance" => [
            flag("EvasionRatingIncreasedByOvercappedColdRes"),
        ],
        "energy shield is increased by overcapped cold resistance" => [
            flag("EnergyShieldIncreasedByOvercappedColdRes"),
        ],
        "energy shield is increased by uncapped cold resistance" => [
            flag("EnergyShieldIncreasedByUncappedColdRes"),
        ],
        "evasion rating is increased by overcapped lightning resistance" => [
            flag("EvasionRatingIncreasedByOvercappedLightningRes"),
        ],
        "elemental ailment threshold is increased by uncapped chaos resistance" => [
            flag("AilmentThresholdIncreasedByUncappedChaosRes"),
        ],
        "reflects (%d+) physical damage to melee attackers" => [],
        "ignore all movement penalties from armour" => [flag("Condition:IgnoreMovementPenalties")],
        "gain armour equal to your reserved mana" => [
            base("Armour", 1.0).with_tag(per_stat("ManaReserved").div(1.0)),
        ],
        "gain ward instead of (%d+)%% of armour and evasion rating from equipped body armour" => [
            flag("ConvertBodyArmourArmourEvasionToWard"),
            base("BodyArmourArmourEvasionToWardPercent", c.num(1)),
        ],
        "(%d+)%% increased armour per (%d+) reserved mana" => [
            inc("Armour", c.num(1)).with_tag(per_stat("ManaReserved").div(c.num(2))),
        ],
        "cannot be stunned" => [flag("StunImmune")],
        "cannot be stunned while bleeding" => [flag("StunImmune").with_tag(condition("Bleeding"))],
        "cannot be stunned when on low life" => [flag("StunImmune").with_tag(condition("LowLife"))],
        "cannot be stunned if you haven't been hit recently" => [
            flag("StunImmune").with_tag(condition("BeenHitRecently").negated()),
        ],
        "cannot be stunned if you have at least (%d+) crab barriers" => [
            flag("StunImmune").with_tag(stat_at_least("CrabBarriers", c.num(1))),
        ],
        "cannot be blinded" => [flag("Condition:CannotBeBlinded"), flag("BlindImmune")],
        "cannot be blinded while affected by precision" => [
            flag("Condition:CannotBeBlinded").with_tag(condition("AffectedByPrecision")),
            flag("BlindImmune").with_tag(condition("AffectedByPrecision")),
        ],
    }
}
