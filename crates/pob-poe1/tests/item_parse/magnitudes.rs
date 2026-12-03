//! Modifier magnitude lines scale matching mod lines (`Item.lua:1218-1320,1415-1480`).

use crate::parse;

/// The value scalars of the explicit lines, in order.
fn scalars(body: &str) -> Vec<f64> {
    parse(&format!("Crafted: true\n{body}"))
        .explicit_mods
        .iter()
        .map(|line| line.tags.value_scalar.unwrap_or(1.0))
        .collect()
}

#[test]
fn increased_magnitudes_scale_lines_with_the_tag() {
    let values = scalars(
        "{crafted}50% increased Explicit Life Modifier magnitudes\n\
         {tags:life}+40 to maximum Life\n{tags:attribute}+10 to Strength",
    );
    assert_eq!(values, [1.0, 1.5, 1.0]);
}

#[test]
fn reduced_magnitudes_lower_the_scalar() {
    let values = scalars(
        "{crafted}50% reduced Explicit Defence Modifier magnitudes\n\
         {tags:defences}+40 to Armour\n{tags:life}+10 to maximum Life",
    );
    assert_eq!(values, [1.0, 0.5, 1.0]);
}

#[test]
fn untagged_magnitude_scales_every_explicit_line() {
    let values = scalars(
        "{crafted}100% increased Explicit Modifier magnitudes\n\
         {tags:life}+40 to maximum Life\n{tags:attribute}+10 to Strength",
    );
    // An untagged magnitude line also matches itself, as upstream.
    assert_eq!(values, [2.0, 2.0, 2.0]);
}

#[test]
fn prefix_and_suffix_lines_are_matched_by_their_flag() {
    let values = scalars(
        "{crafted}50% increased Suffix Modifier magnitudes\n\
         {suffix}+40 to maximum Life\n{prefix}+10 to Strength",
    );
    assert_eq!(values, [1.0, 1.5, 1.0]);
}

#[test]
fn doubled_magnitudes_multiply_the_scalar() {
    let values = scalars(
        "{crafted}Explicit modifier magnitudes are doubled\n{tags:life}+40 to maximum Life",
    );
    assert_eq!(values, [2.0, 2.0]);
}

#[test]
fn granted_skill_lines_and_unscalable_lines_keep_their_values() {
    let values = scalars(
        "{crafted}100% increased Explicit Modifier magnitudes\n\
         {tags:skill}Grants Level 20 Summon Spectral Wolf\n\
         {tags:life}+40 to maximum Life - Unscalable Value",
    );
    assert_eq!(values, [2.0, 1.0, 1.0]);
}

#[test]
fn items_without_crafted_or_advanced_copy_are_not_scaled() {
    let item = parse("100% increased Explicit Modifier magnitudes\n+40 to maximum Life");
    assert_eq!(item.explicit_mods[1].tags.value_scalar, Some(1.0));
}
