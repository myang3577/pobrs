use super::{ItemDisplay, ResolvedBase};

/// The base type and the modifier texts of a unique item with `lines` after its title.
fn display(lines: &[&str], base: Option<ResolvedBase<'_>>) -> (Option<String>, Vec<String>) {
    let raw = ["Rarity: UNIQUE", "Title"]
        .iter()
        .chain(lines)
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let item = ItemDisplay::parse(&raw, base);
    (
        item.base_type,
        item.explicits.into_iter().map(|m| m.text).collect(),
    )
}

fn emblem_lines() -> Vec<String> {
    vec![
        "{variant:1}Topaz Ring".to_owned(),
        "{variant:2}Prismatic Ring".to_owned(),
    ]
}

fn emblem(extra: &[&str]) -> Vec<String> {
    let mut lines = vec!["Prismatic Ring".to_owned()];
    lines.extend(emblem_lines());
    lines.extend(
        [
            "Variant: Topaz Ring",
            "Variant: Prismatic Ring",
            "Variant: Endurance",
            "Variant: Frenzy",
            "Has Alt Variant: true",
            "Has Alt Variant Two: true",
            "Selected Alt Variant Two: 4",
            "{variant:1}+20 to Intelligence",
            "{variant:2}+20 to all Attributes",
            "{variant:3}5% increased Armour per Endurance Charge",
            "{variant:4}5% increased Evasion Rating per Frenzy Charge",
        ]
        .map(str::to_owned),
    );
    lines.extend(extra.iter().map(|line| (*line).to_owned()));
    lines
}

fn refs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

#[test]
fn shows_the_mods_of_the_primary_and_alternate_variants() {
    let base_lines = emblem_lines();
    let base = ResolvedBase {
        base_name: "Topaz Ring",
        base_lines: &base_lines,
    };
    let lines = emblem(&["Selected Variant: 1", "Selected Alt Variant: 3"]);
    assert_eq!(
        display(&refs(&lines), Some(base)).1,
        [
            "+20 to Intelligence",
            "5% increased Armour per Endurance Charge",
            "5% increased Evasion Rating per Frenzy Charge",
        ]
    );
}

#[test]
fn selects_the_last_variant_of_a_slot_without_a_selection() {
    let lines = emblem(&["Selected Variant: 2", "Selected Alt Variant Two: 3"]);
    assert!(
        display(&refs(&lines), None)
            .1
            .contains(&"5% increased Evasion Rating per Frenzy Charge".to_owned())
    );
}

#[test]
fn shows_the_resolved_base_and_no_base_line_for_each_text_source() {
    let bases = ["{variant:1}Coral Amulet", "{variant:2}Marble Amulet"];
    let variants = [
        "Variant: Pre 3.0.0",
        "Variant: Current",
        "Selected Variant: 1",
    ];
    let base_lines: Vec<String> = bases.map(str::to_owned).to_vec();
    let sources: [Vec<&str>; 3] = [
        [&["Marble Amulet"][..], &bases, &variants].concat(),
        [&["Marble Amulet"][..], &variants, &bases].concat(),
        [&["Marble Amulet", "Corrupted"][..], &bases, &variants].concat(),
    ];
    for mut lines in sources {
        lines.push("+50 to maximum Life");
        let base = ResolvedBase {
            base_name: "Coral Amulet",
            base_lines: &base_lines,
        };
        assert_eq!(
            display(&lines, Some(base)),
            (
                Some("Coral Amulet".to_owned()),
                vec!["+50 to maximum Life".to_owned()]
            )
        );
    }
}

#[test]
fn keeps_the_base_of_a_draft_that_is_the_text_of_another_item() {
    let base_lines = emblem_lines();
    let base = ResolvedBase {
        base_name: "Topaz Ring",
        base_lines: &base_lines,
    };
    assert_eq!(
        display(&["Iron Ring", "+5 to Strength"], Some(base)),
        (
            Some("Iron Ring".to_owned()),
            vec!["+5 to Strength".to_owned()]
        )
    );
}

#[test]
fn shows_the_selected_version_and_the_variant_of_each_group() {
    let flight = [
        "Onyx Amulet",
        "Version: Pre 3.23.0",
        "Version: Current",
        "Variant: Absolution",
        "Variant: Ambush",
        "{variant:1}{group:1}+3 to Level of all Absolution Gems",
        "{variant:2}{group:1}+3 to Level of all Ambush Gems",
        "{version:1}10% increased Reservation Efficiency of Skills",
        "{version:2}5% increased Reservation Efficiency of Skills",
    ];
    assert_eq!(
        display(&flight, None).1,
        [
            "+3 to Level of all Absolution Gems",
            "5% increased Reservation Efficiency of Skills",
        ]
    );
    let selected = [
        &flight[..],
        &["Selected Version: 1", "Selected Variant Group: 1 = 2"],
    ]
    .concat();
    assert_eq!(
        display(&selected, None).1,
        [
            "+3 to Level of all Ambush Gems",
            "10% increased Reservation Efficiency of Skills",
        ]
    );
}
