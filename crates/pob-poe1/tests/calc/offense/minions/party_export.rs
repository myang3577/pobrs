//! The buffs, auras, and aura debuffs of minion skills that the build exports for its party
//! members (`buffExports`, `CalcPerform.lua:2910-2914, 2989-2997, 3060-3066`).

use pob_core::build_xml::{ExportedBuff, PartyExports};
use serde_json::{Value, json};

use super::fixtures::{SUMMON_GROUP, World, ZERO_ENEMY_MITIGATION, group, modifier};
use crate::calc::fixtures::START_NODE;
use crate::{Spec, TestResult};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// A world whose minion `minion`, named Frozen Cannibal, also has the skill `Minion Cry` (id
/// `MinionCry`) with the skill data `data`, which gives `given`.
fn world(minion: &str, data: &[&str], given: Value) -> Res<World> {
    let mut world = World::new()?;
    // Copies of the test minion take its name.
    world.minion("TestMinion", json!({"name": "Frozen Cannibal"}));
    world.with_cry(minion, data, given);
    world.skill("MinionCry", json!({"name": "Minion Cry"}));
    Ok(world)
}

/// What the build with the skill groups `groups` exports.
fn exported(world: &World, groups: &str, specters: &[&str]) -> Res<PartyExports> {
    let spec = Spec {
        config: &ZERO_ENEMY_MITIGATION,
        groups,
        party: r#"<Import exportParty="true"/>"#,
        ..Spec::default()
    };
    let out = world.run_edited(&spec, &[START_NODE], |doc| {
        doc.meta.specters = specters.iter().map(|id| (*id).to_owned()).collect();
    })?;
    out.party_exports.ok_or_else(|| "no export".into())
}

fn exports(data: &[&str], given: Value) -> Res<PartyExports> {
    exported(&world("TestMinion", data, given)?, SUMMON_GROUP, &[])
}

fn effect(name: &str, value: f64, effect_type: &str) -> Value {
    let tags = json!([{"type": "GlobalEffect", "effectType": effect_type}]);
    modifier(name, "BASE", &json!(value), &tags)
}

/// The export of one modifier at 100% effect. The source is upstream's `Skill:<id>`.
fn one_line(name: &str, value: f64, effect_type: &str) -> ExportedBuff {
    ExportedBuff {
        effect_mult: 1.0,
        is_mark: false,
        mods: vec![format!(
            "{value}|Skill:MinionCry|{name}|BASE|-|-|type=GlobalEffect/effectType={effect_type}"
        )],
    }
}

#[test]
fn a_minion_buff_for_allies_is_an_other_effect() -> TestResult {
    let shared = exports(&["enable", "buffAllies"], effect("Armour", 40.0, "Buff"))?;
    assert_eq!(
        shared.other_effects.get("Minion Cry"),
        Some(&one_line("Armour", 40.0, "Buff"))
    );
    // A buff that only the minions get is not exported.
    let own = exports(&["enable", "buffMinions"], effect("Armour", 40.0, "Buff"))?;
    assert!(own.other_effects.is_empty());
    Ok(())
}

#[test]
fn a_minion_aura_is_exported_as_an_aura() -> TestResult {
    let out = exports(&["enable"], effect("Armour", 40.0, "Aura"))?;
    assert_eq!(
        out.auras.get("Minion Cry"),
        Some(&one_line("Armour", 40.0, "Aura"))
    );
    Ok(())
}

#[test]
fn a_minion_aura_debuff_is_exported_with_the_auras() -> TestResult {
    let out = exports(&[], effect("PhysicalDamageTaken", 10.0, "AuraDebuff"))?;
    assert_eq!(
        out.auras.get("Minion Cry"),
        Some(&one_line("PhysicalDamageTaken", 10.0, "AuraDebuff"))
    );
    Ok(())
}

/// `setSpectreSource` gives the modifiers of the aura of a specter the source
/// `Spectre:<aura> - <minion>`.
#[test]
fn the_aura_of_a_specter_has_the_specter_source() -> TestResult {
    let mut world = world("TestSpectre", &["enable"], effect("Armour", 40.0, "Aura"))?;
    world.raise_specter_skill("RaiseTestSpectre");
    let out = exported(&world, &group("RaiseTestSpectre", "", ""), &["TestSpectre"])?;
    let line =
        "40|Spectre:Minion Cry - Frozen Cannibal|Armour|BASE|-|-|type=GlobalEffect/effectType=Aura";
    assert_eq!(
        out.auras.get("Minion Cry").map(|aura| aura.mods.as_slice()),
        Some([line.to_owned()].as_slice())
    );
    Ok(())
}
