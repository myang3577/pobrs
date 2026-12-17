//! The names that assistive technology reads for the fields of the Configuration tab.

use gpui::TestAppContext;
use pob_fixtures::DesktopFixture;

use super::{Config, open_config};

fn a11y_tree(config: &mut Config<'_>) -> String {
    assert!(config.cx.refresh().is_ok());
    config
        .cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
}

/// Whether a text field of `tree` has the name `label`.
fn names(tree: &str, label: &str) -> bool {
    let label = format!("\"label\": \"{label}\"");
    tree.split("\"aria\": {").skip(1).any(|node| {
        let node = node.split('}').next().unwrap_or_default();
        node.contains("\"role\": \"TextInput\"") && node.contains(&label)
    })
}

#[gpui::test]
fn fields_are_named_after_their_option_and_group(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_a11y") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.cx.simulate_accessibility_activation();
    let tree = a11y_tree(&mut config);
    // The fixture data names each option by its input.
    assert!(names(&tree, "conditionStationary"), "a number field");
    assert!(names(&tree, "Group 1 title"));
    assert!(names(&tree, "Default modifiers"));

    config.click("custom-mod-add-group");
    config.click("custom-mod-title-0");
    config.type_text("Core");
    let tree = a11y_tree(&mut config);
    assert!(names(&tree, "Core modifiers"));
    assert!(names(&tree, "Group 2 title"));
    assert!(names(&tree, "Group 2 modifiers"));

    config.click("custom-mod-delete-0");
    let tree = a11y_tree(&mut config);
    assert!(names(&tree, "Group 1 title"));
    assert!(names(&tree, "Group 2 modifiers"));
    assert!(!names(&tree, "Group 2 title"));
}
