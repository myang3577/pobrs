//! Rules of leech.

use pob_core::mod_db::{KeywordFlags, ModFlags};

use crate::mod_parser::modifiers::{base, capitalize, flag, minion};
use crate::mod_parser::special::captured::{leech_based_on, leech_based_only_on};
use crate::mod_parser::tags::{condition, enemy_condition};

special_lines! {
    pub(in crate::mod_parser) static LEECH_RULES |c| {
        "life leech is instant" => [base("InstantLifeLeech", 100.0)],
        "mana leech is instant" => [base("InstantManaLeech", 100.0)],
        "mana leech effects also recover energy shield" => [flag("ManaLeechRecoversEnergyShield")],
        "leech ([%d%.]+)%% of (%a+) damage as mana" => [
            base(&format!("{}DamageManaLeech", capitalize(c.text(2))), c.num(1)),
        ],
        "leech ([%d%.]+)%% of (%a+) damage as life" => [
            base(&format!("{}DamageLifeLeech", capitalize(c.text(2))), c.num(1)),
        ],
        "leech ([%d%.]+)%% of (%a+) damage as energy shield" => [
            base(&format!("{}DamageEnergyShieldLeech", capitalize(c.text(2))), c.num(1)),
        ],
        "leeches ([%d%.]+)%% of (%a+) damage as mana" => [
            base(&format!("{}DamageManaLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK),
        ],
        "leeches ([%d%.]+)%% of (%a+) damage as life" => [
            base(&format!("{}DamageLifeLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK),
        ],
        "leeches ([%d%.]+)%% of (%a+) damage as energy shield" => [
            base(&format!("{}DamageEnergyShieldLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK),
        ],
        "leeche?s? ([%d%.]+)%% of (%a+) attack damage as mana" => [
            base(&format!("{}DamageManaLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK),
        ],
        "leeche?s? ([%d%.]+)%% of (%a+) attack damage as life" => [
            base(&format!("{}DamageLifeLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK),
        ],
        "minions leech ([%d%.]+)%% of (%a+) attack damage as life" => [
            minion(
                &base(&format!("{}DamageLifeLeech", capitalize(c.text(2))), c.num(1))
                    .with_flags(ModFlags::ATTACK),
            ),
        ],
        "leech ([%d%.]+)%% of (%a+) attack damage as life against ignited enemies" => [
            base(&format!("{}DamageLifeLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(enemy_condition("Ignited")),
        ],
        "opening blows leech ([%d%.]+)%% of (%a+) attack damage as life" => [
            base(&format!("{}DamageLifeLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_keyword_flags(KeywordFlags::HIT)
                .with_tag(condition("OpeningBlow")),
        ],
        "leeche?s? ([%d%.]+)%% of (%a+) attack damage as energy shield" => [
            base(&format!("{}DamageEnergyShieldLeech", capitalize(c.text(2))), c.num(1))
                .with_flags(ModFlags::ATTACK),
        ],
        "(%a+%s?%a*) leech recovers based on y?o?u?r? ?(%a+) damage as well as physical damage" => {
            leech_based_on(c)
        },
        "(%a+%s?%a*) leech recovers based on y?o?u?r? ?(%a+) damage instead of physical damage" => {
            leech_based_only_on(c)
        },
        "leech recovers based on y?o?u?r? ?(%a+) damage as well as physical damage" => [
            flag(&format!("LifeLeechBasedOn{}Damage", capitalize(c.text(1)))),
            flag(&format!("ManaLeechBasedOn{}Damage", capitalize(c.text(1)))),
            flag(&format!("EnergyShieldLeechBasedOn{}Damage", capitalize(c.text(1)))),
        ],
        "leech recovers based on y?o?u?r? ?(%a+) damage instead of physical damage" => [
            flag(&format!("LifeLeechBasedOn{}Damage", capitalize(c.text(1)))),
            flag("Condition:NoLifeLeechFromPhysicalDamage"),
            flag(&format!("ManaLeechBasedOn{}Damage", capitalize(c.text(1)))),
            flag("Condition:NoManaLeechFromPhysicalDamage"),
            flag(&format!("EnergyShieldLeechBasedOn{}Damage", capitalize(c.text(1)))),
            flag("Condition:NoEnergyShieldLeechFromPhysicalDamage"),
        ],
    }
}
