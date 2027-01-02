//! Charm slots: the limit of six and the empty slots that equipped charms leave.

use crate::common::builders::{num, silver_charm};
use crate::common::eval_build;
use crate::common::real_data::eval_real;
use pob_poe2::calc::CalcOutput;
use serde_json::json;
use std::fmt::Write as _;

/// A build with Silver Charms in `slots`, each `(slot, active)`, and the custom modifier `mods`.
fn charms(slots: &[(&str, bool)], mods: &str) -> Result<CalcOutput, String> {
    let mut items = String::new();
    let mut set = String::new();
    for (id, (slot, active)) in (1..).zip(slots) {
        write!(
            items,
            "<Item id=\"{id}\">Rarity: NORMAL\nSilver Charm</Item>"
        )
        .map_err(|e| e.to_string())?;
        write!(
            set,
            r#"<Slot name="{slot}" itemId="{id}" active="{active}"/>"#
        )
        .map_err(|e| e.to_string())?;
    }
    let items =
        format!(r#"<Items activeItemSet="1">{items}<ItemSet id="1">{set}</ItemSet></Items>"#);
    let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
    eval_build(&json!([]), &json!([silver_charm()]), &items, "", &config)
}

#[test]
fn the_charm_limit_is_at_most_six() -> Result<(), String> {
    assert_eq!(num(&charms(&[], "+5 Charm Slots")?, "CharmLimit")?, 5.0);
    assert_eq!(num(&charms(&[], "+8 Charm Slots")?, "CharmLimit")?, 6.0);
    Ok(())
}

/// Upstream counts every equipped charm, also an inactive one, as a filled slot
/// (`CalcPerform.lua:2076-2082`).
#[test]
fn an_inactive_charm_fills_its_slot() -> Result<(), String> {
    let slots = [("Charm 1", true), ("Charm 2", false), ("Charm 5", false)];
    let out = charms(&slots, "+6 Charm Slots")?;
    assert_eq!(num(&out, "CharmLimit")?, 6.0);
    assert_eq!(num(&out, "EmptyCharms")?, 3.0);
    let full = charms(&slots, "+2 Charm Slots")?;
    assert_eq!(num(&full, "EmptyCharms")?, 0.0);
    Ok(())
}

/// Upstream keys `env.equippedCharms` and `env.charms` by item identity (`CalcSetup.lua:1488`,
/// `CalcPerform.lua:2077`), so two slots referencing the same charm item count as one equipped
/// charm regardless of activation.
#[test]
fn duplicate_charm_item_in_multiple_slots_counts_once() -> Result<(), String> {
    let eval_slots = |slots_xml: &str, mods: &str| -> Result<CalcOutput, String> {
        let items = format!(
            r#"<Items activeItemSet="1">
                <Item id="1">Rarity: NORMAL
Silver Charm</Item>
                <Item id="2">Rarity: NORMAL
Ruby Charm</Item>
                <ItemSet id="1">{slots_xml}</ItemSet>
            </Items>"#
        );
        let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
        eval_real("", &items, "", &config)
    };
    let base_fire = num(&eval_real("", "", "", "")?, "FireResist")?;

    let both_inactive = eval_slots(
        r#"<Slot name="Charm 1" itemId="1" active="false"/><Slot name="Charm 2" itemId="1" active="false"/>"#,
        "+3 Charm Slots",
    )?;
    assert_eq!(num(&both_inactive, "CharmLimit")?, 3.0);
    assert_eq!(num(&both_inactive, "EmptyCharms")?, 2.0);

    let mixed_active = eval_slots(
        r#"<Slot name="Charm 1" itemId="1" active="true"/><Slot name="Charm 2" itemId="1" active="false"/>"#,
        "+3 Charm Slots",
    )?;
    assert_eq!(num(&mixed_active, "EmptyCharms")?, 2.0);

    // Same active charm in slots 1 and 2 uses only one of the two active slots, so slot 3's Ruby
    // Charm still applies its +25% Fire Resistance.
    let both_active = eval_slots(
        r#"<Slot name="Charm 1" itemId="1" active="true"/><Slot name="Charm 2" itemId="1" active="true"/><Slot name="Charm 3" itemId="2" active="true"/>"#,
        "+2 Charm Slots",
    )?;
    assert_eq!(num(&both_active, "EmptyCharms")?, 0.0);
    assert_eq!(num(&both_active, "FireResist")? - base_fire, 25.0);

    let missing = eval_slots(
        r#"<Slot name="Charm 1" itemId="99" active="false"/>"#,
        "+3 Charm Slots",
    )?;
    assert_eq!(num(&missing, "EmptyCharms")?, 3.0);
    Ok(())
}

/// Upstream `TestItemsTab_spec.lua:19`: six active distinct charms with a Ruby Charm in slot six
/// add +25% Fire Resistance when capacity is capped at six, and drop the sixth charm when a
/// smaller belt reduces capacity to four.
#[test]
fn sixth_active_charm_applies_and_caps_at_six() -> Result<(), String> {
    let base_fire = num(&eval_real("", "", "", "")?, "FireResist")?;
    let charm_bases = [
        "Thawing Charm",
        "Staunching Charm",
        "Antidote Charm",
        "Dousing Charm",
        "Grounding Charm",
        "Ruby Charm",
    ];
    let eval_with_belt = |belt_slots: u32| -> Result<CalcOutput, String> {
        let mut items = format!(
            "<Item id=\"10\">Rarity: NORMAL\nRawhide Belt\nImplicits: 1\nHas {belt_slots} Charm Slots</Item>"
        );
        let mut set = String::from(r#"<Slot name="Belt" itemId="10"/>"#);
        for (index, base) in (1..).zip(charm_bases) {
            write!(items, "<Item id=\"{index}\">Rarity: NORMAL\n{base}</Item>")
                .map_err(|e| e.to_string())?;
            write!(
                set,
                r#"<Slot name="Charm {index}" itemId="{index}" active="true"/>"#
            )
            .map_err(|e| e.to_string())?;
        }
        let xml =
            format!(r#"<Items activeItemSet="1">{items}<ItemSet id="1">{set}</ItemSet></Items>"#);
        eval_real("", &xml, "", "")
    };

    let six = eval_with_belt(7)?;
    assert_eq!(num(&six, "CharmLimit")?, 6.0);
    assert_eq!(num(&six, "EmptyCharms")?, 0.0);
    assert_eq!(num(&six, "FireResist")? - base_fire, 25.0);

    let four = eval_with_belt(4)?;
    assert_eq!(num(&four, "CharmLimit")?, 4.0);
    assert_eq!(num(&four, "EmptyCharms")?, 0.0);
    assert_eq!(num(&four, "FireResist")?, base_fire);
    Ok(())
}

/// The empty slots count before the charm applies (`CalcPerform.lua:2026-2034`).
#[test]
fn charm_effect_grows_with_each_empty_slot() -> Result<(), String> {
    let fire = |mods: &str| -> Result<f64, String> {
        let items = r#"<Items activeItemSet="1">
                <Item id="1">Rarity: NORMAL
Ruby Charm</Item>
                <ItemSet id="1"><Slot name="Charm 1" itemId="1" active="true"/></ItemSet>
            </Items>"#;
        let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
        num(&eval_real("", items, "", &config)?, "FireResist")
    };
    let plain = fire("+3 Charm Slots")?;
    let line = "Charms applied to you have 20% increased Effect per empty Charm slot";
    // The Ruby Charm gives +25% and two slots are empty.
    assert_eq!(fire(&format!("+3 Charm Slots&#10;{line}"))? - plain, 10.0);
    Ok(())
}
