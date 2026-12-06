//! Whole-line specials for aura effects, reservation, and Consecrated Ground.

use pob_core::mod_db::{Mod, ModTag, ModType, PerStatTag, SkillNameTag};

use super::super::pipeline::wrap_aura_mod;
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

/// Skill-specific modifier (`ModParser.lua` `skillNameList` + stat).
fn skill_named(c: &Captures, stat: &str, mod_type: ModType, sign: f64) -> Vec<Mod> {
    let skill = c.texts.first().map_or("", String::as_str).trim();
    if skill.is_empty() {
        return Vec::new();
    }
    vec![Mod::number(stat, mod_type, sign * num(c)).with_tag(ModTag::skill_name(&[skill]))]
}

fn consecrated_ground_damage_taken(c: &Captures, tags: Vec<ModTag>) -> Vec<Mod> {
    let inner = Mod::number("DamageTakenConsecratedGround", ModType::Inc, num(c))
        .with_tag(ModTag::condition("OnConsecratedGround"));
    vec![wrap_aura_mod(inner, "EnemyModifier", false, tags)]
}

/// `DisableSkill` for one skill type (`ModParser.lua:5528-5541`).
fn disable_type(skill_type: u32) -> Mod {
    Mod::flag("DisableSkill").with_tag(ModTag::SkillType {
        skill_type,
        neg: false,
    })
}

/// Disables a skill type except the captured skill. Upstream keys travel skills by gem id;
/// matching the name selects the same gem.
fn disable_type_except(c: &Captures, disabled: Mod) -> Vec<Mod> {
    let name = c.texts.first().map_or("", String::as_str).trim();
    vec![
        disabled,
        Mod::flag("EnableSkill").with_tag(ModTag::skill_name(&[name])),
    ]
}

/// Non-curse auras on enemies scale `DebuffEffect`. Only Death Aura reads `AuraEffect`
/// (`ModParser.lua:4177`).
pub(in crate::mod_parser) const AURA_SPECIALS: &[(&str, Build)] = &[
    ("* has #% increased aura effect", |c| {
        skill_named(c, "AuraEffect", ModType::Inc, 1.0)
    }),
    ("* has #% increased mana reservation efficiency", |c| {
        skill_named(c, "ManaReservationEfficiency", ModType::Inc, 1.0)
    }),
    ("* has #% reduced mana reservation efficiency", |c| {
        skill_named(c, "ManaReservationEfficiency", ModType::Inc, -1.0)
    }),
    ("#% increased * curse effect", |c| {
        skill_named(c, "CurseEffect", ModType::Inc, 1.0)
    }),
    ("#% reduced * curse effect", |c| {
        skill_named(c, "CurseEffect", ModType::Inc, -1.0)
    }),
    ("#% more * curse effect", |c| {
        skill_named(c, "CurseEffect", ModType::More, 1.0)
    }),
    ("#% less * curse effect", |c| {
        skill_named(c, "CurseEffect", ModType::More, -1.0)
    }),
    ("your aura skills are disabled", |_| {
        vec![disable_type(skill_type::AURA)]
    }),
    ("your blessing skills are disabled", |_| {
        vec![disable_type(skill_type::BLESSING)]
    }),
    ("your spells are disabled", |_| {
        vec![
            disable_type(skill_type::SPELL),
            Mod::flag("ForceEnableCurseApplication"),
        ]
    }),
    ("your warcries are disabled", |_| {
        vec![disable_type(skill_type::WARCRY)]
    }),
    ("your travel skills are disabled", |_| {
        vec![disable_type(skill_type::TRAVEL)]
    }),
    ("aura skills other than * are disabled", |c| {
        let disabled = disable_type(skill_type::AURA).with_tag(ModTag::SkillType {
            skill_type: skill_type::REMOTE_MINED,
            neg: true,
        });
        disable_type_except(c, disabled)
    }),
    ("travel skills other than * are disabled", |c| {
        disable_type_except(c, disable_type(skill_type::TRAVEL))
    }),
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
    (
        "consecrated ground you create applies #% increased damage taken to enemies",
        |c| consecrated_ground_damage_taken(c, Vec::new()),
    ),
    (
        "consecrated ground created during effect applies #% increased damage taken to enemies",
        |c| consecrated_ground_damage_taken(c, vec![ModTag::condition("UsingFlask")]),
    ),
    (
        "#% of damage from hits is taken from your sentinel of radiance's life before you",
        |c| {
            vec![Mod::number(
                "takenFromRadianceSentinelBeforeYou",
                ModType::Base,
                num(c),
            )]
        },
    ),
    (
        "#% of damage from hits is taken from your spectres' life before you",
        |c| {
            vec![Mod::number(
                "takenFromSpectresBeforeYou",
                ModType::Base,
                num(c),
            )]
        },
    ),
    (
        "#% of damage from hits is taken from your raised spectres' life before you",
        |c| {
            vec![Mod::number(
                "takenFromSpectresBeforeYou",
                ModType::Base,
                num(c),
            )]
        },
    ),
    (
        "#% of damage from hits is taken from your nearest totem's life before you",
        |c| {
            vec![
                Mod::number("takenFromTotemsBeforeYou", ModType::Base, num(c))
                    .with_tag(ModTag::condition("HaveTotem")),
            ]
        },
    ),
    (
        "#% of damage from hits is taken from void spawns' life before you per void spawn",
        |c| {
            vec![
                Mod::number("takenFromVoidSpawnBeforeYou", ModType::Base, num(c)).with_tag(
                    ModTag::PerStat(PerStatTag {
                        stat: "ActiveVoidSpawnLimit".to_owned(),
                        ..PerStatTag::default()
                    }),
                ),
            ]
        },
    ),
];
