//! Modifiers that the options of a config set add.

use pob_core::build_xml::{BuildDocument, ConfigInput, ConfigSet};
use pob_core::mod_db::{Mod, ModType, ModValue};
use pob_data_gen::constants::StatModTemplate;
use pob_data_gen::game_data::{ConfigMods, ConfigSection, config_mods, config_with_defaults};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn effect(name: &str, amount: &Value) -> Value {
    json!({"enemy": false, "replaces": false, "source": "Config", "amount": amount,
        "requires": null, "modifier": {"name": name, "mod_type": "BASE", "value": null,
            "flags": 0, "keyword_flags": 0, "tags": []}})
}

fn option(name: &str, kind: &str, effects: &Value) -> Value {
    json!({"id": name, "name": name, "label": name, "kind": kind, "choices": [],
        "default": null, "placeholder": null, "tooltip": null, "visibility": [], "implies": [],
        "hide_if_invalid": false, "show_all": "everywhere", "zero_applies": false, "has_apply": true,
        "effects": effects})
}

fn sections(options: &[Value]) -> Result<Vec<ConfigSection>, serde_json::Error> {
    serde_json::from_value(json!([{"name": "Section", "headings": [], "options": options}]))
}

fn convert(template: &StatModTemplate, number: f64) -> Option<Mod> {
    let value = match &template.value {
        Value::Bool(flag) => ModValue::Bool(*flag),
        _ => ModValue::Number(number),
    };
    let kind = ModType::from_pob_name(&template.mod_type)?;
    Some(Mod::new(&template.name, kind, value))
}

/// The modifiers of a config set with the XML `inputs`.
fn mods_of(inputs: &str, options: &[Value]) -> Result<ConfigMods, Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(&format!(
        "<PathOfBuilding><Build/><Config><ConfigSet id=\"1\">{inputs}</ConfigSet></Config>\
         </PathOfBuilding>"
    ))?;
    let sections = sections(options)?;
    let set = config_with_defaults(doc.active_config(), &sections).ok_or("no config set")?;
    Ok(config_mods(
        &set,
        &sections,
        |name| name == "calculated",
        convert,
    ))
}

fn numbers(mods: &[Mod]) -> Vec<(&str, Option<f64>)> {
    mods.iter()
        .map(|m| (m.name.as_str(), m.value.as_number()))
        .collect()
}

#[test]
fn a_number_scales_within_its_limits() -> TestResult {
    let amount = json!({"input": "count", "scale": 2.0, "offset": -1.0, "max": 5.0});
    let options = [option(
        "count",
        "count",
        &json!([effect("Stacks", &amount)]),
    )];
    let input = |n: f64| format!("<Input name=\"count\" number=\"{n}\"/>");
    let two = mods_of(&input(2.0), &options)?;
    assert_eq!(numbers(&two.player), [("Stacks", Some(3.0))]);
    let many = mods_of(&input(10.0), &options)?;
    assert_eq!(numbers(&many.player), [("Stacks", Some(5.0))]);
    Ok(())
}

#[test]
fn a_number_applies_a_modifier_only_within_its_range() -> TestResult {
    let amount = json!({"input": "seconds", "scale": 0.0, "offset": 1.0, "to": 3.0});
    let options = [option(
        "seconds",
        "count",
        &json!([effect("Recently", &amount)]),
    )];
    let input = |n: f64| format!("<Input name=\"seconds\" number=\"{n}\"/>");
    assert_eq!(mods_of(&input(3.0), &options)?.player.len(), 1);
    assert_eq!(mods_of(&input(4.0), &options)?.player, []);
    Ok(())
}

#[test]
fn zero_stands_for_the_placeholder_unless_the_option_applies_it() -> TestResult {
    let amount = json!({"input": "count", "scale": 1.0, "offset": 0.0});
    let mut count = option("count", "count", &json!([effect("Stacks", &amount)]));
    count["placeholder"] = json!(7);
    let zero = "<Input name=\"count\" number=\"0\"/>";
    let placeholder = mods_of(zero, &[count.clone()])?;
    assert_eq!(numbers(&placeholder.player), [("Stacks", Some(7.0))]);
    count["zero_applies"] = json!(true);
    let applied = mods_of(zero, &[count])?;
    assert_eq!(numbers(&applied.player), [("Stacks", Some(0.0))]);
    Ok(())
}

