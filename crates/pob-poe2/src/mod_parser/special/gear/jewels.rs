//! Jewels.

use pob_core::mod_db::ModTag;

use crate::mod_parser::modifiers::{
    base, capitalize, entry, flag, inc, jewel_data, list, skill_data,
};
use crate::mod_parser::tags::{enemy_condition, multiplier, on_actor};

special_lines! {
    pub(in crate::mod_parser) static JEWELS |c| {
        "non%-keystone passive skills in medium radius of allocated keystone passive skills can be allocated without being connected to your tree" => [
            list("AllocateFromNodeRadius", entry(&[
                ("from", "Keystone".into()),
                ("radiusIndex", 2.0.into()),
                ("to", entry(&[("Normal", true.into()), ("Notable", true.into())])),
            ])),
        ],
        "passives in radius of ([%a%s']+) can be allocated without being connected to your tree" => [
            jewel_data("fromNothingKeystone", c.text(1).into()),
            list("FromNothingKeystones", entry(&[("key", c.text(1).into()), ("value", true.into())])),
        ],
        "passives in radius can be allocated without being connected to your tree" => [
            jewel_data("intuitiveLeapLike", true.into()),
        ],
        "affects passives in small ring" => [jewel_data("radiusIndex", 6.0.into())],
        "affects passives in medium ring" => [jewel_data("radiusIndex", 8.0.into())],
        "affects passives in large ring" => [jewel_data("radiusIndex", 10.0.into())],
        "affects passives in very large ring" => [jewel_data("radiusIndex", 11.0.into())],
        "affects passives in massive ring" => [jewel_data("radiusIndex", 12.0.into())],
        "only affects passives in very small ring" => [jewel_data("radiusIndex", 5.0.into())],
        "only affects passives in small ring" => [jewel_data("radiusIndex", 6.0.into())],
        "only affects passives in medium%-small ring" => [jewel_data("radiusIndex", 7.0.into())],
        "only affects passives in medium ring" => [jewel_data("radiusIndex", 8.0.into())],
        "only affects passives in medium%-large ring" => [jewel_data("radiusIndex", 9.0.into())],
        "only affects passives in large ring" => [jewel_data("radiusIndex", 10.0.into())],
        "only affects passives in very large ring" => [jewel_data("radiusIndex", 11.0.into())],
        "only affects passives in massive ring" => [jewel_data("radiusIndex", 12.0.into())],
        "upgrades radius to medium" => [jewel_data("timeLostJewelRadiusOverride", 2.0.into())],
        "upgrades radius to large" => [jewel_data("timeLostJewelRadiusOverride", 3.0.into())],
        "upgrades radius to very large" => [jewel_data("timeLostJewelRadiusOverride", 4.0.into())],
        "non%-unique time%-lost jewels have (%d+)%% increased radius" => [
            inc("NonUniqueTimeLostJewelRadius", c.num(1)),
        ],
        "primordial" => [base("Multiplier:PrimordialItem", 1.0)],
        "spectres have a base duration of (%d+) seconds" => [
            skill_data("duration", 6.0.into()).with_tag(ModTag::skill_name(&["Raise Spectre"])),
        ],
        "flasks applied to you have (%d+)%% increased effect" => [
            inc("FlaskEffect", c.num(1)).with_tag(on_actor("player")),
        ],
        "flasks applied to you have (%d+)%% increased effect per level" => [
            inc("FlaskEffect", c.num(1))
                .with_tag(on_actor("player"))
                .with_tag(multiplier("Level")),
        ],
        "while a unique enemy is in your presence, flasks applied to you have (%d+)%% increased effect" => [
            inc("FlaskEffect", c.num(1))
                .with_tag(enemy_condition("RareOrUnique"))
                .with_tag(on_actor("player")),
        ],
        "while a pinnacle atlas boss is in your presence, flasks applied to you have (%d+)%% increased effect" => [
            inc("FlaskEffect", c.num(1))
                .with_tag(enemy_condition("PinnacleBoss"))
                .with_tag(on_actor("player")),
        ],
        "magic utility flasks applied to you have (%d+)%% increased effect" => [
            inc("MagicUtilityFlaskEffect", c.num(1)).with_tag(on_actor("player")),
        ],
        "flasks applied to you have (%d+)%% reduced effect" => [
            inc("FlaskEffect", -c.num(1)).with_tag(on_actor("player")),
        ],
        "remnants have (%d+)%% increased effect" => [inc("RemnantEffect", c.num(1))],
        "remnants you create have (%d+)%% increased effect" => [inc("RemnantEffect", c.num(1))],
        "(%d+)%% increased charm cooldown recovery rate" => [
            inc("CharmCooldownRecovery", c.num(1)),
        ],
        "adds (%d+) passive skills" => [jewel_data("clusterJewelNodeCount", c.num(1).into())],
        "1 added passive skill is a jewel socket" => [
            jewel_data("clusterJewelSocketCount", 1.0.into()),
        ],
        "(%d+) added passive skills are jewel sockets" => [
            jewel_data("clusterJewelSocketCount", c.num(1).into()),
        ],
        "adds (%d+) jewel socket passive skills" => [
            jewel_data("clusterJewelSocketCountOverride", c.num(1).into()),
        ],
        "adds (%d+) small passive skills? which grants? nothing" => [
            jewel_data("clusterJewelNothingnessCount", c.num(1).into()),
        ],
        "you can only socket (%a+) jewels in this item" => [
            flag("JewelSocketRestriction"),
            flag(&format!("CanSocketJewelBase{}", capitalize(c.text(1)))),
        ],
        "added small passive skills grant nothing" => [
            jewel_data("clusterJewelSmallsAreNothingness", true.into()),
        ],
        "added small passive skills have (%d+)%% increased effect" => [
            jewel_data("clusterJewelIncEffect", c.num(1).into()),
        ],
        "this jewel's socket has (%d+)%% increased effect per allocated passive skill between it and your class' starting location" => [
            jewel_data("jewelIncEffectFromClassStart", c.num(1).into()),
        ],
        "(%d+)%% increased effect of jewel socket passive skills containing corrupted (m?r?ag?r?i?e?c?) jewels, if not from cluster jewels" => [
            jewel_data(&format!("corrupted{}JewelIncEffect", capitalize(c.text(2))), c.num(1).into()),
        ],
        "(%d+)%% increased effect of jewel socket passive skills containing corrupted (m?r?ag?r?i?e?c?) jewels" => [
            jewel_data(&format!("corrupted{}JewelIncEffect", capitalize(c.text(2))), c.num(1).into()),
        ],
        "legacy of (%w+)" => [
            base(&format!("LegacyOf{}", capitalize(c.text(1))), 1.0),
            flag("MagebloodEquipped"),
        ],
        "all mage's legacies have (%d+)%% increased effect per duplicate mage's legacy you have" => [
            inc("MagesLegacyEffect", c.num(1)),
        ],
    }
}
