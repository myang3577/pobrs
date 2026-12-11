//! Zero inputs and placeholders of `count` and `countAllowZero` config options.

use super::view::ConfigView;
use pob_core::build_xml::{ConfigInput, ConfigSet, Unmodelled};

fn number(name: &str, value: f64) -> ConfigInput {
    ConfigInput::Number {
        name: name.to_owned(),
        value,
    }
}

fn view(input: f64, placeholder: f64, name: &str) -> ConfigView {
    ConfigView::new(Some(&ConfigSet {
        id: 1,
        title: None,
        inputs: vec![number(name, input)],
        placeholders: vec![number(name, placeholder)],
        custom_modifier_blocks: Vec::new(),
        unmodelled: Unmodelled::default(),
    }))
}

#[test]
fn zero_count_input_applies_the_placeholder() {
    let name = "multiplierDifferentGrenadeFired";
    assert_eq!(view(0.0, 3.0, name).number(name), Some(3.0));
    assert_eq!(view(2.0, 3.0, name).number(name), Some(2.0));
}

#[test]
fn zero_count_allow_zero_input_is_kept() {
    let name = "multiplierWitheredStackCountSelf";
    assert_eq!(view(0.0, 15.0, name).number(name), Some(0.0));
    assert_eq!(view(4.0, 15.0, name).number(name), Some(4.0));
    let missing = ConfigView::new(Some(&ConfigSet {
        id: 1,
        title: None,
        inputs: Vec::new(),
        placeholders: vec![number(name, 15.0)],
        custom_modifier_blocks: Vec::new(),
        unmodelled: Unmodelled::default(),
    }));
    assert_eq!(missing.number(name), Some(15.0));
}

fn only_input(name: &str, value: f64) -> ConfigView {
    ConfigView::new(Some(&ConfigSet {
        id: 1,
        title: None,
        inputs: vec![number(name, value)],
        placeholders: Vec::new(),
        custom_modifier_blocks: Vec::new(),
        unmodelled: Unmodelled::default(),
    }))
}

fn only_placeholder(name: &str, value: f64) -> ConfigView {
    ConfigView::new(Some(&ConfigSet {
        id: 1,
        title: None,
        inputs: Vec::new(),
        placeholders: vec![number(name, value)],
        custom_modifier_blocks: Vec::new(),
        unmodelled: Unmodelled::default(),
    }))
}

#[test]
fn zero_count_input_without_a_placeholder_does_not_apply() {
    let name = "multiplierSummonedMinion";
    assert_eq!(only_input(name, 0.0).number(name), None);
    assert_eq!(view(0.0, 0.0, name).number(name), None);
    assert_eq!(only_input(name, 2.0).number(name), Some(2.0));
}

#[test]
fn sigil_of_power_stages_keep_a_zero_input_or_placeholder() {
    let name = "sigilOfPowerStages";
    assert_eq!(only_placeholder(name, 0.0).number(name), Some(0.0));
    assert_eq!(only_placeholder(name, 3.0).number(name), Some(3.0));
    assert_eq!(view(0.0, 3.0, name).number(name), Some(0.0));
    assert_eq!(only_input(name, 2.0).number(name), Some(2.0));
}