#[test]
fn a_number_that_an_older_build_saved_as_a_checkbox_is_one() -> TestResult {
    let amount = json!({"input": "seconds", "scale": 1.0, "offset": 0.0});
    let options = [option(
        "seconds",
        "count",
        &json!([effect("Seconds", &amount)]),
    )];
    let mods = mods_of("<Input name=\"seconds\" boolean=\"true\"/>", &options)?;
    assert_eq!(numbers(&mods.player), [("Seconds", Some(1.0))]);
    Ok(())
}

#[test]
fn a_list_applies_its_default_or_the_selected_choice() -> TestResult {
    let mut list = option("list", "list", &json!([]));
    let choice = |value: &str, name: &str| {
        json!({"label": value, "value": value, "tooltip": null,
            "effects": [effect(name, &Value::Null)]})
    };
    list["default"] = json!("ONE");
    list["choices"] = json!([choice("ONE", "First"), choice("TWO\n\tLINES", "Second")]);
    let options = [list];
    assert_eq!(
        numbers(&mods_of("", &options)?.player),
        [("First", Some(0.0))]
    );
    let second = mods_of("<Input name=\"list\" string=\"TWO  LINES\"/>", &options)?;
    assert_eq!(numbers(&second.player), [("Second", Some(0.0))]);
    Ok(())
}

#[test]
fn a_choice_of_another_list_gates_an_effect() -> TestResult {
    let mut gated = effect("Gated", &Value::Null);
    gated["requires"] = json!({"name": "tier", "value": "LOW"});
    let mut tier = option("tier", "list", &json!([]));
    tier["choices"] = json!([
        {"label": "", "value": "HIGH", "tooltip": null, "effects": []},
        {"label": "", "value": "LOW", "tooltip": null, "effects": []}
    ]);
    let options = [option("check", "check", &json!([gated])), tier];
    let check = "<Input name=\"check\" boolean=\"true\"/>";
    assert_eq!(mods_of(check, &options)?.player, []);
    let low = format!("{check}<Input name=\"tier\" string=\"LOW\"/>");
    assert_eq!(mods_of(&low, &options)?.player.len(), 1);
    Ok(())
}

#[test]
fn a_false_flag_removes_the_modifier_that_it_replaces() -> TestResult {
    let flag = |value: bool, replaces: bool| {
        json!({"enemy": true, "replaces": replaces, "source": "ArmourBreak", "amount": null,
            "requires": null, "modifier": {"name": "Broken", "mod_type": "FLAG", "value": value,
                "flags": 0, "keyword_flags": 0, "tags": []}})
    };
    let options = [
        option("broken", "check", &json!([flag(true, false)])),
        option("partly", "check", &json!([flag(false, true)])),
    ];
    let broken = "<Input name=\"broken\" boolean=\"true\"/>";
    assert_eq!(mods_of(broken, &options)?.enemy.len(), 1);
    let both = format!("{broken}<Input name=\"partly\" boolean=\"true\"/>");
    assert_eq!(mods_of(&both, &options)?.enemy, []);
    Ok(())
}

#[test]
fn the_engine_calculates_some_options() -> TestResult {
    let options = [option(
        "calculated",
        "check",
        &json!([effect("Stat", &Value::Null)]),
    )];
    let mods = mods_of("<Input name=\"calculated\" boolean=\"true\"/>", &options)?;
    assert_eq!(mods, ConfigMods::default());
    Ok(())
}

#[test]
fn the_build_element_keeps_its_bandit_over_the_default() -> TestResult {
    let mut bandit = option("bandit", "list", &json!([]));
    bandit["default"] = json!("None");
    let sections = sections(&[bandit])?;
    let set: Option<&ConfigSet> = None;
    let with_defaults = config_with_defaults(set, &sections).ok_or("no config set")?;
    let names: Vec<_> = with_defaults.inputs.iter().map(ConfigInput::name).collect();
    assert_eq!(names, Vec::<&str>::new());
    Ok(())
}
