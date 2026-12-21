//! The modifier of the attribute requirements of equipment.

use crate::common::builders::num;
use crate::common::eval_build;
use serde_json::json;

#[test]
fn equipment_has_no_attribute_requirements_zeroes_item_req_multiplier() -> Result<(), String> {
    let config = r#"<Input name="customMods" string="Equipment has no Attribute Requirements"/>"#;
    let out = eval_build(&json!([]), &json!([]), "", "", config)?;
    assert_eq!(num(&out, "GlobalItemAttributeRequirements")?, 0.0);
    Ok(())
}
