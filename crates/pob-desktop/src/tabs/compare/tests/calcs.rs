//! The Calcs view: the rows that differ, the skill header of each build, the breakdown of a
//! hovered row for both builds, and the pinned row of `PoE` 2.

use gpui::{KeyUpEvent, Keystroke, Modifiers, TestAppContext, point, px};
use pob_core::CalcMode;

use super::CompareTest;
use crate::tabs::compare::CompareSubView;
use crate::tabs::compare::calcs::CompareCalcs;

/// A level 30 build with one socket group.
const SKILL_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="30" className="Marauder" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" label="Main"><Gem nameSpec="Cleave" level="20" quality="0" enabled="true" count="1"/></Skill>
</SkillSet></Skills></PathOfBuilding>"#;

const POE2_XML: &str = r#"<PathOfBuilding2><Build targetVersion="0_1" level="12" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec treeVersion="1_0" classId="1" nodes=""/></Tree></PathOfBuilding2>"#;

const LIFE_TOTAL: &str = "compare-calcs-row-Life-Life-Total";
const LIFE_REGEN: &str = "compare-calcs-row-Life-Details-Regen";
const PANEL: &str = "compare-calcs-breakdown";

/// The focus handle of the `Total` row of `Life`.
fn life_total_focus(test: &mut CompareTest<'_>) -> Option<gpui::FocusHandle> {
    view(test).read_with(test.cx, |view, cx| {
        let sections = view.sections(cx);
        let life = sections
            .iter()
            .filter(|section| section.id == "Life")
            .flat_map(|section| &section.sub_sections)
            .flat_map(|sub| &sub.rows)
            .find(|row| row.label == "Total")?;
        view.row_focus(life)
    })
}

/// The Compare tab with `xml` as the active build and as the compared build, on its Calcs view.
fn open<'a>(name: &str, xml: &str, cx: &'a mut TestAppContext) -> Option<CompareTest<'a>> {
    let mut test = CompareTest::open(name, Some(xml), cx)?;
    test.compare(xml, "Other");
    test.show(CompareSubView::Calcs);
    settle(&mut test);
    Some(test)
}

fn settle(test: &mut CompareTest<'_>) {
    test.cx.run_until_parked();
    test.cx.update(|window, _| window.refresh());
    test.cx.run_until_parked();
}

fn view(test: &mut CompareTest<'_>) -> gpui::Entity<CompareCalcs> {
    test.tab.read_with(test.cx, |tab, _| tab.calcs.clone())
}

fn row_labels(test: &mut CompareTest<'_>) -> Vec<String> {
    let sections = view(test).read_with(test.cx, CompareCalcs::sections);
    sections
        .iter()
        .flat_map(|section| &section.sub_sections)
        .flat_map(|sub| sub.rows.iter().map(|row| row.label.clone()))
        .collect()
}

fn hover(test: &mut CompareTest<'_>, selector: &str) {
    if let Some(bounds) = test.bounds(selector) {
        test.cx
            .simulate_mouse_move(bounds.center(), None, Modifiers::default());
        settle(test);
    }
}

fn click(test: &mut CompareTest<'_>, selector: &str) {
    test.click(selector);
    settle(test);
}

fn show_all_rows(test: &mut CompareTest<'_>) {
    view(test).update(test.cx, |view, cx| view.set_only_differences(false, cx));
    settle(test);
}

#[gpui::test]
fn only_the_rows_that_differ_show_until_the_filter_is_off(cx: &mut TestAppContext) {
    let Some(mut test) = open("compare_calcs_filter", SKILL_XML, cx) else {
        return;
    };
    let calcs = view(&mut test);
    assert!(calcs.read_with(test.cx, |view, _| view.only_differences));
    assert_eq!(row_labels(&mut test), Vec::<String>::new());
    assert!(
        calcs.read_with(test.cx, CompareCalcs::loaded),
        "No differences."
    );
    click(&mut test, "compare-calcs-only-differences");
    let labels = row_labels(&mut test);
    assert!(labels.contains(&"Total".to_owned()), "{labels:?}");
    assert!(labels.contains(&"Regen".to_owned()), "{labels:?}");
}

#[gpui::test]
fn each_build_lists_its_skill_rows_in_the_order_of_upstream(cx: &mut TestAppContext) {
    let Some(mut test) = open("compare_calcs_header", SKILL_XML, cx) else {
        return;
    };
    let side = view(&mut test).read_with(test.cx, |view, _| view.primary.clone());
    let labels: Vec<String> = side.update(test.cx, |side, cx| {
        side.header_rows(cx)
            .into_iter()
            .map(|(label, _)| label)
            .collect()
    });
    assert_eq!(labels.first().map(String::as_str), Some("Socket Group"));
    assert_eq!(labels.get(1).map(String::as_str), Some("Active Skill"));
    assert_eq!(labels.last().map(String::as_str), Some("Calc Mode"));
    let group = side.read_with(test.cx, |side, cx| {
        side.details
            .group
            .read(cx)
            .selected_label()
            .map(str::to_owned)
    });
    assert_eq!(group.as_deref(), Some("Main"));
}

