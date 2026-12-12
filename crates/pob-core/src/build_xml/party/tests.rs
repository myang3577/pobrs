//! Tests of the `<Party>` section. The texts are exports of upstream `PoB` 1.

use super::*;
use crate::Game;
use crate::build_xml::BuildDocument;

/// Part of what upstream exports for a build with Wrath, Sigil of Power, and Sniper's Mark.
const EXPORT: &str = r#"<PathOfBuilding><Build/><Party ShowAdvanceTools="false" append="false" destination="All">
		<ExportedBuffs name="PartyMemberStats">
			MovementSpeedMod|percent|max=112
		</ExportedBuffs>
		<ExportedBuffs name="Aura">
			Wrath
140
20|Skill:Wrath|LightningMin|BASE|-|Attack|type=GlobalEffect/effectType=Aura
328|Skill:Wrath|LightningMax|BASE|-|Attack|type=GlobalEffect/effectType=Aura
22|Skill:Wrath|LightningDamage|MORE|Spell|-|type=GlobalEffect/effectType=Aura
---
otherEffects
Sigil of Power|100|9|Skill:SigilOfPower|LightningMin|BASE|-|-|type=Multiplier/limitVar=SigilOfPowerMaxStages/var=SigilOfPowerStage,type=GlobalEffect/effectName=Sigil of Power/effectType=Buff
Sigil of Power|100|4|Skill:SigilOfPower|Multiplier:SigilOfPowerMaxStages|BASE|-|-|type=GlobalEffect/effectType=Buff/unscalable=true
---
		</ExportedBuffs>
		<ExportedBuffs name="Curse">
			--- Curse Limit ---
1
Sniper&apos;s Mark
110
true
2|Skill:SnipersMark|SelfSplitCount|BASE|-|-|type=GlobalEffect/effectType=Curse
36|Skill:SnipersMark|ProjectileDamageTaken|INC|-|-|type=GlobalEffect/effectType=Curse
---
		</ExportedBuffs>
		<ExportedBuffs name="EnemyConditions">
			Condition:Shocked
Condition:Unnerved
		</ExportedBuffs>
		<ExportedBuffs name="EnemyMods">
			ChaosResist
-10|Item:34:Crown of the Tyrant, Magistrate Crown|ChaosResist|BASE|-|-|-
DamageTaken
40|Shock|DamageTaken|INC|-|-|type=Condition/var=Shocked
		</ExportedBuffs>
	</Party></PathOfBuilding>"#;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn imported() -> Result<PartySection, PartyImportError> {
    let mut section = PartySection::default();
    import_party_buffs(&mut section, Game::Poe1, EXPORT)?;
    Ok(section)
}

#[test]
fn import_fills_each_box_with_the_trimmed_export() -> TestResult {
    let section = imported()?;
    assert_eq!(
        section.text(PartyBox::PartyMemberStats),
        "MovementSpeedMod|percent|max=112"
    );
    assert!(
        section
            .text(PartyBox::Curse)
            .starts_with("--- Curse Limit ---\n1\nSniper's Mark")
    );
    assert_eq!(
        section.text(PartyBox::EnemyConditions),
        "Condition:Shocked\nCondition:Unnerved"
    );
    assert_eq!(section.text(PartyBox::Warcry), "");
    Ok(())
}

#[test]
fn parse_reads_auras_other_effects_and_curses() -> TestResult {
    let buffs = PartyBuffs::parse(&imported()?);
    let wrath = &buffs.auras.group("Aura").ok_or("auras")?.buffs["Wrath"];
    assert_eq!(wrath.effect_mult, 140.0);
    assert_eq!(wrath.mods.len(), 3);
    assert_eq!(wrath.mods[2].name, "LightningDamage");
    assert_eq!(wrath.mods[2].flags, "Spell");
    assert_eq!(wrath.mods[2].value, FormattedValue::Number(22.0));
    let sigil = &buffs.auras.group("otherEffects").ok_or("other")?.buffs["Sigil of Power"];
    assert_eq!(sigil.effect_mult, 100.0);
    assert_eq!(sigil.mods.len(), 2);
    assert_eq!(
        sigil.mods[0].tags[0].get("limitVar"),
        Some(&TagValue::Text("SigilOfPowerMaxStages".to_owned()))
    );
    assert_eq!(
        sigil.mods[1].tags[0].get("unscalable"),
        Some(&TagValue::True)
    );
    assert_eq!(buffs.curses.limit, Some(1.0));
    let mark = &buffs.curses.group("Curse").ok_or("curses")?.buffs["Sniper's Mark"];
    assert_eq!((mark.effect_mult, mark.is_mark), (110.0, true));
    Ok(())
}

#[test]
fn parse_reads_member_stats_and_enemy_modifiers() -> TestResult {
    let buffs = PartyBuffs::parse(&imported()?);
    assert_eq!(buffs.member.stat("MovementSpeedMod"), Some(1.12));
    let names: Vec<&str> = buffs.enemy_mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Condition:Party:Shocked",
            "Condition:Party:Unnerved",
            "ChaosResist",
            "DamageTaken"
        ]
    );
    assert_eq!(
        buffs.enemy_mods[2].source,
        "PartyItem:34:Crown of the Tyrant, Magistrate Crown"
    );
    Ok(())
}

