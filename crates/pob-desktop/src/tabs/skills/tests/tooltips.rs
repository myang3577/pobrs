//! The tooltips of the remove buttons, the `A` and `S` buttons of a gem box, and the
//! `Socketed in:` slot options.

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_fixtures::{desktop_game_data, desktop_tree, item_base};
use serde_json::json;

use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};
use crate::tabs::test_support::{new_fixture, open_shell};

const GROUP_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Items activeItemSet="1"><Item id="1">Rarity: RARE
Doom Crown
Hubris Circlet
+50 to maximum Life</Item><ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet></Items><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" slot="Helmet"><Gem nameSpec="Fireball" level="20" quality="0" enabled="true" count="1"/></Skill></SkillSet></Skills></PathOfBuilding>"#;

/// A Precursor's Emblem in Ring 1 on its `Topaz Ring` variant. The base line of the text is
/// `Prismatic Ring`, so only the resolved base shows the variant base.
const EMBLEM_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Items activeItemSet="1"><Item id="1">Rarity: UNIQUE
Precursor's Emblem
Prismatic Ring
Variant: Topaz Ring
Variant: Prismatic Ring
Selected Variant: 1
{variant:1}Topaz Ring
{variant:2}Prismatic Ring
Implicits: 0
+10 to maximum Life</Item><ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet></Items><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" slot="Ring 1"><Gem nameSpec="Fireball" level="20" quality="0" enabled="true" count="1"/></Skill></SkillSet></Skills></PathOfBuilding>"#;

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

fn open_socketed_in(visual: &mut VisualTestContext) {
    let bounds = visual.debug_bounds("skills-group-slot");
    assert!(bounds.is_some(), "Socketed in dropdown renders");
    if let Some(bounds) = bounds {
        visual.simulate_click(bounds.center(), Modifiers::none());
    }
    visual.run_until_parked();
}

#[gpui::test]
fn socketed_in_options_show_equipped_item_or_empty_tooltip(cx: &mut TestAppContext) {
    let Some(shell) = open_skills_shell("skills_socketed_in_tooltip", cx) else {
        return;
    };

    open_socketed_in(shell.cx);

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

#[gpui::test]
fn socketed_in_item_card_shows_the_variant_base(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("skills_socketed_in_variant_base") else {
        return;
    };
    let tags = ["ring", "default"];
    let bases = ["Topaz Ring", "Prismatic Ring"].map(|name| item_base(name, "Ring", &tags));
    let data = desktop_game_data(Game::Poe1).and_then(|mut data| {
        data.bases = serde_json::from_value(json!(bases))?;
        Ok(data)
    });
    assert!(data.is_ok(), "PoE 1 data with ring bases");
    let tree = desktop_tree(Game::Poe1);
    assert!(tree.is_ok(), "PoE 1 fixture tree");
    let (Ok(data), Ok(tree)) = (data, tree) else {
        return;
    };
    let data_dir = fixture.root().join("data");
    assert!(
        fixture
            .write_game_data_with_tree("data", &tree, &data)
            .is_ok()
    );
    assert!(fixture.write_game_data(Game::Poe2, "data").is_ok());

    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    session.update(visual, |session, cx| {
        session.import_build(EMBLEM_XML.to_owned(), ImportTarget::New, None, cx);
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    visual.run_until_parked();
    open_socketed_in(visual);

    assert!(
        visual.debug_bounds("item-card-base-Topaz Ring").is_some(),
        "Ring 1 option shows the base of the selected variant"
    );
    assert!(
        visual
            .debug_bounds("item-card-base-Prismatic Ring")
            .is_none(),
        "Ring 1 option does not show the base line of the text"
    );
}
