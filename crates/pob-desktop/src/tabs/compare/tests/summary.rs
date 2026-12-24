//! The Stats view: the changes since the pin, and the differences to another build.

use gpui::TestAppContext;

use super::{CompareTest, OTHER_XML};

/// `OTHER_XML` at level 60.
const HIGHER_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="60" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree></PathOfBuilding>"#;

#[gpui::test]
fn shows_only_the_stats_that_differ_until_the_user_asks_for_all(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_summary_all", Some(OTHER_XML), cx) else {
        return;
    };
    test.compare(HIGHER_XML, "Rival");
    assert!(
        test.shows("compare-stat-Life"),
        "a higher level has more life"
    );
    assert!(
        !test.shows("compare-stat-FireResist"),
        "the resistance is equal"
    );
    test.click("compare-stats-all");
    assert!(test.shows("compare-stat-Life"));
    assert!(test.shows("compare-stat-FireResist"));
}

#[gpui::test]
fn the_stats_of_a_group_are_in_its_panel(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_summary_groups", Some(OTHER_XML), cx) else {
        return;
    };
    test.compare(HIGHER_XML, "Rival");
    let (panel, life) = (
        test.bounds("compare-stats-resources"),
        test.bounds("compare-stat-Life"),
    );
    assert!(
        panel
            .zip(life)
            .is_some_and(|(panel, life)| panel.contains(&life.center())),
        "life is a resource: {panel:?}, {life:?}"
    );
}
