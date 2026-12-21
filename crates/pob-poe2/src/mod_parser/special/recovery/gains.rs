//! Life, mana, and energy shield that hits, kills, and blocks grant.

use pob_core::mod_db::ModFlags;

use crate::mod_parser::modifiers::{base, flag, list, minion};
use crate::mod_parser::tags::{
    TagFields, at_least, condition, enemy_condition, multiplier, percent_stat, stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static GAINS |c| {
        "cannot leech life" => [flag("CannotLeechLife")],
        "cannot leech mana" => [flag("CannotLeechMana")],
        "cannot leech when on low life" => [
            flag("CannotLeechLife").with_tag(condition("LowLife")),
            flag("CannotLeechMana").with_tag(condition("LowLife")),
        ],
        "cannot leech life from critical hits" => [
            flag("CannotLeechLife").with_tag(condition("CriticalStrike")),
        ],
        "leech applies instantly on critical hit" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("CriticalStrike")),
            base("InstantManaLeech", 100.0).with_tag(condition("CriticalStrike")),
            base("InstantEnergyShieldLeech", 100.0).with_tag(condition("CriticalStrike")),
        ],
        "leech from critical hits is instant" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("CriticalStrike")),
            base("InstantManaLeech", 100.0).with_tag(condition("CriticalStrike")),
            base("InstantEnergyShieldLeech", 100.0).with_tag(condition("CriticalStrike")),
        ],
        "gain life and mana from leech instantly on critical hit" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("CriticalStrike")),
            base("InstantManaLeech", 100.0).with_tag(condition("CriticalStrike")),
            base("InstantEnergyShieldLeech", 100.0).with_tag(condition("CriticalStrike")),
        ],
        "leech applies instantly during f?l?a?s?k? ?effect" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("UsingFlask")),
            base("InstantManaLeech", 100.0).with_tag(condition("UsingFlask")),
            base("InstantEnergyShieldLeech", 100.0).with_tag(condition("UsingFlask")),
        ],
        "gain life and mana from leech instantly during f?l?a?s?k? ?effect" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("UsingFlask")),
            base("InstantManaLeech", 100.0).with_tag(condition("UsingFlask")),
        ],
        "life and mana leech are instant during f?l?a?s?k? ?effect" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("UsingFlask")),
            base("InstantManaLeech", 100.0).with_tag(condition("UsingFlask")),
        ],
        "life and mana leech from critical hits are instant" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("CriticalStrike")),
            base("InstantManaLeech", 100.0).with_tag(condition("CriticalStrike")),
        ],
        "with 5 corrupted items equipped: life leech recovers based on your chaos damage instead" => [
            flag("LifeLeechBasedOnChaosDamage").with_tag(at_least("CorruptedItem", 5.0)),
            flag("Condition:NoLifeLeechFromPhysicalDamage")
                .with_tag(at_least("CorruptedItem", 5.0)),
        ],
        "you have vaal pact if you've dealt a critical hit recently" => [
            list("Keystone", "Vaal Pact".into()).with_tag(condition("CritRecently")),
        ],
        "you have vaal pact while at maximum endurance charges" => [
            list("Keystone", "Vaal Pact".into())
                .with_tag(stat_at_least_stat("EnduranceCharges", "EnduranceChargesMax")),
        ],
        "you have vaal pact while focus?sed" => [
            list("Keystone", "Vaal Pact".into()).with_tag(condition("Focused")),
        ],
        "gain (%d+) energy shield for each enemy you hit which is affected by a spider's web" => [
            base("EnergyShieldOnHit", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(at_least("Spider's WebStack", 1.0).actor("enemy")),
        ],
        "(%d+)%% chance to gain (%d+) life on hit with attacks" => [
            base("LifeOnHit", c.num(2) * c.num(1) / 100.0)
                .with_flags(ModFlags::ATTACK | ModFlags::HIT)
                .with_tag(condition("AverageResourceGain")),
            base("LifeOnHit", c.num(2))
                .with_flags(ModFlags::ATTACK | ModFlags::HIT)
                .with_tag(condition("MaxResourceGain")),
        ],
        "(%d+) life gained for each cursed enemy hit by your attacks" => [
            base("LifeOnHit", c.num(1))
                .with_flags(ModFlags::ATTACK | ModFlags::HIT)
                .with_tag(enemy_condition("Cursed")),
        ],
        "gain (%d+) life per cursed enemy hit with attacks" => [
            base("LifeOnHit", c.num(1))
                .with_flags(ModFlags::ATTACK | ModFlags::HIT)
                .with_tag(enemy_condition("Cursed")),
        ],
        "(%d+) mana gained for each cursed enemy hit by your attacks" => [
            base("ManaOnHit", c.num(1))
                .with_flags(ModFlags::ATTACK | ModFlags::HIT)
                .with_tag(enemy_condition("Cursed")),
        ],
        "gain (%d+) mana per cursed enemy hit with attacks" => [
            base("ManaOnHit", c.num(1))
                .with_flags(ModFlags::ATTACK | ModFlags::HIT)
                .with_tag(enemy_condition("Cursed")),
        ],
        "gain (%d+) life on dealing an opening blow" => [
            base("LifeOnHit", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("OpeningBlow")),
        ],
        "gain (%d+) life per blinded enemy hit with this weapon" => [
            base("LifeOnHit", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(enemy_condition("Blinded"))
                .with_tag(condition("{Hand}Attack")),
        ],
        "recover (%d+)%% of ?m?a?x?i?m?u?m? life on kill" => [
            base("LifeOnKill", 1.0).with_tag(percent_stat("Life", c.num(1))),
        ],
        "recover (%d+)%% of life on kill for each different type of mastery you have allocated" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(multiplier("AllocatedMasteryType")),
        ],
        "recover (%d+)%% of life on killing a poisoned enemy" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(at_least("PoisonStack", 1.0).actor("enemy")),
        ],
        "recover (%d+)%% of life on killing a chilled enemy" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(enemy_condition("Chilled")),
        ],
        "recover (%d+)%% of life when you kill a cursed enemy" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(enemy_condition("Cursed")),
        ],
        "recover (%d+)%% of life per withered debuff on each enemy you kill" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(multiplier("WitheredStack").actor("enemy").limit(15.0)),
        ],
        "minions recover (%d+)%% of life on killing a poisoned enemy" => [
            minion(&base("LifeOnKill", 1.0).with_tag(percent_stat("Life", c.num(1))).with_tag(at_least("PoisonStack", 1.0).actor("enemy"))),
        ],
        "recover (%d+)%% of mana when you kill a cursed enemy" => [
            base("ManaOnKill", 1.0)
                .with_tag(percent_stat("Mana", c.num(1)))
                .with_tag(enemy_condition("Cursed")),
        ],
        "recover (%d+)%% of energy shield when you kill a cursed enemy" => [
            base("EnergyShieldOnKill", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(enemy_condition("Cursed")),
        ],
        "recover (%d+)%% of life on kill if you've spent life recently" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(at_least("LifeSpentRecently", 1.0)),
        ],
        "recover (%d+)%% of ?m?a?x?i?m?u?m? life on kill if you[' ]h?a?ve used a life flask in the past %d+ seconds?" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(condition("UsingLifeFlask")),
        ],
        "(%d+)%% chance to recover all life when you kill an enemy" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(condition("AverageResourceGain")),
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", 100.0))
                .with_tag(condition("MaxResourceGain")),
        ],
        "lose (%d+)%% of ?m?a?x?i?m?u?m? life on kill" => [
            base("LifeOnKill", -1.0).with_tag(percent_stat("Life", c.num(1))),
        ],
        "%+(%d+) life gained on killing ignited enemies" => [
            base("LifeOnKill", c.num(1)).with_tag(enemy_condition("Ignited")),
        ],
        "gain (%d+) life per ignited enemy killed" => [
            base("LifeOnKill", c.num(1)).with_tag(enemy_condition("Ignited")),
        ],
        "recover (%d+)%% of ?m?a?x?i?m?u?m? mana on kill" => [
            base("ManaOnKill", 1.0).with_tag(percent_stat("Mana", c.num(1))),
        ],
        "recover (%d+)%% of mana on kill for each different type of mastery you have allocated" => [
            base("ManaOnKill", 1.0)
                .with_tag(percent_stat("Mana", c.num(1)))
                .with_tag(multiplier("AllocatedMasteryType")),
        ],
        "lose (%d+)%% of ?m?a?x?i?m?u?m? mana on kill" => [
            base("ManaOnKill", -1.0).with_tag(percent_stat("Mana", c.num(1))),
        ],
        "%+(%d+) mana gained on killing a frozen enemy" => [
            base("ManaOnKill", c.num(1)).with_tag(enemy_condition("Frozen")),
        ],
        "recover (%d+)%% of ?m?a?x?i?m?u?m? energy shield on kill" => [
            base("EnergyShieldOnKill", 1.0).with_tag(percent_stat("EnergyShield", c.num(1))),
        ],
        "recover (%d+)%% of energy shield on kill for each different type of mastery you have allocated" => [
            base("EnergyShieldOnKill", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(multiplier("AllocatedMasteryType")),
        ],
        "lose (%d+)%% of ?m?a?x?i?m?u?m? energy shield on kill" => [
            base("EnergyShieldOnKill", -1.0).with_tag(percent_stat("EnergyShield", c.num(1))),
        ],
        "%+(%d+) energy shield gained on killing a shocked enemy" => [
            base("EnergyShieldOnKill", c.num(1)).with_tag(enemy_condition("Shocked")),
        ],
        "%+(%d+) energy shield gained on kill per level" => [
            base("EnergyShieldOnKill", c.num(1)).with_tag(multiplier("Level")),
        ],
    }
}
