//! The tooltips of the remove buttons, the `A` and `S` buttons of a gem box, and the
//! `Socketed in:` slot options.

use gpui::{Modifiers, MouseButton, TestAppContext};
use pob_build::ImportTarget;

use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};

const GROUP_XML: &str = r#"<PathOfBuilding><Build level="90" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Items activeItemSet="1"><Item id="1">Rarity: RARE
Doom Crown
Hubris Circlet
+50 to maximum Life</Item><ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet></Items><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" slot="Helmet"><Gem nameSpec="Fireball" level="20" quality="0" enabled="true" count="1"/></Skill></SkillSet></Skills></PathOfBuilding>"#;

fn open_skills_shell<'a>(name: &str, cx: &'a mut TestAppContext) -> Option<TestShell<'a>> {
    let shell = open_test_shell(name, (1512., 827.), cx)?;
    shell.session.update(shell.cx, |session, cx| {
        session.import_build(GROUP_XML.to_owned(), ImportTarget::New, None, cx);
    });
    shell.cx.run_until_parked();
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Skills, cx));
    shell.cx.run_until_parked();
    Some(shell)
}

#[gpui::test]
fn the_remove_and_gem_kind_buttons_tell_what_they_do(cx: &mut TestAppContext) {
    let Some(mut shell) = open_skills_shell("skills_tooltips", cx) else {
        return;
    };

    shell.rest_on("skills-gem-remove-0");
    assert!(shell.cx.debug_bounds("tooltip-Remove this gem.").is_some());
    shell.rest_on("imbued-remove-0");
    assert!(
        shell
            .cx
            .debug_bounds("tooltip-Remove this imbued support.")
            .is_some()
    );

    // The A and S buttons show while the pointer is on the box.
    shell.rest_on("gem-select-slot-1");
    shell.rest_on("gem-kind-A-slot-1");
    assert!(
        shell
            .cx
            .debug_bounds("tooltip-Only show Active gems")
            .is_some()
    );
    shell.rest_on("gem-kind-S-slot-1");
    assert!(
        shell
            .cx
            .debug_bounds("tooltip-Only show Support gems")
            .is_some()
    );
}

#[gpui::test]
fn socketed_in_options_show_equipped_item_or_empty_tooltip(cx: &mut TestAppContext) {
    let Some(shell) = open_skills_shell("skills_socketed_in_tooltip", cx) else {
        return;
    };

    let bounds = shell.cx.debug_bounds("skills-group-slot");
    assert!(bounds.is_some(), "Socketed in dropdown renders");
    if let Some(bounds) = bounds {
        shell.cx.simulate_click(bounds.center(), Modifiers::none());
    }
    shell.cx.run_until_parked();

    // Opening on Helmet shows the equipped Hubris Circlet item card.
    assert!(
        shell
            .cx
            .debug_bounds("item-card-base-Hubris Circlet")
            .is_some(),
        "equipped Helmet option shows its item card"
    );

    // Moving down to Body Armour (empty slot) shows the empty-slot tooltip.
    shell.cx.simulate_keystrokes("down");
    shell.cx.run_until_parked();
    assert!(
        shell.cx.debug_bounds("socketed-in-empty-tooltip").is_some(),
        "unequipped slot option shows empty-slot message"
    );

    // Jumping to None (first option) shows the general Socketed in help tooltip.
    shell.cx.simulate_keystrokes("home");
    shell.cx.run_until_parked();
    assert!(
        shell.cx.debug_bounds("socketed-in-help-tooltip").is_some(),
        "None option shows Socketed in help tooltip"
    );

    // Dismiss the popup cleanly.
    shell.cx.simulate_mouse_down(
        gpui::point(gpui::px(5.), gpui::px(5.)),
        MouseButton::Left,
        Modifiers::none(),
    );
}
