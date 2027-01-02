//! Item text without a modifier, and modifiers that upstream only shows.

use pob_core::mod_db::{ModTag, ModValue};

use crate::mod_parser::modifiers::{allies_aura, base, flag, list, pascal_case};
use crate::mod_parser::tags::{TagFields, condition, enemy_condition, per_stat, stat_at_least};

special_lines! {
    pub(in crate::mod_parser) static ITEM_TEXT |c| {
        "passives in radius are conquered by the (%D+)" => [],
        "one conquered notable passive skill becomes (.+)" => [
            list("ConqueredNotableOverride", ModValue::Text(c.text(1).to_owned())),
        ],
        "historic" => [],
        "extra gore" => [],
        "prefixes:" => [],
        "suffixes:" => [],
        "while your passive skill tree connects to a class' starting location, you gain:" => [],
        "manifeste?d? dancing dervishe?s? disables both weapon slots" => [],
        "manifeste?d? dancing dervishe?s? dies? when rampage ends" => [],
        "survival" => [],
        "you can have two different banners at the same time" => [],
        "[%+%-](%d+) prefix modifiers? allowed" => [],
        "[%+%-](%d+) suffix modifiers? allowed" => [],
        "can have a second enchantment modifier" => [],
        "can have (%d+) additional enchantment modifiers" => [],
        "this item can be anointed by cassia" => [],
        "implicit modifiers cannot be changed" => [],
        "can roll ring modifiers" => [],
        "catalysts can be applied to this item" => [],
        "all sockets are white" => [],
        "[%+%-](%d+) to any attribute" => [],
        "every (%d+) seconds, regenerate (%d+)%% of life over one second" => [
            base("LifeRegenPercent", c.num(2)).with_tag(condition("LifeRegenBurstFull")),
            base("LifeRegenPercent", c.num(2) / c.num(1)).with_tag(condition("LifeRegenBurstAvg")),
        ],
        "take no extra damage from critical hits" => [
            base("ReduceCritExtraDamage", 100.0).with_tag(ModTag::Unscalable),
        ],
        "take no extra damage from critical hits if you've cast (.-) in the past (%d+) seconds" => [
            base("ReduceCritExtraDamage", 100.0)
                .with_tag(ModTag::Unscalable)
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(1))))),
        ],
        "take no extra damage from critical hits if you have a magic ring in left slot" => [
            base("ReduceCritExtraDamage", 100.0)
                .with_tag(ModTag::Unscalable)
                .with_tag(condition("MagicItemInRing 1")),
        ],
        "you take (%d+)%% reduced extra damage from critical hits while affected by determination" => [
            base("ReduceCritExtraDamage", c.num(1)).with_tag(condition("AffectedByDetermination")),
        ],
        "you take (%d+)%% reduced extra damage from critical hits" => [
            base("ReduceCritExtraDamage", c.num(1)),
        ],
        "you take (%d+)%% increased extra damage from critical hits" => [
            base("ReduceCritExtraDamage", -c.num(1)),
        ],
        "you take (%d+)%% reduced extra damage from critical hits while you have no power charges" => [
            base("ReduceCritExtraDamage", c.num(1))
                .with_tag(stat_at_least("PowerCharges", 0.0).upper()),
        ],
        "you take (%d+)%% reduced extra damage from critical hits by poisoned enemies" => [
            base("ReduceCritExtraDamage", c.num(1)).with_tag(enemy_condition("Poisoned")),
        ],
        "you take (%d+)%% reduced extra damage from critical hits by cursed enemies" => [
            base("ReduceCritExtraDamage", c.num(1)).with_tag(enemy_condition("Cursed")),
        ],
        "nearby allies have (%d+)%% chance to block attack damage per (%d+) strength you have" => [
            allies_aura(&base("BlockChance", c.num(1))).with_tag(per_stat("Str").div(c.num(2))),
        ],
        "you can socket an additional copy of each lineage support gem, in different skills" => [
            base("MaxLineageCount", 1.0),
        ],
        "you can socket (%d+) additional copies of each lineage support gem, in different skills" => [
            base("MaxLineageCount", c.num(1)),
        ],
        "convert ([%d%.]+)%% of maximum life to twice as much armour per ([%d%.]+)%% chaos resistance above 0%%" => [
            base("LifeConvertToArmour", c.num(1)).with_tag(per_stat("ChaosResist").div(c.num(2))),
            base("LifeGainAsArmour", c.num(1)).with_tag(per_stat("ChaosResist").div(c.num(2))),
        ],
        "grants wildwood empowerment bonuses based on your charms" => [
            flag("WildwoodEmpowermentsFromCharms"),
        ],
        "%d+%% [ir][ne][cd][ru][ec][ae][sd]e?d? ?[%a%s]* modifier magnitudes" => [],
        "%d+%% [ir][ne][cd][ru][ec][ae][sd]e?d? effect of [sp][ur][fe]fixes" => [],
        "[%a%s]* modifier magnitudes are doubled" => [],
        "can be modified while corrupted" => [],
        "can tattoo runes onto your body, gaining" => [flag("SocketRunesOnCharacter")],
        "additional rune%-only sockets:" => [],
        "(%d+) helmet sockets?" => [],
        "(%d+) body armour sockets?" => [],
        "(%d+) gloves sockets?" => [],
        "(%d+) boots sockets?" => [],
        "raven%-touched" => [],
    }
}
