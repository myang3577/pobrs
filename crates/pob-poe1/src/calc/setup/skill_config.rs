//! Configuration inputs of single skills (`ConfigOptions.lua`).

use pob_core::mod_db::{Mod, ModDB, ModStore, ModTag, ModType, SkillNameTag};

use crate::calc::config::Config;

/// Skills that the player uses without a wait for the cooldown: the input, the skill, whether
/// the input is on by default, and whether it applies to the transfigured gems.
const COOLDOWN_BYPASS: [(&str, &str, bool, bool); 4] = [
    ("ColdSnapBypassCD", "Cold Snap", false, true),
    (
        "ConcPathBypassCD",
        "Consecrated Path of Endurance",
        true,
        false,
    ),
    ("FlickerStrikeBypassCD", "Flicker Strike", true, true),
    ("VigilantStrikeBypassCD", "Vigilant Strike", true, false),
];

/// Inputs that add their number to a modifier, and the condition that the modifier needs.
const COUNTS: [(&str, &str, Option<&str>); 3] = [
    ("configSnipeStages", "Multiplier:SnipeStage", None),
    (
        "curseOverlaps",
        "Multiplier:CurseOverlaps",
        Some("Effective"),
    ),
    ("linkedSourceRate", "IntuitiveLinkSourceRate", None),
];

pub(super) fn apply(db: &mut ModDB<'_>, config: &Config) {
    for (input, skill, default, include_transfigured) in COOLDOWN_BYPASS {
        if config.flag_or(input, default) {
            let tag = SkillNameTag {
                skill_names: vec![skill.to_owned()],
                neg: false,
                summon_skill: false,
                include_transfigured,
            };
            db.add_mod(
                Mod::number("CooldownRecovery", ModType::Override, 0.0)
                    .with_source("Config")
                    .with_tag(ModTag::SkillName(tag)),
            );
        }
    }
    for (input, name, condition) in COUNTS {
        if let Some(count) = config.input_number(input) {
            let mut m = Mod::number(name, ModType::Base, count).with_source("Config");
            m.tags.extend(condition.map(ModTag::condition));
            db.add_mod(m);
        }
    }
    if let Some(power) = config.input_number("multiplierWarcryPower") {
        db.add_mod(Mod::number("WarcryPower", ModType::Override, power).with_source("Config"));
    }
    if config.flag("waitForMaxSeals") {
        db.add_mod(
            Mod::flag("UseMaxUnleash")
                .with_source("Config")
                .with_tag(ModTag::condition("Combat")),
        );
    }
}
