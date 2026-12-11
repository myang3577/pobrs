//! Config inputs of the skills of minions (`ConfigOptions.lua:601-710`).

use pob_core::mod_db::{Mod, ModDB, ModStore, ModTag, ModType, ModValue, SkillNameTag};

use super::super::buffs::skill_types::skill_type_id;
use super::super::config::Config;
use super::super::modlib::skill_data;

const SPECTRE: &str = "Raise Spectre";
const RELIC: &str = "Summon Elemental Relic";

/// Inputs that let spectres use the skills of a type.
const SPECTRE_SKILL_TYPES: [(&str, &str); 3] = [
    ("raiseSpectreEnableBuffs", "Buff"),
    ("raiseSpectreEnableCurses", "Hex"),
    ("raiseSpectreEnableCurses", "Mark"),
];

/// Inputs that let elemental relics use an aura.
const RELIC_AURAS: [(&str, &str); 3] = [
    ("summonElementalRelicEnableAngerAura", "Anger"),
    ("summonElementalRelicEnableHatredAura", "Hatred"),
    ("summonElementalRelicEnableWrathAura", "Wrath"),
];

/// Inputs that enable or disable one skill.
const SKILLS: [(&str, &str, bool); 5] = [
    (
        "raiseSpectreEnableSummonedUrsaRallyingCry",
        "DropBearSummonedRallyingCry",
        true,
    ),
    (
        "raiseSpectreEnableSlashingHorrorEnrage",
        "AzmeriDualStrikeDemonFireEnrage",
        false,
    ),
    (
        "raiseSpectreEnableSanguimancerDemonLowLife",
        "ABTTAzmeriShepherdSpellDamage",
        false,
    ),
    (
        "summonLightningGolemEnableWrath",
        "LightningGolemWrath",
        true,
    ),
    (
        "summonReaperConsumeRecently",
        "ReaperConsumeMinionForBuff",
        true,
    ),
];

/// The Blade Vortex skills of spectres.
const BLADE_VORTEX: [&str; 2] = [
    "DemonModularBladeVortexSpectre",
    "GhostPirateBladeVortexSpectre",
];

fn enable(value: bool) -> Mod {
    skill_data("enable", ModValue::Bool(value)).with_source("Config")
}

fn summoned_by(name: &str) -> ModTag {
    ModTag::SkillName(SkillNameTag {
        skill_names: vec![name.to_owned()],
        neg: false,
        summon_skill: true,
        include_transfigured: name == SPECTRE,
    })
}

fn skill_id(id: &str) -> ModTag {
    ModTag::SkillId {
        skill_id: id.to_owned(),
    }
}

/// Adds the modifiers of the config inputs of the skills of minions.
pub(super) fn apply(db: &mut ModDB<'_>, config: &Config) {
    for (input, name) in SPECTRE_SKILL_TYPES {
        if config.flag_or(input, true)
            && let Some(skill_type) = skill_type_id(name)
        {
            let of_type = ModTag::SkillType {
                skill_type,
                neg: false,
            };
            db.add_mod(
                enable(true)
                    .with_tag(of_type)
                    .with_tag(summoned_by(SPECTRE)),
            );
        }
    }
    for (input, id) in RELIC_AURAS {
        if config.flag_or(input, true) {
            db.add_mod(
                enable(true)
                    .with_tag(skill_id(id))
                    .with_tag(summoned_by(RELIC)),
            );
        }
    }
    for (input, id, value) in SKILLS {
        if config.flag(input) {
            db.add_mod(enable(value).with_tag(skill_id(id)));
        }
    }
    if let Some(blades) = config.count("raiseSpectreBladeVortexBladeCount") {
        for id in BLADE_VORTEX {
            let data = skill_data("dpsMultiplier", ModValue::Number(blades));
            db.add_mod(data.with_source("Config").with_tag(skill_id(id)));
        }
    }
    if let Some(stages) = config.count("raiseSpectreKaomFireBeamTotemStage") {
        let name = "Multiplier:KaomFireBeamTotemStage";
        db.add_mod(Mod::number(name, ModType::Base, stages).with_source("Config"));
    }
}
