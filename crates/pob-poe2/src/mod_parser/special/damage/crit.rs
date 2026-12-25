//! Critical hits.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{base, enemy, flag, inc, minion, more, set};
use crate::mod_parser::special::captured::invert_resistances_of;
use crate::mod_parser::tags::{
    TagFields, condition, enemy_condition, global_effect, multiplier, skill_type,
    stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static CRIT |c| {
        "your critical hit chance is lucky" => [flag("CritChanceLucky")],
        "your critical hit chance is lucky while on low life" => [
            flag("CritChanceLucky").with_tag(condition("LowLife")),
        ],
        "your critical hit chance is lucky while focus?sed" => [
            flag("CritChanceLucky").with_tag(condition("Focused")),
        ],
        "your critical hits do not deal extra damage" => [flag("NoCritMultiplier")],
        "critical hits do not deal extra damage" => [flag("NoCritMultiplier")],
        "you have no critical damage bonus" => [flag("NoCritMultiplier")],
        "hits with this weapon have no critical damage bonus" => [
            flag("NoCritMultiplier").with_tag(condition("{Hand}Attack")),
        ],
        "minion critical hits do not deal extra damage" => [minion(&flag("NoCritMultiplier"))],
        "lightning damage with non%-critical hits is lucky" => [flag("LightningNoCritLucky")],
        "your damage with critical hits is lucky" => [flag("CritLucky")],
        "forks critical hits" => [flag("BifurcateCrit")],
        "bifurcates critical hits" => [flag("BifurcateCrit")],
        "enemy critical hit chance against you is unlucky" => [flag("EnemyUnluckyCrit")],
        "critical hits deal no damage" => [
            more("Damage", -100.0).with_tag(condition("CriticalStrike")),
        ],
        "critical hit chance is increased by uncapped lightning resistance" => [
            flag("CritChanceIncreasedByUncappedLightningRes"),
        ],
        "critical hit chance is increased by lightning resistance" => [
            flag("CritChanceIncreasedByLightningRes"),
        ],
        "critical hit chance is increased by overcapped lightning resistance" => [
            flag("CritChanceIncreasedByOvercappedLightningRes"),
        ],
        "barrage and frenzy have (%d+)%% increased critical hit chance per endurance charge" => [
            inc("CritChance", c.num(1))
                .with_tag(multiplier("EnduranceCharge"))
                .with_tag(ModTag::skill_name(&["Barrage", "Frenzy"])),
        ],
        "%+(%d+)%% to critical damage bonus per power charge" => [
            inc("CritMultiplier", c.num(1)).with_tag(multiplier("PowerCharge")),
        ],
        "non%-critical hits deal (%d+)%% damage" => [
            more("Damage", -100.0 + c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("CriticalStrike").negated()),
        ],
        "non%-critical hits deal no damage" => [
            more("Damage", -100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("CriticalStrike").negated()),
        ],
        "non%-critical hits deal (%d+)%% less damage" => [
            more("Damage", -c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("CriticalStrike").negated()),
        ],
        "spell skills always deal critical hits on final repeat" => [
            flag("SpellSkillsAlwaysDealCriticalStrikesOnFinalRepeat").with_flags(ModFlags::SPELL),
        ],
        "spell skills cannot deal critical hits except on final repeat" => [
            flag("SpellSkillsCannotDealCriticalStrikesExceptOnFinalRepeat")
                .with_flags(ModFlags::SPELL),
            flag("").with_tag(condition("alwaysFinalRepeat")),
        ],
        "critical hits penetrate (%d+)%% of enemy elemental resistances while affected by zealotry" => [
            base("ElementalPenetration", c.num(1))
                .with_tag(condition("CriticalStrike"))
                .with_tag(condition("AffectedByZealotry")),
        ],
        "attack critical hits ignore enemy monster elemental resistances" => [
            flag("IgnoreElementalResistances")
                .with_tag(condition("CriticalStrike"))
                .with_tag(skill_type("Attack")),
        ],
        "critical hits ignore enemy monster lightning resistance" => [
            flag("IgnoreLightningResistance").with_tag(condition("CriticalStrike")),
        ],
        "treats enemy monster elemental resistance values as inverted" => [
            base("HitsInvertEleResChance", 100.0).with_tag(condition("{Hand}Attack")),
        ],
        "hits treat (%a+) enemy monster elemental resistance values as inverted" => {
            invert_resistances_of(c.text(1))
        },
        "([%+%-]%d+)%% to critical damage bonus if you've shattered an enemy recently" => [
            base("CritMultiplier", c.num(1)).with_tag(condition("ShatteredEnemyRecently")),
        ],
        "(%d+)%% chance to gain a flask charge when you deal a critical hit" => [
            base("FlaskChargeOnCritChance", c.num(1)),
        ],
        "gain a flask charge when you deal a critical hit" => [
            base("FlaskChargeOnCritChance", 100.0),
        ],
        "gain a flask charge when you deal a critical hit while affected by precision" => [
            base("FlaskChargeOnCritChance", 100.0).with_tag(condition("AffectedByPrecision")),
        ],
        "gain a flask charge when you deal a critical hit while at maximum frenzy charges" => [
            base("FlaskChargeOnCritChance", 100.0)
                .with_tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
        ],
        "enemies poisoned by you cannot deal critical hits" => [
            enemy(&flag("NeverCrit").with_tag(condition("Poisoned"))),
            enemy(&flag("Condition:NeverCrit").with_tag(condition("Poisoned"))),
        ],
        "pinned enemies cannot deal critical hits" => [
            enemy(&flag("NeverCrit").with_tag(condition("Pinned"))),
            enemy(&flag("Condition:NeverCrit").with_tag(condition("Pinned"))),
        ],
        "physical spell critical hits build pin" => [
            flag("CanPin")
                .with_flags(ModFlags::SPELL)
                .with_keyword_flags(KeywordFlags::PHYSICAL)
                .with_tag(condition("CriticalStrike")),
        ],
        "enemies you mark cannot deal critical hits" => [
            enemy(&flag("NeverCrit").with_tag(condition("Marked"))),
            enemy(&flag("Condition:NeverCrit").with_tag(condition("Marked"))),
        ],
        "hits against you cannot be critical hits if you've been stunned recently" => [
            enemy(&flag("NeverCrit")).with_tag(condition("StunnedRecently")),
            enemy(&flag("Condition:NeverCrit")).with_tag(condition("StunnedRecently")),
        ],
        "nearby enemies cannot deal critical hits" => [
            enemy(&flag("NeverCrit")),
            enemy(&flag("Condition:NeverCrit")),
        ],
        "hits against you are always critical hits" => [
            enemy(&flag("AlwaysCrit")),
            enemy(&flag("Condition:AlwaysCrit")),
        ],
        "your hits are always critical hits" => [set("CritChance", 100.0)],
        "always deals critical hits against heavy stunned enemies" => [
            set("CritChance", 100.0)
                .with_tag(enemy_condition("HeavyStunned"))
                .with_tag(condition("{Hand}Attack")),
        ],
        "hits have (%d+)%% increased critical hit chance against you" => [
            inc("EnemyCritChance", c.num(1)),
        ],
        "hits have (%d+)%% reduced critical hit chance against you" => [
            inc("EnemyCritChance", -c.num(1)),
        ],
        "stuns from critical hits have (%d+)%% increased duration" => [
            inc("EnemyStunDurationOnCrit", c.num(1)),
        ],
        "break armour on critical hit with spells equal to (%d+)%% of physical damage dealt" => [
            flag("Condition:CanArmourBreak")
                .with_tag(global_effect("Buff", "ArmourBreak"))
                .with_tag(condition("NeverCrit").negated()),
        ],
    }
}
