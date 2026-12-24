//! Interaction tests of the Skills tab through the desktop shell: background task cancellation
//! and the tooltips of the buttons.

mod tooltips;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_fixtures::DesktopFixture;

use crate::app::DesktopApp;
use crate::tabs::TabId;
use crate::tabs::test_shell::open_test_shell;
use crate::tabs::test_support::{new_fixture, open_shell};

fn press_selector(selector: &'static str, visual: &mut VisualTestContext) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "expected `{selector}` to be painted");
    if let Some(bounds) = bounds {
        let center = bounds.center();
        visual.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    }
}

/// The shell on the Skills tab, with `count` new socket groups and no open picker.
fn open_skill_groups<'a>(
    fixture: &DesktopFixture,
    count: usize,
    cx: &'a mut TestAppContext,
) -> (Entity<DesktopApp>, &'a mut VisualTestContext) {
    let data_dir = fixture.root().join("data");
    assert!(fixture.write_game_data(Game::Poe1, "data").is_ok());
    assert!(fixture.write_game_data(Game::Poe2, "data").is_ok());
    let (app, _, visual) = open_shell(fixture, data_dir, cx);
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    visual.run_until_parked();
    for _ in 0..count {
        press_selector("skills-new-btn", visual);
        visual.run_until_parked();
        let _ = visual.refresh();
        visual.run_until_parked();
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
    }
    (app, visual)
}

#[gpui::test]
fn closing_gem_picker_and_switching_groups_cancel_running_ranking(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("skills_cancel_ranking") else {
        return;
    };
    let (app, visual) = open_skill_groups(&fixture, 2, cx);

    // Select Group 0 and open slot 0 without draining background ranking work.
    press_selector("socket-group-row-0", visual);
    visual.run_until_parked();
    press_selector("gem-select-slot-0", visual);

    let token_on_open = app.read_with(visual, |a, cx| {
        a.skills_tab().read(cx).running_ranking_cancel_token(0, cx)
    });
    assert!(token_on_open.is_some(), "expected running gem ranking task");
    let Some(token_on_open) = token_on_open else {
        return;
    };
    assert!(!token_on_open.is_canceled());

    // Pressing Escape closes the picker and cancels its CancelToken.
    visual.simulate_keystrokes("escape");
    assert!(token_on_open.is_canceled());
    assert!(
        app.read_with(visual, |a, cx| {
            a.skills_tab().read(cx).running_ranking_cancel_token(0, cx)
        })
        .is_none()
    );

    // Reopen slot 0, then switch to Group 1; switching groups cancels the running task too.
    press_selector("gem-select-slot-0", visual);
    let token_on_reopen = app.read_with(visual, |a, cx| {
        a.skills_tab().read(cx).running_ranking_cancel_token(0, cx)
    });
    assert!(token_on_reopen.is_some(), "expected running task on reopen");
    let Some(token_on_reopen) = token_on_reopen else {
        return;
    };
    assert!(!token_on_reopen.is_canceled());

    press_selector("socket-group-row-1", visual);
    let _ = visual.refresh();
    assert!(token_on_reopen.is_canceled());
}

/// The icon of a gem row is outside the text input, and a click on it opens a picker that takes
/// the keys.
#[gpui::test]
fn a_click_on_the_gem_icon_opens_the_picker_with_the_focus(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("skills_gem_icon_focus") else {
        return;
    };
    let (app, visual) = open_skill_groups(&fixture, 1, cx);

    let _ = visual.refresh();
    let bounds = visual.debug_bounds("gem-select-slot-0").unwrap_or_default();
    let icon = bounds.origin + point(px(8.), bounds.size.height / 2.);
    visual.simulate_mouse_down(icon, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(icon, MouseButton::Left, Modifiers::none());
    let ranking = app.read_with(visual, |app, cx| {
        app.skills_tab()
            .read(cx)
            .running_ranking_cancel_token(0, cx)
    });
    assert!(
        ranking
            .as_ref()
            .is_some_and(|ranking| !ranking.is_canceled()),
        "expected an open picker"
    );
    visual.simulate_keystrokes("escape");
    assert!(
        ranking.is_some_and(|ranking| ranking.is_canceled()),
        "expected Escape to close the picker"
    );
}

#[gpui::test]
fn a_build_opens_on_its_main_group(cx: &mut TestAppContext) {
    let group = "<Skill enabled=\"true\"><Gem nameSpec=\"Fireball\" level=\"1\" quality=\"0\" enabled=\"true\"/></Skill>";
    let xml = format!(
        "<PathOfBuilding><Build targetVersion=\"3_0\" level=\"90\" className=\"Marauder\" mainSocketGroup=\"2\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"\"/></Tree>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">{group}{group}{group}</SkillSet></Skills></PathOfBuilding>"
    );
    let Some(shell) = open_test_shell("skills_main_group", (1512., 827.), cx) else {
        return;
    };
    shell.session.update(shell.cx, |session, cx| {
        session.import_build(xml, ImportTarget::New, None, cx);
    });
    shell.cx.run_until_parked();
    let selected = shell.app.read_with(shell.cx, |app, cx| {
        app.skills_tab().read(cx).selected_group_index(cx)
    });
    assert_eq!(selected, Some(1));
}

/// A narrow page has the selected skill below the list, so the gem table is not cut.
#[gpui::test]
fn the_selected_skill_moves_below_the_list_in_a_narrow_window(cx: &mut TestAppContext) {
    for (name, width, below) in [
        ("skills_wide_page", 1400., false),
        ("skills_narrow_page", 1000., true),
    ] {
        let Some(shell) = tooltips::open_skills_shell(name, (width, 900.), cx) else {
            return;
        };
        // The first frame measures the page, and the next one has the layout for its width.
        let mut bounds = |selector| {
            let _ = shell.cx.refresh();
            let _ = shell.cx.debug_bounds(selector);
            shell.cx.run_until_parked();
            shell.cx.debug_bounds(selector)
        };
        let list = bounds("socket-group-list");
        let remove = bounds("skills-gem-remove-0");
        assert!(
            list.is_some() && remove.is_some(),
            "the gem shows at {width}"
        );
        let (list, remove) = (list.unwrap_or_default(), remove.unwrap_or_default());
        assert!(remove.right() < px(width), "the table fits at {width}");
        assert_eq!(remove.left() < list.right(), below, "layout at {width}");
    }
}