#[test]
fn a_stronger_copy_replaces_a_buff_and_a_weaker_one_is_skipped() -> TestResult {
    let text = "Hatred\n100\n10|Skill:Hatred|ColdMin|BASE|-|-|type=GlobalEffect/effectType=Aura\n---\n\
                Hatred\n150\n20|Skill:Hatred|ColdMin|BASE|-|-|type=GlobalEffect/effectType=Aura\n---\n\
                Hatred\n120\n30|Skill:Hatred|ColdMin|BASE|-|-|type=GlobalEffect/effectType=Aura\n---";
    let list = BuffList::parse(text, buffs::BuffKind::Aura);
    let hatred = &list.group("Aura").ok_or("auras")?.buffs["Hatred"];
    assert_eq!(hatred.effect_mult, 150.0);
    assert_eq!(hatred.mods.len(), 1);
    assert_eq!(hatred.mods[0].number(), 20.0);
    Ok(())
}

#[test]
fn vaal_auras_and_item_sources_are_apart() -> TestResult {
    let text = "Vaal Grace\n100\n10|Item:3:Foo, Bar|Evasion|INC|-|-|type=GlobalEffect/effectType=Aura\n---";
    let list = BuffList::parse(text, buffs::BuffKind::Aura);
    let group = list.group("Aura").ok_or("auras")?;
    assert!(group.buffs.is_empty());
    assert_eq!(group.vaal["Vaal Grace"].mods[0].source, "Party - Foo, Bar");
    Ok(())
}

#[test]
fn link_modifiers_of_the_parent_become_modifiers_of_the_party_members() -> TestResult {
    let text = "Destructive Link\n100\n\
                1|Skill:DestructiveLink|MainHandCritIsEqualToParent|FLAG|-|-|type=GlobalEffect/effectType=Link,type=Condition/actor=parent/var=X";
    let list = BuffList::parse(text, buffs::BuffKind::Link);
    let link = &list.group("Link").ok_or("links")?.buffs["Destructive Link"];
    assert_eq!(link.mods[0].name, "MainHandCritIsEqualToPartyMember");
    assert_eq!(
        link.mods[0].tags[1].get("actor"),
        Some(&TagValue::Text("partyMembers".to_owned()))
    );
    Ok(())
}

#[test]
fn append_keeps_text_and_keeps_curses_when_the_import_has_none() -> TestResult {
    let mut section = imported()?;
    section.append = true;
    let no_curse = r#"<PathOfBuilding><Party><ExportedBuffs name="Curse">--- Curse Limit ---
1</ExportedBuffs><ExportedBuffs name="EnemyConditions">Condition:Blinded</ExportedBuffs></Party></PathOfBuilding>"#;
    import_party_buffs(&mut section, Game::Poe1, no_curse)?;
    assert!(section.text(PartyBox::Curse).contains("Sniper's Mark"));
    assert_eq!(
        section.text(PartyBox::EnemyConditions),
        "Condition:Shocked\nCondition:Unnerved\nCondition:Blinded"
    );
    assert!(section.text(PartyBox::Aura).starts_with("Wrath"));
    Ok(())
}

#[test]
fn import_replaces_only_the_destination() -> TestResult {
    let mut section = imported()?;
    section.destination = PartyDestination::Box(PartyBox::EnemyConditions);
    let other = r#"<PathOfBuilding><Party><ExportedBuffs name="EnemyConditions">Condition:Blinded</ExportedBuffs><ExportedBuffs name="Aura">Haste
100</ExportedBuffs></Party></PathOfBuilding>"#;
    import_party_buffs(&mut section, Game::Poe1, other)?;
    assert_eq!(section.text(PartyBox::EnemyConditions), "Condition:Blinded");
    assert!(section.text(PartyBox::Aura).starts_with("Wrath"));
    Ok(())
}

#[test]
fn import_of_the_other_game_is_an_error() -> TestResult {
    let mut section = PartySection::default();
    let err = import_party_buffs(&mut section, Game::Poe2, EXPORT)
        .err()
        .ok_or("wrong root")?;
    assert!(matches!(err, PartyImportError::WrongRoot { .. }));
    Ok(())
}

#[test]
fn document_reads_the_party_section() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="1"/><Party destination="Curse" append="true" ShowAdvanceTools="true">
        <ImportedBuffs name="Aura">
            Haste
100
        </ImportedBuffs>
        <ImportedBuffs name="Unknown">x</ImportedBuffs>
    </Party></PathOfBuilding>"#;
    let doc = BuildDocument::parse(xml)?;
    assert_eq!(doc.party.text(PartyBox::Aura), "Haste\n100");
    assert_eq!(
        doc.party.destination,
        PartyDestination::Box(PartyBox::Curse)
    );
    assert!(doc.party.append && doc.party.show_advanced_tools && doc.party.effects_enabled);
    assert!(doc.party.unmodelled.is_empty());
    Ok(())
}

#[test]
fn disabled_effects_give_no_buffs() -> TestResult {
    let mut section = imported()?;
    section.effects_enabled = false;
    assert_eq!(section.buffs(), PartyBuffs::default());
    Ok(())
}

#[test]
fn summary_lists_the_buffs_with_their_effect() -> TestResult {
    let section = imported()?;
    let buffs = section.buffs();
    assert_eq!(
        buffs.summary(PartyBox::Aura, ""),
        [
            "Wrath: 140%",
            "otherEffects:",
            "  BASE LightningMin: 9",
            "  BASE Multiplier:SigilOfPowerMaxStages: 4"
        ]
    );
    assert_eq!(buffs.summary(PartyBox::Curse, ""), ["Sniper's Mark: 110%"]);
    assert_eq!(
        buffs.summary(PartyBox::EnemyMods, section.text(PartyBox::EnemyMods)),
        ["ChaosResist: True BASE, ", "DamageTaken: True INC, "]
    );
    Ok(())
}
