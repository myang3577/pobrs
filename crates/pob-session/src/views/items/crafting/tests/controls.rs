use pob_build::{
    AltVariantControl, FoulbornMod, ItemControlsMeta, ItemRollableMod, VariantOption, VariantSlot,
};

use crate::views::items::crafting::controls::{range_lines, roll_percent, variant_selectors};

fn options(labels: &[&str]) -> Vec<VariantOption> {
    let labels: Vec<String> = labels.iter().map(|label| (*label).to_owned()).collect();
    VariantOption::list(&labels)
}

fn control(slot: u8, labels: &[&str], selected: u32) -> AltVariantControl {
    AltVariantControl {
        slot,
        selected: Some(selected),
        options: options(labels),
    }
}

fn controls() -> ItemControlsMeta {
    ItemControlsMeta {
        variant_options: options(&["Fire", "Cold"]),
        selected_variant: Some(1),
        has_alt_variants: true,
        has_base_variants: true,
        alt_variants: vec![
            control(1, &["Fire", "Cold"], 1),
            control(2, &["Fire", "Cold"], 2),
        ],
        base_variant: Some(control(0, &["Base A", "Base B"], 1)),
        version: Some(control(0, &["Pre 3.16.0", "Current"], 2)),
        ..ItemControlsMeta::default()
    }
}

#[test]
fn lists_the_version_base_primary_and_alternate_variant_drop_downs_in_order() {
    let selectors = variant_selectors(&controls());
    let found: Vec<(VariantSlot, &str, Option<u32>)> = selectors
        .iter()
        .map(|selector| (selector.slot, selector.label.as_str(), selector.selected))
        .collect();
    assert_eq!(
        found,
        [
            (VariantSlot::Version, "Item version", Some(2)),
            (VariantSlot::Base, "Base item variant", Some(1)),
            (VariantSlot::Primary, "Primary item variant", Some(1)),
            (VariantSlot::Alt(1), "Alt variant", Some(1)),
            (VariantSlot::Alt(2), "Alt variant 2", Some(2)),
        ]
    );
}

#[test]
fn hides_the_primary_variant_of_a_grouped_item_and_names_its_groups() {
    let grouped = ItemControlsMeta {
        uses_variant_groups: true,
        version: None,
        base_variant: None,
        ..controls()
    };
    let labels: Vec<String> = variant_selectors(&grouped)
        .into_iter()
        .map(|selector| selector.label)
        .collect();
    assert_eq!(labels, ["Variant Group 1", "Variant Group 2"]);
    assert_eq!(variant_selectors(&ItemControlsMeta::default()), Vec::new());
}

fn roll(line_id: usize, text: &str, range: f64) -> ItemRollableMod {
    ItemRollableMod {
        line_id,
        text: text.to_owned(),
        range,
        uses_legacy_mod_range: false,
        range_from_value: false,
    }
}

#[test]
fn lists_each_line_with_a_roll_or_a_foulborn_form_once() {
    let rolls = [
        roll(1, "+(40-80) to maximum Life", 0.5),
        roll(2, "+(10-20) to Strength", 0.25),
    ];
    let foulborn = [
        FoulbornMod {
            original: "+(10-20) to Strength".to_owned(),
            mutated: "+(30-40) to Dexterity".to_owned(),
            active: false,
        },
        FoulbornMod {
            original: "Gain 1 Rage on Hit".to_owned(),
            mutated: "Gain 5 Rage on Hit".to_owned(),
            active: true,
        },
    ];
    let lines = range_lines(&rolls, &foulborn);
    let labels: Vec<&str> = lines.iter().map(|line| line.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "+(40-80) to maximum Life",
            "+(10-20) to Strength",
            "Gain 5 Rage on Hit"
        ]
    );
    assert!(lines[0].foulborn.is_none());
    assert_eq!(lines[1].foulborn.as_ref().map(|(index, _)| *index), Some(0));
    assert_eq!(lines[1].roll.as_ref().map(|roll| roll.line_id), Some(2));
    assert!(lines[2].roll.is_none());
    assert!(
        (roll_percent(lines[1].roll.as_ref().map_or(0.0, |roll| roll.range)) - 25.0).abs() < 1e-9
    );
}
