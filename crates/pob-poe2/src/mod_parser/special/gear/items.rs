//! Local modifiers of items.

use pob_core::mod_db::{KeywordFlags, ModFlags};

use crate::mod_parser::modifiers::{base, capitalize, entry, flag, inc, list, more};
use crate::mod_parser::tags::{TagFields, condition, enemy_condition, multiplier, skill_type};

special_lines! {
    pub(in crate::mod_parser) static ITEMS |c| {
        "has no spirit" => [flag("NoSpirit")],
        "has no sockets" => [flag("NoSockets")],
        "has ([%+%-]%d+) to evasion rating per player level" => [base("EvasionPerLevel", c.num(1))],
        "has ([%+%-]%d+) to maximum energy shield per player level" => [
            base("EnergyShieldPerLevel", c.num(1)),
        ],
        "has ([%+%-]%d+) to maximum runic ward per player level" => [
            base("WardPerLevel", c.num(1)),
        ],
        "has ([%+%-]%d+) to evasion rating per 2 player levels" => [
            base("EvasionPerLevel", c.num(1) / 2.0),
        ],
        "has ([%+%-]%d+) to maximum energy shield per 2 player levels" => [
            base("EnergyShieldPerLevel", c.num(1) / 2.0),
        ],
        "has ([%+%-]%d+) to maximum runic ward per 2 player levels" => [
            base("WardPerLevel", c.num(1) / 2.0),
        ],
        "reflects your other ring" => [],
        "reflects opposite ring" => [],
        "maximum quality is (%d+)%%" => [],
        "%+(%d+)%% to maximum quality" => [],
        "can have (%d+) additional instilled modifiers?" => [],
        "can have an additional instilled modifier" => [],
        "only soul cores can be socketed in this item" => [flag("SocketedSoulCoresOnly")],
        "only runes can be socketed in this item" => [flag("SocketedRunesOnly")],
        "this item gains bonuses from socketed items as though it was a? ?(.+)" => [],
        "this item gains bonuses from socketed soul cores as though it was also a? ?(.+)" => [],
        "has (%d+) sockets?" => [base("SocketCount", c.num(1))],
        "has (%d+) augment sockets?" => [base("SocketCount", c.num(1))],
        "no physical damage" => [
            list("WeaponData", entry(&[("key", "PhysicalMin".into())])),
            list("WeaponData", entry(&[("key", "PhysicalMax".into())])),
            list("WeaponData", entry(&[("key", "PhysicalDPS".into())])),
        ],
        "cannot load or fire ammunition" => [
            list("WeaponData", entry(&[("key", "cannotUseGemTag".into()), ("value", "ammunition".into())])),
        ],
        "has (%d+)%% increased elemental damage" => [inc("LocalElementalDamage", c.num(1))],
        "all attacks with this weapon are critical hits" => [
            list("WeaponData", entry(&[("key", "CritChance".into()), ("value", 100.0.into())])),
        ],
        "this weapon's critical hit chance is (%d+)%%" => [
            list("WeaponData", entry(&[("key", "CritChance".into()), ("value", c.num(1).into())])),
        ],
        "counts as dual wielding" => [
            list("WeaponData", entry(&[("key", "countsAsDualWielding".into()), ("value", true.into())])),
        ],
        "counts as all one handed melee weapon types" => [
            list("WeaponData", entry(&[("key", "countsAsAll1H".into()), ("value", true.into())])),
        ],
        "no block chance" => [
            list("ArmourData", entry(&[("key", "BlockChance".into()), ("value", 0.0.into())])),
        ],
        "no chance to block" => [
            list("ArmourData", entry(&[("key", "BlockChance".into()), ("value", 0.0.into())])),
        ],
        "has no energy shield" => [
            list("ArmourData", entry(&[("key", "EnergyShield".into()), ("value", 0.0.into())])),
        ],
        "hits can't be evaded" => [flag("CannotBeEvaded").with_tag(condition("{Hand}Attack"))],
        "always hits" => [flag("CannotBeEvaded").with_tag(condition("{Hand}Attack"))],
        "causes bleeding on hit" => [
            base("BleedChance", 100.0).with_tag(condition("{Hand}Attack")),
        ],
        "dazes on hit" => [base("DazeChance", 100.0).with_tag(condition("{Hand}Attack"))],
        "poisonous hit" => [base("PoisonChance", 100.0).with_tag(condition("{Hand}Attack"))],
        "attacks with this weapon deal double damage" => [
            base("DoubleDamageChance", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "hits with this weapon gain (%d+)%% of physical damage as extra cold or lightning damage" => [
            base("PhysicalDamageGainAsColdOrLightning", c.num(1) / 2.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("DualWielding"))
                .with_tag(skill_type("Attack")),
            base("PhysicalDamageGainAsColdOrLightning", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("DualWielding").negated())
                .with_tag(skill_type("Attack")),
        ],
        "hits with this weapon shock enemies as though dealing (%d+)%% more damage" => [
            more("ShockAsThoughDealing", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "hits with this weapon freeze enemies as though dealing (%d+)%% more damage" => [
            more("FreezeAsThoughDealing", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "hits with this weapon penetrate infinite (%a+) resistance of (%a+) monsters" => [
            base(&format!("{}Penetration", capitalize(c.text(1))), f64::INFINITY)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack"))
                .with_tag(enemy_condition(&capitalize(c.text(2)))),
        ],
        "ignites inflicted with this weapon deal (%d+)%% more damage" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::IGNITE)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "hits with this weapon always ignite, freeze, and shock" => [
            base("EnemyIgniteChance", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
            base("EnemyFreezeChance", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
            base("EnemyShockChance", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "hits with this weapon always ignite targets that are on full life" => [
            base("EnemyIgniteChance", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack"))
                .with_tag(enemy_condition("FullLife")),
        ],
        "attacks with this weapon deal double damage to chilled enemies" => [
            base("DoubleDamageChance", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack"))
                .with_tag(enemy_condition("Chilled")),
        ],
        "life leech from hits with this weapon applies instantly" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("{Hand}Attack")),
        ],
        "life leech from hits with this weapon is instant" => [
            base("InstantLifeLeech", 100.0).with_tag(condition("{Hand}Attack")),
        ],
        "mana leech from hits with this weapon is instant" => [
            base("InstantManaLeech", 100.0).with_tag(condition("{Hand}Attack")),
        ],
        "life leech from melee damage is instant" => [
            base("InstantLifeLeech", 100.0).with_flags(ModFlags::MELEE),
        ],
        "gain life from leech instantly from hits with this weapon" => [
            base("InstantLifeLeech", 100.0)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "(%d+)%% of leech from hits with this weapon is instant per enemy power" => [
            base("InstantLifeLeech", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack"))
                .with_tag(multiplier("EnemyPower")),
        ],
        "life and mana flasks can be equipped in either slot" => [flag("LifeManaFlaskAnySlot")],
        "instant recovery" => [base("FlaskInstantRecovery", 100.0)],
        "life recovery from flasks is instant" => [base("LifeFlaskInstantRecovery", 100.0)],
        "life flasks used while on low life apply recovery instantly" => [
            base("LifeFlaskInstantRecovery", 100.0).with_tag(condition("LowLife")),
        ],
        "mana flasks used while on low mana apply recovery instantly" => [
            base("ManaFlaskInstantRecovery", 100.0).with_tag(condition("LowMana")),
        ],
        "(%d+)%% of recovery applied instantly" => [base("FlaskInstantRecovery", c.num(1))],
        "(%d+)%% of flask recovery applied instantly" => [base("FlaskInstantRecovery", c.num(1))],
        "has no attribute requirements" => [flag("NoAttributeRequirements")],
    }
}
