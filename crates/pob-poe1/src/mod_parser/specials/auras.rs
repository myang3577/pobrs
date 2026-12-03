//! Whole-line specials for aura effect lines whose upstream mods differ from the generic names.

use pob_core::mod_db::{Mod, ModTag, ModType, SkillNameTag};

use super::super::scan::Captures;
use super::super::spec::skill_type;
use super::super::special::{Build, num};
use super::capitalized_words;

/// The buff of one golem type scales `BuffEffect` (`ModParser.lua:485`).
fn golem_buff_effect(c: &Captures) -> Vec<Mod> {
    let kind = c.texts.first().map_or("", String::as_str);
    let skill = ModTag::SkillName(SkillNameTag {
        skill_names: vec![format!(
            "Summon {} Golem",
            capitalized_words(kind).collect::<String>()
        )],
        include_transfigured: true,
        ..SkillNameTag::default()
    });
    vec![Mod::number("BuffEffect", ModType::Inc, num(c)).with_tag(skill)]
}

/// Non-curse auras on enemies scale `DebuffEffect`. Only Death Aura reads `AuraEffect`
/// (`ModParser.lua:4177`).
pub(in crate::mod_parser) const AURA_SPECIALS: &[(&str, Build)] = &[
    ("auras from your skills can only affect you", |_| {
        vec![Mod::flag("SelfAurasOnlyAffectYou")]
    }),
    (
        "auras from your skills which affect allies also affect enemies",
        |_| vec![Mod::flag("AurasAffectEnemies")],
    ),
    (
        "#% increased effect of the buff granted by your @ golems",
        golem_buff_effect,
    ),
    (
        "#% increased effect of non-curse auras from your skills on enemies",
        |c| {
            let value = num(c);
            let aura = ModTag::SkillType {
                skill_type: skill_type::AURA,
                neg: false,
            };
            let not_curse = ModTag::SkillType {
                skill_type: skill_type::APPLIES_CURSE,
                neg: true,
            };
            let death_aura = ModTag::SkillName(SkillNameTag {
                skill_names: vec!["Death Aura".to_owned()],
                ..SkillNameTag::default()
            });
            vec![
                Mod::number("DebuffEffect", ModType::Inc, value)
                    .with_tag(aura)
                    .with_tag(not_curse),
                Mod::number("AuraEffect", ModType::Inc, value).with_tag(death_aura),
            ]
        },
    ),
];
