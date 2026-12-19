//! The keyboard on the Power Report rows: a focused row previews its node, and Enter focuses it.

use gpui::{KeyUpEvent, Keystroke, TestAppContext};
use pob_build::PowerMetric;
use pob_core::Game;

use super::{TestResult, open_rich, settle};
use crate::tabs::tree::overlay::power_report::rows::PowerReportFilter;

#[gpui::test]
fn a_focused_report_row_previews_its_node_and_enter_focuses_it(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened.tab.update(opened.cx, |tab, cx| {
            tab.set_power_shown(true, cx);
            tab.power
                .select_metric(PowerMetric::Stat("Life".to_owned()), cx);
            tab.on_power_settings_changed(cx);
            tab.power.toggle_report();
            tab.power_report
                .set_filter(PowerReportFilter::Unallocated, cx);
            cx.notify();
        });
        settle(opened.cx);
        let row = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.power_report.row_handle(2))
            .ok_or("no focusable row of node 2")?;
        opened.cx.update(|window, cx| window.focus(&row, cx));
        settle(opened.cx);
        let hovered = |opened: &super::Opened<'_>| {
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.power_report.hovered_node())
        };
        assert_eq!(hovered(&opened), Some(2), "focus previews like hover");

        opened.cx.simulate_keystrokes("enter");
        opened.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("enter")?,
        });
        settle(opened.cx);
        assert_eq!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.power_report.focused_node()),
            Some(2)
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