#[gpui::test]
fn each_build_calculates_with_its_own_mode(cx: &mut TestAppContext) {
    let Some(mut test) = open("compare_calcs_mode", SKILL_XML, cx) else {
        return;
    };
    let calcs = view(&mut test);
    let (primary, compared) = calcs.read_with(test.cx, |view, _| {
        (view.primary.clone(), view.compared.clone())
    });
    let mode = compared.read_with(test.cx, |side, _| side.details.mode.clone());
    mode.update(test.cx, |select, cx| {
        select.set_selected(Some(0), cx);
        cx.emit(rubigo::SelectEvent::Change(0));
    });
    settle(&mut test);
    let compared_target = compared.read_with(test.cx, |side, _| {
        side.query().map(|query| query.target.clone())
    });
    assert_eq!(
        compared_target.as_ref().map(|target| target.mode),
        Some(CalcMode::Unbuffed)
    );
    assert_eq!(
        compared_target.and_then(|target| target.group_index),
        Some(0)
    );
    let primary_mode = primary.read_with(test.cx, |side, _| {
        side.query().map(|query| query.target.mode)
    });
    assert!(primary_mode.is_some_and(|mode| mode != CalcMode::Unbuffed));
}

#[gpui::test]
fn a_hovered_row_shows_its_breakdown_for_both_builds(cx: &mut TestAppContext) {
    let Some(mut test) = open("compare_calcs_hover", SKILL_XML, cx) else {
        return;
    };
    show_all_rows(&mut test);
    hover(&mut test, LIFE_TOTAL);
    assert!(test.shows(PANEL));
    let calcs = view(&mut test);
    let shown = calcs.read_with(test.cx, |view, _| view.breakdowns.shown());
    assert!(shown.primary.is_some() && shown.compared.is_some());
    test.cx
        .simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    settle(&mut test);
    assert!(!test.shows(PANEL));
    click(&mut test, LIFE_TOTAL);
    assert!(
        calcs.read_with(test.cx, |view, _| view.pinned.is_none()),
        "PoE 1 pins nothing"
    );
}

#[gpui::test]
fn a_poe_2_click_pins_the_row_until_another_click(cx: &mut TestAppContext) {
    let Some(mut test) = open("compare_calcs_pin", POE2_XML, cx) else {
        return;
    };
    show_all_rows(&mut test);
    click(&mut test, LIFE_TOTAL);
    hover(&mut test, LIFE_REGEN);
    let calcs = view(&mut test);
    let shown = calcs.read_with(test.cx, |view, _| {
        (
            view.pinned.as_ref().map(|row| row.label.clone()),
            view.shown_row().map(|row| row.label.clone()),
        )
    });
    assert_eq!(shown, (Some("Total".to_owned()), Some("Total".to_owned())));
    assert!(test.shows(PANEL));
    click(&mut test, LIFE_TOTAL);
    assert!(
        calcs.read_with(test.cx, |view, _| view.pinned.is_none()),
        "a second click unpins"
    );
}

#[gpui::test]
fn enter_pins_the_focused_poe_2_row(cx: &mut TestAppContext) {
    let Some(mut test) = open("compare_calcs_pin_key", POE2_XML, cx) else {
        return;
    };
    show_all_rows(&mut test);
    let focus = life_total_focus(&mut test);
    test.focus(focus);
    test.cx.simulate_keystrokes("enter");
    test.cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke {
            key: "enter".to_owned(),
            key_char: None,
            modifiers: Modifiers::default(),
        },
    });
    settle(&mut test);
    let calcs = view(&mut test);
    let pinned = calcs.read_with(test.cx, |view, _| {
        view.pinned.as_ref().map(|row| row.label.clone())
    });
    assert_eq!(pinned.as_deref(), Some("Total"));
}

#[gpui::test]
fn a_focused_row_shows_its_breakdown_until_it_loses_the_focus(cx: &mut TestAppContext) {
    let Some(mut test) = open("compare_calcs_focus", SKILL_XML, cx) else {
        return;
    };
    show_all_rows(&mut test);
    let calcs = view(&mut test);
    let focus = life_total_focus(&mut test);
    test.focus(focus);
    assert!(test.shows(PANEL));
    let shown = calcs.read_with(test.cx, |view, _| {
        view.shown_row().map(|row| row.label.clone())
    });
    assert_eq!(shown.as_deref(), Some("Total"));

    test.blur();
    assert!(!test.shows(PANEL));
}
