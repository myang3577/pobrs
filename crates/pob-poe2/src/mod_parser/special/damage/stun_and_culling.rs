//! Knockback, culling strike, and Intimidate.

use pob_core::mod_db::{ModFlags, ModTag};

use crate::mod_parser::modifiers::{allies_aura, base, enemy, flag, more, pascal_case};
use crate::mod_parser::tags::{
    at_least, condition, enemy_condition, skill_type, stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static STUN_AND_CULLING |c| {
        "cannot knock enemies back" => [flag("CannotKnockback")],
        "knocks enemies back on hit" => [flag("Knockback")],
        "knocks back enemies if you get a critical hit with a q?u?a?r?t?e?r?staff" => [
            base("EnemyKnockbackChance", 100.0)
                .with_flags(ModFlags::QUARTERSTAFF)
                .with_tag(condition("CriticalStrike")),
        ],
        "knocks back enemies if you get a critical hit with a bow" => [
            base("EnemyKnockbackChance", 100.0)
                .with_flags(ModFlags::BOW)
                .with_tag(condition("CriticalStrike")),
        ],
        "bow knockback at close range" => [
            base("EnemyKnockbackChance", 100.0)
                .with_flags(ModFlags::BOW)
                .with_tag(condition("AtCloseRange")),
        ],
        "adds knockback during f?l?a?s?k? ?effect" => [
            base("EnemyKnockbackChance", 100.0).with_tag(condition("UsingFlask")),
        ],
        "adds knockback to melee attacks during f?l?a?s?k? ?effect" => [
            base("EnemyKnockbackChance", 100.0)
                .with_flags(ModFlags::MELEE)
                .with_tag(condition("UsingFlask")),
        ],
        "knockback direction is reversed" => [more("EnemyKnockbackDistance", -200.0)],
        "culling strike" => [flag("CanCull").with_tag(ModTag::Unscalable)],
        "culling strike with melee weapons" => [
            flag("CanCull").with_flags(ModFlags::POE2_WEAPON_MELEE).with_tag(ModTag::Unscalable),
        ],
        "melee weapon attacks have culling strike" => [
            flag("CanCull")
                .with_flags(ModFlags::ATTACK | ModFlags::POE2_WEAPON_MELEE)
                .with_tag(ModTag::Unscalable),
        ],
        "culling strike during f?l?a?s?k? ?effect" => [
            flag("CanCull").with_tag(condition("UsingFlask")).with_tag(ModTag::Unscalable),
        ],
        "hits with this weapon have culling strike against bleeding enemies" => [
            flag("CanCull").with_tag(enemy_condition("Bleeding")),
        ],
        "you have culling strike against cursed enemies" => [
            flag("CanCull").with_tag(enemy_condition("Cursed")),
        ],
        "critical hits have culling strike" => [flag("CritCanCull")],
        "critical strikes have culling strike" => [
            flag("CritCanCull").with_tag(skill_type("Strike")),
        ],
        "your critical hits have culling strike" => [flag("CritCanCull")],
        "your spells have culling strike" => [flag("CanCull").with_flags(ModFlags::SPELL)],
        "bow attacks have culling strike" => [
            flag("CanCull").with_flags(ModFlags::ATTACK | ModFlags::BOW),
        ],
        "culling strike against burning enemies" => [
            flag("CanCull").with_tag(enemy_condition("Burning")),
        ],
        "culling strike against frozen enemies" => [
            flag("CanCull").with_tag(enemy_condition("Frozen")),
        ],
        "culling strike against enemies you mark" => [
            flag("CanCull").with_tag(enemy_condition("Marked")),
        ],
        "nearby allies have culling strike" => [allies_aura(&flag("CanCull"))],
        "hits that stun enemies have culling strike" => [
            flag("CanCull").with_tag(condition("AlwaysStunning")),
        ],
        "hits that heavy stun enemies have culling strike" => [
            flag("CanCull").with_tag(condition("AlwaysHeavyStunning")),
        ],
        "permanently intimidate enemies on block" => [
            enemy(&flag("Condition:Intimidated")).with_tag(condition("BlockedRecently")),
        ],
        "with a murderous eye jewel socketed, intimidate enemies for (%d) seconds on hit with attacks" => [
            enemy(&flag("Condition:Intimidated"))
                .with_tag(condition("HaveMurderousEyeJewelIn{SlotName}")),
        ],
        "enemies taunted by your warcries are intimidated" => [
            enemy(&flag("Condition:Intimidated").with_tag(condition("Taunted")))
                .with_tag(condition("UsedWarcryRecently")),
        ],
        "intimidate enemies for (%d+) seconds on block while holding a shield" => [
            enemy(&flag("Condition:Intimidated"))
                .with_tag(condition("BlockedRecently"))
                .with_tag(condition("UsingShield")),
        ],
        "intimidate enemies on hit if you've cast (.-) in the past (%d+) seconds" => [
            enemy(&flag("Condition:Intimidated"))
                .with_flags(ModFlags::HIT)
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(1))))),
        ],
        "intimidate enemies for (%d+) seconds on hit with attacks while at maximum endurance charges" => [
            enemy(&flag("Condition:Intimidated"))
                .with_tag(stat_at_least_stat("EnduranceCharges", "EnduranceChargesMax"))
                .with_tag(condition("HitRecently")),
        ],
        "nearby enemies are intimidated while you have rage" => [
            enemy(&flag("Condition:Intimidated")).with_tag(at_least("RageStack", 1.0)),
        ],
    }
}
