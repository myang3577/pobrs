//! The buffs, combat effects, and curses that the Calcs tab lists (`Calcs.lua` in `CALCS` mode),
//! and the warning about more than one Aspect (`Build.lua` `AddDisplayStatList`).

use pob_core::breakdown::{BreakdownEntry, ModMetadata};
use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModType};
use pob_core::{CalcLists, CalcPurpose, CalcRequest};
use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::START_NODE;
use crate::{Spec, TestResult, run, run_request};

const DETERMINATION: &str = r#"<Skill enabled="true"><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/></Skill>"#;

fn with_lists(spec: &Spec<'_>) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let request = CalcRequest {
        lists: CalcLists {
            effects: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    Ok(run_request(spec, &[START_NODE], &request)?.output)
}

fn text<'a>(out: &'a Poe1CalcOutput, name: &str) -> &'a str {
    out.text.get(name).map_or("", String::as_str)
}

#[test]
fn lists_name_the_buffs_charges_and_combat_flags() -> TestResult {
    let config = [
        r#"<Input name="useFrenzyCharges" boolean="true"/>"#,
        r#"<Input name="customMods" string="You have Onslaught"/>"#,
    ];
    let out = with_lists(&Spec {
        groups: DETERMINATION,
        config: &config,
        ..Spec::default()
    })?;
    assert_eq!(text(&out, "BuffList"), "Determination");
    assert_eq!(text(&out, "CombatList"), "3 Frenzy Charges, Onslaught");
    assert_eq!(text(&out, "CurseList"), "");
    // Other calculations do not list them.
    assert_eq!(
        run(&Spec::default(), &[START_NODE])?.text.get("BuffList"),
        None
    );
    Ok(())
}

#[test]
fn two_active_aspects_warn() -> TestResult {
    let avian = r#"<Input name="aspectOfTheAvianAviansMight" boolean="true"/>"#;
    let cat = r#"<Input name="aspectOfTheCatCatsAgility" boolean="true"/>"#;
    let aspects = |config: &[&str]| -> Result<bool, Box<dyn std::error::Error>> {
        let spec = Spec {
            config,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.calc_warnings.aspects)
    };
    assert!(!aspects(&[avian])?);
    assert!(aspects(&[avian, cat])?);
    Ok(())
}

#[test]
fn the_buff_list_has_the_modifiers_of_each_buff() -> TestResult {
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        lists: CalcLists {
            effects: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    let spec = Spec {
        groups: DETERMINATION,
        ..Spec::default()
    };
    let out = run_request(&spec, &[START_NODE], &request)?.output;
    let mods = |name: &str| {
        let breakdown = out.breakdowns.as_ref().and_then(|b| b.get(name));
        breakdown.map_or_default(|b| b.mods.clone())
    };
    // `Calcs.lua:781-792`: each modifier of `env.buffs` with its value on the player.
    let armour = BreakdownEntry {
        mod_name: "Armour".to_owned(),
        mod_type: ModType::Base,
        value: 100.0,
        source: "Skill:Determination".to_owned(),
        primary: false,
        meta: Some(ModMetadata {
            flags: ModFlags::NONE,
            keyword_flags: KeywordFlags::NONE,
            tags: vec![ModTag::GlobalEffect {
                effect_type: "Aura".to_owned(),
                effect_name: String::new(),
            }],
            raw_value: Some(100.0),
        }),
    };
    assert_eq!(mods("SkillBuffs"), [armour]);
    assert_eq!(mods("SkillDebuffs"), []);
    Ok(())
}
