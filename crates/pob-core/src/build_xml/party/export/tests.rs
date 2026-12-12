//! The text of the exported buffs, compared with what upstream exports for the build
//! `pobbin_2vz5a2ZMyfcl`.

use std::collections::BTreeMap;

use super::{ExportedBuff, PartyExports, format_source_mod, format_tag, lua_tostring};
use crate::Game;
use crate::build_xml::PartyBox;
use crate::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue};

fn buff(effect_mult: f64, mods: &[&str]) -> ExportedBuff {
    ExportedBuff {
        effect_mult,
        is_mark: false,
        mods: mods.iter().map(|m| (*m).to_owned()).collect(),
    }
}

const FLAME_WALL_MIN: &str = "71|Skill:FlameWall|FireMin|BASE|Projectile|-|\
    type=GlobalEffect/effectCond=FlameWallAddedDamage/effectName=Flame Wall/effectType=Buff";
const FLAME_WALL_MAX: &str = "106|Skill:FlameWall|FireMax|BASE|Projectile|-|\
    type=GlobalEffect/effectCond=FlameWallAddedDamage/effectName=Flame Wall/effectType=Buff";

fn exports() -> PartyExports {
    let aura = |mods: &[&str]| buff(1.1, mods);
    PartyExports {
        player_mods: ["MovementSpeedMod|percent|max=196".to_owned()].into(),
        auras: BTreeMap::from([
            (
                "Purity of Elements".to_owned(),
                aura(&[
                    "33|Skill:PurityOfElements|ElementalResist|BASE|-|-|type=GlobalEffect/effectType=Aura",
                    "1|Skill:PurityOfElements|ElementalAilmentImmune|FLAG|-|-|type=GlobalEffect/effectType=Aura",
                ]),
            ),
            (
                "Purity of Fire".to_owned(),
                aura(&[
                    "40|Skill:PurityOfFire|FireResist|BASE|-|-|type=GlobalEffect/effectType=Aura",
                    "3|Skill:PurityOfFire|FireResistMax|BASE|-|-|type=GlobalEffect/effectType=Aura",
                ]),
            ),
        ]),
        other_effects: BTreeMap::from([(
            "Flame Wall".to_owned(),
            buff(1.0, &[FLAME_WALL_MIN, FLAME_WALL_MAX]),
        )]),
        curse_limit: 1.0,
        curses: BTreeMap::from([(
            "Flammability".to_owned(),
            buff(
                1.0,
                &[
                    "-35|Skill:Flammability|FireResist|BASE|-|-|type=GlobalEffect/effectType=Curse",
                    "25|Skill:Flammability|SelfIgniteChance|BASE|-|-|type=GlobalEffect/effectType=Curse",
                ],
            ),
        )]),
        enemy_conditions: ["Condition:Burning".to_owned(), "Condition:Chilled".to_owned()].into(),
        enemy_mods: BTreeMap::from([
            (
                "ActionSpeed".to_owned(),
                vec!["-19|Chill|ActionSpeed|INC|-|-|type=Condition/var=Chilled".to_owned()],
            ),
            (
                "FireResist".to_owned(),
                vec![
                    "-10|Combustion|FireResist|BASE|-|-|type=GlobalEffect/effectName=Combustion/effectType=Debuff,type=Condition/var=Ignited".to_owned(),
                    "-25|Skill:ScorchingRay|FireResist|BASE|-|-|-".to_owned(),
                ],
            ),
        ]),
        ..PartyExports::default()
    }
}

