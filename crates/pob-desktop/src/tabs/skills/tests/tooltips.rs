//! The tooltips of the remove buttons and of the `A` and `S` buttons of a gem box.

use gpui::TestAppContext;
use pob_build::ImportTarget;

use crate::tabs::TabId;
use crate::tabs::test_shell::open_test_shell;

const GROUP_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" slot="Helmet"><Gem nameSpec="Fireball" level="20" quality="0" enabled="true" count="1"/></Skill></SkillSet></Skills></PathOfBuilding>"#;

#[gpui::test]
fn the_remove_and_gem_kind_buttons_tell_what_they_do(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("skills_tooltips", (1512., 827.), cx) else {
        return;
    };
    shell.session.update(shell.cx, |session, cx| {
        session.import_build(GROUP_XML.to_owned(), ImportTarget::New, None, cx);
    });
    shell.cx.run_until_parked();
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Skills, cx));
    shell.cx.run_until_parked();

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
