//! The list of the best passives: when its calculation runs, the preview and the selection of a
//! row, and the button that adds its passive.

use gpui::{Modifiers, TestAppContext};
use pob_build::PowerMetric;
use pob_core::Game;

use super::{
    Opened, TestResult, allocated, click_control, node_position, open_rich, press,
    select_alloc_mode, settle, show_power, weapon_set_nodes,
};
use crate::tabs::tree::overlay::power_report::ListOptions;
use crate::tabs::tree::overlay::power_report::rows::PowerReportFilter;

/// Opens the list with the gains of Life.
fn open_life_list(opened: &mut Opened<'_>) {
    opened.tab.update(opened.cx, |tab, cx| {
        tab.power
            .select_metric(PowerMetric::Stat("Life".to_owned()), cx);
        tab.set_power_list(true, cx);
    });
    settle(opened.cx);
}

fn row_nodes(opened: &Opened<'_>) -> Vec<u32> {
    opened.tab.read_with(opened.cx, |tab, _| {
        tab.power_report
            .shown_rows()
            .iter()
            .map(|row| row.node_id)
            .collect()
    })
}

fn path(opened: &Opened<'_>) -> Vec<u32> {
    opened
        .tab
        .read_with(opened.cx, |tab, _| tab.marks.path.clone())
}

fn metric(opened: &Opened<'_>) -> Option<PowerMetric> {
    opened.tab.read_with(opened.cx, |tab, _| {
        tab.power
            .result()
            .map(|result| result.request.metric.clone())
    })
}

#[gpui::test]
fn the_calculation_starts_only_when_the_user_asks_for_the_list(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let running = |opened: &Opened<'_>| {
            opened.tab.read_with(opened.cx, |tab, _| {
                tab.power.loading() || tab.power.result().is_some()
            })
        };
        assert!(!running(&opened), "the open panel starts no calculation");

        click_control(&mut opened, "power-list-open")?;
        assert_eq!(
            metric(&opened),
            Some(PowerMetric::Stat("FullDPS".to_owned())),
            "the list needs one stat"
        );
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.power.heatmap().is_none()),
            "the list shows no heat map"
        );

        click_control(&mut opened, "tree-panel-toggle")?;
        assert!(!running(&opened), "a closed panel needs no list");
        click_control(&mut opened, "tree-panel-toggle")?;
        assert!(running(&opened), "the open list is ready again");

        click_control(&mut opened, "power-list-close")?;
        assert!(!running(&opened));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_stat_buttons_change_the_stat_of_the_list(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        click_control(&mut opened, "power-list-open")?;
        for (button, stat) in [
            ("node-power-pick-2", "Life"),
            ("node-power-pick-1", "TotalEHP"),
            ("node-power-pick-0", "FullDPS"),
        ] {
            click_control(&mut opened, button)?;
            assert_eq!(metric(&opened), Some(PowerMetric::Stat(stat.to_owned())));
        }
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_focused_row_previews_its_node_and_enter_selects_it(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_life_list(&mut opened);
        let row = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.power_report.row_handle(2))
            .ok_or("no focusable row of node 2")?;
        opened.cx.update(|window, cx| window.focus(&row, cx));
        settle(opened.cx);
        let hovered = |opened: &Opened<'_>| {
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.power_report.hovered_node())
        };
        assert_eq!(hovered(&opened), Some(2), "focus previews like hover");

        press(opened.cx, "enter");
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

/// Clicks the row of `node` in the list.
fn click_row(opened: &mut Opened<'_>, node: u32) -> TestResult {
    let index = row_nodes(opened)
        .iter()
        .position(|&id| id == node)
        .ok_or("the list has no row of the node")?;
    let rows = ["power-list-row-0", "power-list-row-1", "power-list-row-2"];
    click_control(opened, rows.get(index).ok_or("the row is too far down")?)
}

#[gpui::test]
fn a_click_on_a_row_shows_the_path_and_its_button_adds_the_passive(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_life_list(&mut opened);
        click_row(&mut opened, 3)?;
        let shown_path = path(&opened);
        assert_eq!(shown_path.last(), Some(&3), "the tree shows the path");
        let canvas = opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin);
        let size = opened.tab.read_with(opened.cx, |tab, _| tab.view.size);
        let node = node_position(&opened, 3)? - canvas;
        assert!((f64::from(f32::from(node.x)) - size.width / 2.0).abs() < 1.0);

        // The path stays when the pointer leaves the row.
        opened.cx.simulate_mouse_move(
            canvas + gpui::point(gpui::px(5.), gpui::px(200.)),
            None,
            Modifiers::none(),
        );
        settle(opened.cx);
        assert_eq!(path(&opened), shown_path);

        click_control(&mut opened, "power-list-toggle")?;
        assert!(shown_path.iter().all(|id| allocated(&opened).contains(id)));
        assert!(
            !row_nodes(&opened).contains(&3),
            "the list no longer offers it"
        );
        assert_eq!(path(&opened), Vec::<u32>::new());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_mastery_row_adds_the_mastery_with_the_effect_of_the_row(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_life_list(&mut opened);
        click_row(&mut opened, 6)?;
        assert_eq!(
            path(&opened),
            [2, 6],
            "the path has the notable of the mastery"
        );
        click_control(&mut opened, "power-list-toggle")?;
        let effect = opened.session.read_with(opened.cx, |session, _| {
            session
                .build()
                .and_then(|build| build.mastery_effects.get(&6).copied())
        });
        assert_eq!(effect, Some(101), "the effect that adds Life");
        assert_eq!(allocated(&opened), [1, 2, 6]);
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.has_open_modal()),
            "the row already names the effect"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_row_adds_its_passive_to_the_chosen_weapon_set(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        select_alloc_mode(&mut opened, 1);
        open_life_list(&mut opened);
        click_row(&mut opened, 2)?;
        click_control(&mut opened, "power-list-toggle")?;
        assert!(weapon_set_nodes(&opened, 0).contains(&2));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_options_choose_the_passives_of_the_list(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_life_list(&mut opened);
        assert!(row_nodes(&opened).contains(&6), "masteries show at first");
        let set = |opened: &mut Opened<'_>, options: ListOptions| {
            opened.tab.update(opened.cx, |tab, cx| {
                tab.power_report.set_options(options);
                cx.notify();
            });
            settle(opened.cx);
        };
        set(
            &mut opened,
            ListOptions {
                show_masteries: false,
                ..ListOptions::default()
            },
        );
        assert!(!row_nodes(&opened).contains(&6));
        set(
            &mut opened,
            ListOptions {
                filter: PowerReportFilter::Allocated,
                ..ListOptions::default()
            },
        );
        assert_eq!(row_nodes(&opened), Vec::<u32>::new());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_heat_map_works_without_the_list(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        show_power(&mut opened, true);
        settle(opened.cx);
        assert_eq!(metric(&opened), Some(PowerMetric::OffenseDefense));
        assert_eq!(row_nodes(&opened), Vec::<u32>::new());
        click_control(&mut opened, "tree-panel-toggle")?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.power.heatmap().is_some()),
            "the heat map stays while the panel is closed"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn escape_in_the_panel_clears_the_selected_row(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_life_list(&mut opened);
        click_row(&mut opened, 2)?;
        assert_eq!(path(&opened), [2], "the tree shows the path to the row");
        opened.cx.simulate_keystrokes("escape");
        settle(opened.cx);
        assert_eq!(path(&opened), Vec::<u32>::new());
        assert!(row_nodes(&opened).contains(&2), "the list stays open");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