#[test]
fn the_boxes_have_the_text_of_upstream() {
    let exports = exports();
    assert_eq!(
        exports.text(PartyBox::PartyMemberStats),
        "MovementSpeedMod|percent|max=196"
    );
    let aura = format!(
        "Purity of Elements\n110\n\
         33|Skill:PurityOfElements|ElementalResist|BASE|-|-|type=GlobalEffect/effectType=Aura\n\
         1|Skill:PurityOfElements|ElementalAilmentImmune|FLAG|-|-|type=GlobalEffect/effectType=Aura\n---\n\
         Purity of Fire\n110\n\
         40|Skill:PurityOfFire|FireResist|BASE|-|-|type=GlobalEffect/effectType=Aura\n\
         3|Skill:PurityOfFire|FireResistMax|BASE|-|-|type=GlobalEffect/effectType=Aura\n---\n\
         otherEffects\nFlame Wall|100|{FLAME_WALL_MIN}\nFlame Wall|100|{FLAME_WALL_MAX}\n---"
    );
    assert_eq!(exports.text(PartyBox::Aura), aura);
    assert_eq!(
        exports.text(PartyBox::Curse),
        "--- Curse Limit ---\n1\nFlammability\n100\nfalse\n\
         -35|Skill:Flammability|FireResist|BASE|-|-|type=GlobalEffect/effectType=Curse\n\
         25|Skill:Flammability|SelfIgniteChance|BASE|-|-|type=GlobalEffect/effectType=Curse\n---"
    );
    assert_eq!(
        exports.text(PartyBox::EnemyConditions),
        "Condition:Burning\nCondition:Chilled"
    );
    assert_eq!(
        exports.text(PartyBox::EnemyMods),
        "ActionSpeed\n-19|Chill|ActionSpeed|INC|-|-|type=Condition/var=Chilled\nFireResist\n\
         -10|Combustion|FireResist|BASE|-|-|type=GlobalEffect/effectName=Combustion/effectType=Debuff,type=Condition/var=Ignited\n\
         -25|Skill:ScorchingRay|FireResist|BASE|-|-|-"
    );
    // A box without buffs has no text, except the curse limit.
    assert_eq!(exports.text(PartyBox::Warcry), "");
    assert_eq!(
        PartyExports::default().text(PartyBox::Curse),
        "--- Curse Limit ---\n0"
    );
}

#[test]
fn extra_auras_are_among_the_auras_in_name_order() {
    let exports = PartyExports {
        auras: BTreeMap::from([("Zealotry".to_owned(), buff(1.0, &["1|S|A|BASE|-|-|-"]))]),
        extra_auras: vec!["2|Tree:1|Life|INC|-|-|-".to_owned()],
        ..PartyExports::default()
    };
    assert_eq!(
        exports.text(PartyBox::Aura),
        "Zealotry\n100\n1|S|A|BASE|-|-|-\n---\nextraAura\n2|Tree:1|Life|INC|-|-|-\n---"
    );
}

#[test]
fn numbers_have_the_text_of_lua_tostring() {
    for (value, text) in [
        (110.000_000_000_000_01, "110"),
        (78.232, "78.232"),
        (164.875_5, "164.8755"),
        (-0.5, "-0.5"),
        (1.0 / 3.0, "0.33333333333333"),
        (1e15, "1e+15"),
        (0.000_01, "1e-05"),
        (123_456_789_012_345.0, "1.2345678901234e+14"),
        (0.0, "0"),
    ] {
        assert_eq!(lua_tostring(value), text, "{value}");
    }
}

#[test]
fn a_modifier_has_the_text_of_format_source_mod() {
    let wall = Mod::number("FireMin", ModType::Base, 71.0)
        .with_source("Skill:FlameWall")
        .with_flags(ModFlags::from_upstream_name(Game::Poe1, "Projectile").unwrap_or_default())
        .with_tag(ModTag::GlobalEffect {
            effect_type: "Buff".to_owned(),
            effect_name: "Flame Wall".to_owned(),
        });
    let tag = format_tag(
        "GlobalEffect",
        vec![
            ("effectType".to_owned(), "Buff".to_owned()),
            ("effectName".to_owned(), "Flame Wall".to_owned()),
            ("effectCond".to_owned(), "FlameWallAddedDamage".to_owned()),
        ],
    );
    assert_eq!(
        format_source_mod(&wall, Game::Poe1, Some(&tag)),
        FLAME_WALL_MIN
    );
    let combustion = Mod::number("FireResist", ModType::Base, -10.0)
        .with_source("Combustion")
        .with_tag(ModTag::GlobalEffect {
            effect_type: "Debuff".to_owned(),
            effect_name: "Combustion".to_owned(),
        })
        .with_tag(ModTag::condition("Ignited"));
    assert_eq!(
        format_source_mod(&combustion, Game::Poe1, None),
        "-10|Combustion|FireResist|BASE|-|-|type=GlobalEffect/effectName=Combustion/effectType=Debuff,type=Condition/var=Ignited"
    );
    let flag = Mod::new(
        "ElementalAilmentImmune",
        ModType::Flag,
        ModValue::Bool(true),
    )
    .with_source("Tree:1")
    .with_keyword_flags(KeywordFlags::from_upstream_name("Attack").unwrap_or_default());
    assert_eq!(
        format_source_mod(&flag, Game::Poe2, None),
        "true|Tree:1|ElementalAilmentImmune|FLAG|-|Attack|-"
    );
}
