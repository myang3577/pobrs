//! The Power view: the change of one stat from each part of the compared build.

use std::time::Duration;

use gpui::{Entity, Modifiers, TestAppContext, point, px};
use rubigo::SelectEvent;

use super::{CompareTest, OTHER_XML};
use crate::tabs::compare::CompareSubView;
use crate::tabs::compare::power::ComparePower;

/// `OTHER_XML` with a ring of `+10 to Strength`.
const RING_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="42" className="Marauder"/><Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes=""/></Tree><Items activeItemSet="1"><Item id="1">Rarity: RARE
Doom Bite
Steel Ring
+10 to Strength</Item><ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet></Items></PathOfBuilding>"#;

impl CompareTest<'_> {
    fn power(&mut self) -> Entity<ComparePower> {
        self.tab.read_with(self.cx, |tab, _| tab.power.clone())
    }

    /// Picks the power report metric of the stat `stat`.
    fn choose_metric(&mut self, stat: &str) {
        let power = self.power();
        let (metric, index) = power.read_with(self.cx, |power, _| {
            (power.metric.clone(), power.metric_index(stat))
        });
        assert!(index.is_some(), "the metric list has {stat}");
        let Some(index) = index else {
            return;
        };
        metric.update(self.cx, |_, cx| cx.emit(SelectEvent::Change(index)));
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn waits_for_a_stat_and_leaves_out_a_category(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_power_stats", None, cx) else {
        return;
    };
    test.compare(OTHER_XML, "Rival");
    test.show(CompareSubView::Power);
    assert!(test.shows("compare-power"));
    assert!(
        test.shows("compare-power-status"),
        "the report waits for a metric"
    );

    test.choose_metric("Life");
    let power = test.power();
    let (stat, label) = power.read_with(test.cx, |power, _| {
        (power.stat().to_owned(), power.stat_label().to_owned())
    });
    assert_eq!((stat.as_str(), label.as_str()), ("Life", "Life"));
    assert!(test.shows("compare-power-status"), "no differences found");

    test.click("compare-power-tree");
    let tree = power.read_with(test.cx, |power, _| power.categories().tree);
    assert!(!tree, "the Tree check box leaves out the passive nodes");
}

#[gpui::test]
fn shows_the_item_card_of_a_report_row_at_the_pointer(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_power_tooltip", None, cx) else {
        return;
    };
    test.compare(RING_XML, "Rival");
    test.show(CompareSubView::Power);
    test.choose_metric("Str");
    let Some(row) = test.bounds("compare-power-row-0") else {
        return;
    };
    test.cx
        .simulate_mouse_move(row.center(), None, Modifiers::default());
    test.cx.run_until_parked();
    let Some(tooltip) = test.bounds("compare-power-tooltip") else {
        return;
    };
    let pointer = row.center().y;
    let lower_half = test
        .cx
        .update(|window, _| pointer > window.viewport_size().height / 2.);
    if lower_half {
        assert!(tooltip.bottom() < pointer, "the card opens upward");
    } else {
        assert!(tooltip.top() > pointer, "the card opens downward");
    }

    test.cx.simulate_mouse_move(
        point(row.center().x, row.center().y + px(400.)),
        None,
        Modifiers::default(),
    );
    test.cx.run_until_parked();
    assert!(
        !test.shows("compare-power-tooltip"),
        "the card closes off the row"
    );

    test.click("compare-power-sort-3");
    let column = test.power().read_with(test.cx, |power, _| power.column);
    assert_eq!(
        column,
        pob_session::views::compare::power::PowerColumn::Points
    );
}

#[gpui::test]
fn the_cards_of_report_rows_show_the_stat_changes_of_the_active_build(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_power_changes", None, cx) else {
        return;
    };
    // The compared build also has the notable `Brute` (node 2), which gives 20 Strength.
    test.compare(&RING_XML.replace("nodes=\"\"", "nodes=\"1,2\""), "Rival");
    test.show(CompareSubView::Power);
    test.choose_metric("Str");
    let hover = |test: &mut CompareTest<'_>, row: &str| {
        if let Some(row) = test.bounds(row) {
            test.cx
                .simulate_mouse_move(row.center(), None, Modifiers::default());
            test.cx
                .background_executor
                .advance_clock(Duration::from_millis(200));
            test.cx.run_until_parked();
        }
    };
    // The rows sort by the change: Brute first, then the ring.
    hover(&mut test, "compare-power-row-1");
    assert!(
        test.shows("compare-power-item-card: Equip in Ring 1"),
        "the ring card shows the change of equipping it"
    );
    hover(&mut test, "compare-power-row-0");
    let allocated = test.power().read_with(test.cx, |power, _| {
        power.node_preview(2).map(|preview| preview.allocated)
    });
    assert_eq!(allocated, Some(true), "the node card shows allocating it");
}

