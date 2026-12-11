//! Items that disable the slots of other items.

use serde_json::json;

use crate::common::builders::num;
use crate::common::eval_build;

/// Strength of a character with the rings, one line for each.
fn strength(rings: [&str; 2], config: &str) -> Result<f64, String> {
    let ring = |id: u32, line: &str| {
        format!("<Item id=\"{id}\">Rarity: RARE\nTest\nRing\nImplicits: 0\n{line}</Item>")
    };
    let items = format!(
        "<Items activeItemSet=\"1\">{}{}<ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/>\
         <Slot name=\"Ring 2\" itemId=\"2\"/></ItemSet></Items>",
        ring(1, rings[0]),
        ring(2, rings[1])
    );
    num(
        &eval_build(&json!([]), &json!([]), &items, "", config)?,
        "Str",
    )
}

#[test]
fn ring_can_disable_the_other_ring() -> Result<(), String> {
    assert_eq!(strength(["", "+10 to Strength"], "")?, 17.0);
    assert_eq!(
        strength(["Can't use other Rings", "+10 to Strength"], "")?,
        7.0
    );
    let ignore = r#"<Input name="ignoreItemDisablers" boolean="true"/>"#;
    assert_eq!(
        strength(["Can't use other Rings", "+10 to Strength"], ignore)?,
        17.0
    );
    Ok(())
}
