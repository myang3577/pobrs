//! Conditions and curses on the player (`doActorMisc` and `ExtraCurse` in `CalcPerform.lua`).

use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use crate::{Node, Spec, TestResult, data, run};

use crate::calc::ailments::skitterbot_bundle;
use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, assert_close, eval_bundle, group};

type Output = Result<Poe1CalcOutput, Box<dyn std::error::Error>>;

const NODE: Node = Node(
    2,
    "Defences",
    "notable",
    &["+1000 to Evasion Rating", "+100% to Fire Resistance"],
);

fn with_config(config: &[&str]) -> Output {
    let spec = Spec {
        config,
        nodes: &[2],
        ..Spec::default()
    };
    run(&spec, &[START_NODE, NODE])
}

#[test]
fn blind_lowers_the_evasion_of_the_player() -> TestResult {
    let plain = with_config(&[])?.stat("Evasion");
    let blind = with_config(&[r#"<Input name="conditionBlinded" boolean="true"/>"#])?;
    assert_close(blind.stat("Evasion"), (plain * 0.8).round());
    Ok(())
}

#[test]
fn freeze_slows_the_player() -> TestResult {
    let frozen = with_config(&[r#"<Input name="conditionFrozen" boolean="true"/>"#])?;
    assert_close(frozen.stat("ActionSpeedMod"), 0.3);
    Ok(())
}

#[test]
fn each_mana_burn_stack_removes_one_percent_of_mana() -> TestResult {
    let burning = with_config(&[r#"<Input name="multiplierManaBurnStacks" number="5"/>"#])?;
    assert_close(
        burning.stat("ManaDegen"),
        (burning.stat("Mana") * 0.05).max(5.0),
    );
    Ok(())
}

/// Fire resistance before its maximum, with Elemental Weakness (10% less) on the player.
fn cursed_fire_resistance(config: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let curse = SkillSpec {
        id: "ElementalWeakness",
        is_support: false,
        types: &["Spell", "AppliesCurse"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "curse_fire_resistance",
        vals: [-10.0, -10.0],
        mod_name: "FireResist",
        mod_type: "BASE",
        mod_val: Value::Null,
        kw_flags: 0,
        tags: json!([{"type": "GlobalEffect", "effectType": "Curse"}]),
    };
    add_skill(&mut bundle, &curse)?;
    let spec = Spec {
        config,
        nodes: &[2],
        ..Spec::default()
    };
    Ok(eval_bundle(&spec, &[START_NODE, NODE], &bundle)?.stat("FireResistTotal"))
}

#[test]
fn a_configured_curse_affects_the_player_unless_immune() -> TestResult {
    let cursed = r#"<Input name="playerCursedWithElementalWeakness" number="1"/>"#;
    let immune = r#"<Input name="conditionCanBeCurseImmune" boolean="true"/>"#;
    let plain = cursed_fire_resistance(&[])?;
    assert_close(cursed_fire_resistance(&[cursed])?, plain - 10.0);
    assert_close(cursed_fire_resistance(&[cursed, immune])?, plain);
    Ok(())
}

#[test]
fn skitterbots_that_affect_the_player_chill_and_shock_it() -> TestResult {
    let bundle = skitterbot_bundle()?;
    let groups = group(&["Summon Skitterbots"]);
    let affected = |lines: &'static [&'static str]| -> Output {
        let spec = Spec {
            groups: &groups,
            nodes: &[2],
            ..Spec::default()
        };
        eval_bundle(
            &spec,
            &[START_NODE, Node(2, "Belt", "normal", lines)],
            &bundle,
        )
    };
    let out = affected(&["Summoned Skitterbots' Auras affect you as well as Enemies"])?;
    assert_close(out.stat("ActionSpeedMod"), 0.9);
    assert_close(out.stat("AttackTakenHitMult"), 1.15);
    let reversed = affected(&[
        "Summoned Skitterbots' Auras affect you as well as Enemies",
        "The Effect of Chill on you is reversed",
    ])?;
    assert_close(reversed.stat("ActionSpeedMod"), 1.1);
    Ok(())
}