#[gpui::test]
fn a_focused_row_name_shows_the_card_at_its_bottom_right(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_power_focus", None, cx) else {
        return;
    };
    test.compare(RING_XML, "Rival");
    test.show(CompareSubView::Power);
    test.choose_metric("Str");
    let name = test
        .power()
        .read_with(test.cx, |power, _| power.name_focus(0));
    test.focus(name);
    let name = test.bounds("compare-power-name-0");
    let tooltip = test.bounds("compare-power-tooltip");
    assert!(tooltip.is_some(), "the focus shows the card");
    let (Some(name), Some(tooltip)) = (name, tooltip) else {
        return;
    };
    assert!(tooltip.left() >= name.right(), "the card opens right");
    let lower_half = test
        .cx
        .update(|window, _| name.bottom() > window.viewport_size().height / 2.);
    if lower_half {
        assert!(tooltip.bottom() < name.bottom(), "the card opens upward");
    } else {
        assert!(tooltip.top() > name.bottom(), "the card opens downward");
    }

    test.blur();
    assert!(!test.shows("compare-power-tooltip"));
}

#[gpui::test]
fn a_hidden_view_calculates_the_report_only_when_it_shows_again(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_power_hidden", None, cx) else {
        return;
    };
    test.compare(RING_XML, "Rival");
    test.show(CompareSubView::Power);
    test.choose_metric("Str");
    assert!(test.shows("compare-power-row-0"), "the ring adds Strength");

    test.show(CompareSubView::Items);
    let ring = pob_build::ComparedItemPlace::Slot("Ring 1".to_owned());
    let rival = test.shown_index();
    test.session.update(test.cx, |session, cx| {
        session.run_edit(
            move |session| session.copy_compared_item(rival, &ring, true),
            cx,
        );
    });
    test.cx.run_until_parked();
    let power = test.power();
    let revision = test
        .session
        .read_with(test.cx, |session, _| session.build_revision());
    let reported = power.read_with(test.cx, |power, _| power.report_revision());
    assert_ne!(reported, Some(revision), "the hidden report waits");

    test.show(CompareSubView::Power);
    let reported = power.read_with(test.cx, |power, _| power.report_revision());
    assert_eq!(reported, Some(revision), "the shown report calculates");
    assert!(
        !test.shows("compare-power-row-0"),
        "both builds have the ring"
    );
}

#[gpui::test]
fn hiding_the_view_cancels_the_report_and_showing_it_calculates_again(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_power_cancel", None, cx) else {
        return;
    };
    test.compare(RING_XML, "Rival");
    test.show(CompareSubView::Power);
    let power = test.power();
    let (metric, index) = power.read_with(test.cx, |power, _| {
        (power.metric.clone(), power.metric_index("Str"))
    });
    assert!(index.is_some(), "the metric list has Str");
    let Some(index) = index else {
        return;
    };
    // The report starts, and the view hides before the report finishes.
    metric.update(test.cx, |_, cx| cx.emit(SelectEvent::Change(index)));
    let token = power.read_with(test.cx, |power, _| power.report_cancel().cloned());
    assert!(token.is_some(), "the report calculates");
    let status = power.read_with(test.cx, |power, _| power.status_text());
    assert_eq!(
        status.as_deref(),
        Some("Calculating… 0%"),
        "the status shows the progress"
    );
    test.tab
        .update(test.cx, |tab, cx| tab.show(CompareSubView::Items, cx));
    assert!(
        token.is_some_and(|token| token.is_canceled()),
        "hiding the view cancels the report"
    );

    test.show(CompareSubView::Power);
    assert!(
        test.shows("compare-power-row-0"),
        "the report calculates again"
    );
}
