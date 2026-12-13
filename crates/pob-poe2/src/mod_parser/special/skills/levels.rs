//! Skill levels, skill limits, and energy.

use pob_core::mod_db::{KeywordFlags, Mod, ModTag};

use crate::mod_parser::modifiers::{base, capitalize, entry, flag, inc, list, more};
use crate::mod_parser::special::captured::{bloodbarrier, trigger_on_crit};
use crate::mod_parser::tags::{condition, skill_type, socketed_in};

special_lines! {
    pub(in crate::mod_parser) static LEVELS |c| {
        "([%+%-]%d+)%%? to level of ([%a%s]+) skills" => [
            base("GemLevel", c.num(1)).with_tag(ModTag::skill_name(&[&capitalize(c.text(2))])),
        ],
        "([%+%-]%d+)%% to quality of all skills" => [
            list("GemProperty", entry(&[("keyword", "grants_active_skill".into()), ("key", "quality".into()), ("value", c.num(1).into()), ("keyOfScaledMod", "value".into())])),
        ],
        "grants level (%d+) snipe skill" => [
            list("ExtraSkill", entry(&[("skillId", "Snipe".into()), ("level", c.num(1).into())])),
            list("ExtraSupport", entry(&[("skillId", "ChannelledSnipeSupport".into()), ("level", c.num(1).into())]))
                .with_tag(socketed_in("{SlotName}")),
        ],
        "meta skills gain (%d+)%% increased energy" => [
            inc("EnergyGenerated", c.num(1)).with_tag(skill_type("Meta")),
        ],
        "meta skills gain (%d+)%% reduced energy" => [
            inc("EnergyGenerated", -c.num(1)).with_tag(skill_type("Meta")),
        ],
        "meta skills gain (%d+)%% more energy" => [
            more("EnergyGenerated", c.num(1)).with_tag(skill_type("Meta")),
        ],
        "meta skills gain (%d+)%% increased energy if you've dealt a critical hit recently" => [
            inc("EnergyGenerated", c.num(1))
                .with_tag(skill_type("Meta"))
                .with_tag(condition("CritRecently")),
        ],
        "meta skills gain (%d+)%% increased energy while on full mana" => [
            inc("EnergyGenerated", c.num(1))
                .with_tag(skill_type("Meta"))
                .with_tag(condition("FullMana")),
        ],
        "(%d+)%% chance for trigger skills to refund half of energy spent" => [
            base("EnergyRefundChance", c.num(1)).with_tag(skill_type("Triggers")),
        ],
        "trigger skills refund half of energy spent" => [
            base("EnergyRefundChance", 100.0).with_tag(skill_type("Triggers")),
        ],
        "invocated skills have (%d+)%% increased maximum energy" => [
            inc("MaximumEnergy", c.num(1)).with_tag(skill_type("Invocation")),
        ],
        "invocated spells have (%d+)%% chance to consume half as much energy" => [
            base("EnergyConsumeHalfChance", c.num(1)).with_tag(skill_type("Invocation")),
        ],
        "everlasting sacrifice" => [flag("Condition:EverlastingSacrifice")],
        "take (%d+) (.+) damage when you ignite an enemy" => [
            list("EyeOfInnocenceSelfDamage", entry(&[("baseDamage", c.num(1).into()), ("damageType", c.text(2).into())])),
        ],
        "when you attack, take (%d+)%% of life as (.+) damage for each warcry exerting the attack" => [
            list("EchoesOfCreationSelfDamage", entry(&[("dmgMult", c.num(1).into()), ("damageType", c.text(2).into())])),
        ],
        "(%d+) (.+) damage taken on minion death" => [
            list("HeartboundLoopSelfDamage", entry(&[("baseDamage", c.num(1).into()), ("damageType", c.text(2).into())])),
        ],
        "take (%d+) (.+) damage when herald of thunder hits an enemy" => [
            list("StormSecretSelfDamage", entry(&[("baseDamage", c.num(1).into()), ("damageType", c.text(2).into())])),
        ],
        "your skills deal you (%d+)%% of mana cost as (.+) damage" => [
            list("ScoldsBridleSelfDamage", entry(&[("dmgMult", c.num(1).into()), ("damageType", c.text(2).into())])),
        ],
        "grants skill: spear throw" => [],
        "grants skill: (%D+)" => [granted_skill(c.text(1), 1.0)],
        "grants skill: level (%d+) (.+)" => [granted_skill(c.text(2), c.num(1))],
        "trigger (.+) on melee critical hit" => { trigger_on_crit(c.text(1)) },
        "trigger (.+) on critical hit with spells" => { trigger_on_crit(c.text(1)) },
        // The item grants the skill.
        "curse enemies with (%D+) on %a+" => [],
        "trigger (.+) skill on .+" => [],
        "trigger (.+) every [%d%.]+ metres travelled" => [],
        "socketed projectile spells have %+([%d%.]+) seconds to cooldown" => [
            base("CooldownRecovery", c.num(1))
                .with_tag(socketed_in("{SlotName}"))
                .with_tag(skill_type("Projectile"))
                .with_tag(skill_type("Spell")),
        ],
        "inflict corrupted blood for ([%d%.]+) seconds on block, dealing ([%d%.]+)%% of your maximum life as physical damage per second" => {
            bloodbarrier(c)
        },
        "your hits treat cold resistance as (%d+)%% higher than actual value" => [
            base("ColdPenetration", -c.num(1)).with_keyword_flags(KeywordFlags::HIT),
        ],
        "your hits can penetrate elemental resistances down to a minimum of %-(%d+)%%" => [
            base("ElementalPenetrationMinimum", -c.num(1)).with_keyword_flags(KeywordFlags::HIT),
        ],
    }
}

/// A skill that a line grants, by its name (`grantedExtraSkill` upstream). The game data resolves
/// the name, and the socket groups of the build grant the skill.
fn granted_skill(name: &str, level: f64) -> Mod {
    let name = name.replace(" skill", "");
    list(
        "ExtraSkill",
        entry(&[("skillName", name.as_str().into()), ("level", level.into())]),
    )
}
