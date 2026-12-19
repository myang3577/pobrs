//! The buffs that a build exports for party members: "Export Support" (`<Import exportParty>`)
//! and `<ExportedBuffs>` (upstream `ImportTab` and `PartyTab:Save`).

use std::collections::BTreeMap;

use pob_build::{UnifiedCalcOutput, export_xml};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ExportedBuff, PartyBox, PartyExports};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD: &str = r#"<PathOfBuilding><Build level="1"/><Import exportParty="true" lastAccountHash="x"/></PathOfBuilding>"#;

fn calculated() -> UnifiedCalcOutput {
    let exports = PartyExports {
        player_mods: ["MovementSpeedMod|percent|max=100".to_owned()].into(),
        curse_limit: 1.0,
        auras: BTreeMap::from([(
            "Purity of Fire".to_owned(),
            ExportedBuff {
                effect_mult: 1.1,
                is_mark: false,
                mods: vec![
                    "40|Skill:PurityOfFire|FireResist|BASE|-|-|type=GlobalEffect/effectType=Aura"
                        .to_owned(),
                ],
            },
        )]),
        ..PartyExports::default()
    };
    UnifiedCalcOutput {
        party_exports: Some(exports),
        ..UnifiedCalcOutput::empty(Game::Poe1)
    }
}

#[test]
fn export_support_is_the_export_party_attribute_of_import() -> TestResult {
    let doc = BuildDocument::parse(BUILD)?;
    assert!(doc.export_party());
    let saved = export_xml(&doc, None, Ok(None));
    assert!(
        saved.contains(r#"<Import exportParty="true" lastAccountHash="x"/>"#),
        "{saved}"
    );
    let mut off = doc;
    off.set_export_party(false);
    let saved = export_xml(&off, None, Ok(None));
    assert!(!BuildDocument::parse(&saved)?.export_party());
    Ok(())
}

#[test]
fn a_save_writes_the_buffs_that_the_calculation_exports() -> TestResult {
    let doc = BuildDocument::parse(BUILD)?;
    let saved = export_xml(&doc, None, Ok(Some(calculated())));
    for part in [
        r#"<ExportedBuffs name="PartyMemberStats">MovementSpeedMod|percent|max=100</ExportedBuffs>"#,
        "<ExportedBuffs name=\"Aura\">Purity of Fire\n110\n\
         40|Skill:PurityOfFire|FireResist|BASE|-|-|type=GlobalEffect/effectType=Aura\n---</ExportedBuffs>",
        "<ExportedBuffs name=\"Curse\">--- Curse Limit ---\n1</ExportedBuffs>",
    ] {
        assert!(saved.contains(part), "{part} is not in {saved}");
    }
    assert!(!saved.contains("name=\"Warcry Skills\""));
    // A load drops the exported buffs, which are calculated results.
    let reloaded = BuildDocument::parse(&saved)?;
    assert_eq!(reloaded.party.exported, Vec::new());
    assert_eq!(reloaded.party.text(PartyBox::Aura), "");
    Ok(())
}

#[test]
fn another_build_imports_the_saved_export() -> TestResult {
    let saved = export_xml(&BuildDocument::parse(BUILD)?, None, Ok(Some(calculated())));
    let mut member =
        BuildDocument::parse(r#"<PathOfBuilding><Build level="1"/></PathOfBuilding>"#)?;
    pob_core::build_xml::import_party_buffs(&mut member.party, Game::Poe1, &saved)?;
    assert_eq!(
        member.party.text(PartyBox::Aura),
        "Purity of Fire\n110\n\
         40|Skill:PurityOfFire|FireResist|BASE|-|-|type=GlobalEffect/effectType=Aura\n---"
    );
    assert_eq!(
        member.party.text(PartyBox::PartyMemberStats),
        "MovementSpeedMod|percent|max=100"
    );
    Ok(())
}
