//! Charm slots: the limit of six and the empty slots that equipped charms leave.

use crate::common::builders::{num, silver_charm};
use crate::common::eval_build;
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
