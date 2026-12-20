//! The Skills view: the matched groups of both builds with their gem differences, and the
//! highlight of the gems that a hovered gem supports.

use std::fmt::Write as _;

use gpui::{Modifiers, TestAppContext};

use super::CompareTest;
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
        r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder" mainSocketGroup="1"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" slot="Helmet" imbuedSupport="{imbued}">{gems}</Skill></SkillSet></Skills></PathOfBuilding>"#
    )
}

#[gpui::test]
fn shows_both_groups_with_their_gem_differences_and_highlights_supports(cx: &mut TestAppContext) {
    let primary = build_xml(&["Cleave", "Ruthless"], "");
    let Some(mut test) = CompareTest::open("compare_skills", Some(&primary), cx) else {
        return;
    };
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

#[gpui::test]
fn a_focused_gem_highlights_as_a_hovered_gem_until_it_loses_the_focus(cx: &mut TestAppContext) {
    let primary = build_xml(&["Cleave", "Ruthless"], "");
    let Some(mut test) = CompareTest::open("compare_skills_focus", Some(&primary), cx) else {
        return;
    };
    test.compare(&build_xml(&["Cleave", "Brutality"], "Fortify"), "Rival");
    test.show(CompareSubView::Skills);
    let skills = test.tab.read_with(test.cx, |tab, _| tab.skills.clone());
    let gem = |test: &mut CompareTest<'_>, entry| {
        skills.read_with(test.cx, |skills, _| skills.gem_focus(false, 0, entry))
    };

    let brutality = gem(&mut test, 1);
    test.focus(brutality);
    test.tab();
    let fortify = gem(&mut test, 2);
    assert!(
        test.is_focused(fortify.as_ref()),
        "Tab moves to the next gem"
    );
    // The imbued support supports each active gem of its group.
    for highlighted in [0, 1, 2] {
        assert!(test.shows(&format!(
            "compare-skills-highlight-compared-0-{highlighted}"
        )));
    }

    test.blur();
    assert!(!test.shows("compare-skills-highlight-compared-0-2"));
}
