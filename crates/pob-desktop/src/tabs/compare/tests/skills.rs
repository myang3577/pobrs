//! The Skills view: the matched groups of both builds with their gem differences, and the
//! highlight of the gems that a hovered gem supports.

use std::fmt::Write as _;

use gpui::{Modifiers, TestAppContext};

use super::CompareTest;
use crate::TabId;
use crate::sidebar::SidebarEvent;
use crate::tabs::compare::CompareSubView;

/// A build with one group of the gems `gems` in its helmet, and the imbued support `imbued`.
fn build_xml(gems: &[&str], imbued: &str) -> String {
    let gems = gems.iter().fold(String::new(), |mut xml, name| {
        let _ = write!(
            xml,
            r#"<Gem nameSpec="{name}" level="20" quality="0" enabled="true" count="1"/>"#
        );
        xml
    });
    format!(
        r#"<PathOfBuilding><Build level="90" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="1"><Spec classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" slot="Helmet" imbuedSupport="{imbued}">{gems}</Skill></SkillSet></Skills></PathOfBuilding>"#
    )
}

#[gpui::test]
fn shows_both_groups_with_their_gem_differences_and_highlights_supports(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_skills", None, cx) else {
        return;
    };
    let primary = build_xml(&["Cleave", "Ruthless"], "");
    test.store.update(test.cx, |store, cx| {
        store.import_build(primary, pob_app::ImportTarget::New, None, cx);
    });
    test.cx.run_until_parked();
    // A calculated import opens the Tree tab, as upstream does.
    let sidebar = test.app.read_with(test.cx, |app, _| app.sidebar().clone());
    sidebar.update(test.cx, |_, cx| {
        cx.emit(SidebarEvent::SelectTab(TabId::Compare));
    });
    test.cx.run_until_parked();
    test.compare(&build_xml(&["Cleave", "Brutality"], "Fortify"), "Rival");
    test.show(CompareSubView::Skills);

    for gem in [
        "compare-skills-primary-0-common-Cleave",
        "compare-skills-primary-0-additional-Ruthless",
        "compare-skills-primary-0-missing-Brutality",
        "compare-skills-primary-0-missing-Fortify",
        "compare-skills-compared-0-additional-Brutality",
        "compare-skills-compared-0-additional-Fortify",
        "compare-skills-compared-0-missing-Ruthless",
    ] {
        assert!(test.shows(gem), "{gem} shows");
    }

    // The imbued support supports each active gem of its group.
    if let Some(bounds) = test.bounds("compare-skills-name-compared-0-2") {
        test.cx
            .simulate_mouse_move(bounds.center(), None, Modifiers::default());
        test.cx.run_until_parked();
    }
    for highlighted in [0, 1, 2] {
        assert!(test.shows(&format!(
            "compare-skills-highlight-compared-0-{highlighted}"
        )));
    }
    assert!(!test.shows("compare-skills-highlight-compared-0-3"));
    assert!(!test.shows("compare-skills-highlight-primary-0-0"));

    if let Some(bounds) = test.bounds("compare-skills-primary-0-common-Cleave") {
        test.cx
            .simulate_mouse_move(bounds.top_right(), None, Modifiers::default());
        test.cx.run_until_parked();
    }
    assert!(!test.shows("compare-skills-highlight-compared-0-2"));
}
