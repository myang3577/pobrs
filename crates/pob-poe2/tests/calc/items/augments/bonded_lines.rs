//! Bonded lines of an item without socketed augments.

use pob_core::build_xml::{ModRange, RawItem};
use pob_poe2::calc::build_planner_item_text;
use serde_json::json;

use super::charms_and_runes::{plain_base, rune_data};

#[test]
fn an_item_without_augments_has_no_bonded_lines_with_saved_rolls() -> Result<(), String> {
    let bases = json!([plain_base("Fine Belt", "Belt", &["belt"])]);
    let data = serde_json::from_value(rune_data(&bases, &[])).map_err(|err| err.to_string())?;
    // Upstream skips a `Bonded:` rune line when it parses the item, and only the rebuild of the
    // lines of socketed augments adds it again (`Item.lua:1178-1181`).
    let raw = RawItem {
        text: "Rarity: RARE\nTest Belt\nFine Belt\nImplicits: 3\n\
            {enchant}{rune}53% increased Energy Shield Recharge Rate\n\
            {enchant}{rune}Bonded: Gain additional Stun Threshold equal to 89% of maximum Energy Shield\n\
            Has 2 Charm Slots\n\
            +(10-20) to maximum Life"
            .to_owned(),
        mod_ranges: vec![ModRange { id: 3, range: 0.5 }],
        ..RawItem::default()
    };
    let text = build_planner_item_text(&raw, &data, crate::shipped_parser());
    assert!(
        text.contains("53% increased Energy Shield Recharge Rate"),
        "{text}"
    );
    assert!(!text.contains("Bonded"), "{text}");
    Ok(())
}
