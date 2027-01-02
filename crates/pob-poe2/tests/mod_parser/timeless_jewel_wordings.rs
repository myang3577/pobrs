//! Lines of desecrated timeless jewels.

use pob_core::mod_db::{ModType, ModValue};

use crate::single;

#[test]
fn a_desecrated_line_names_the_notable_that_a_conquered_one_becomes() {
    let modifier = single("One Conquered Notable Passive Skill becomes Kingslayer");
    assert_eq!(modifier.name, "ConqueredNotableOverride");
    assert_eq!(modifier.mod_type, ModType::List);
    assert_eq!(modifier.value, ModValue::Text("kingslayer".to_owned()));
}
