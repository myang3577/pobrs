//! The keyboard on the Calcs tab: Enter and Space act on the focused cell or header button, and
//! the menu of a cell.

use gpui::{Modifiers, MouseButton, TestAppContext};
use pob_desktop::tabs::calcs::CalcsTab;
use pob_fixtures::DesktopFixture;
use pob_session::views::calcs_tab::CalcSubject;

use super::{LIFE_TOGGLE, LIFE_TOTAL, TestResult, check, open_calcs};
use crate::support::keys::press;

#[gpui::test]
fn enter_pins_the_focused_cell_and_space_toggles_the_focused_section(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_keyboard")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let calcs = shell.calcs();
        shell.show_subject(CalcSubject::LifeAndMana);
        let pinned = |shell: &mut super::Shell<'_>| {
            calcs.read_with(shell.visual, |tab: &CalcsTab, cx| {
                tab.pinned_cell(cx).is_some()
            })
        };
        shell.click(LIFE_TOTAL)?;
        shell.visual.simulate_keystrokes("escape");
        shell.settle();
        assert!(!pinned(&mut shell));
        press(shell.visual, "enter");
        assert!(pinned(&mut shell), "Enter pins the focused cell");

        shell.click(LIFE_TOGGLE)?;
        assert!(shell.bounds(LIFE_TOTAL).is_none(), "the click collapses");
        press(shell.visual, "space");
        shell.settle();
        assert!(
            shell.bounds(LIFE_TOTAL).is_some(),
            "Space on the focused toggle expands"
        );
        Ok(())
    })());
}

#[gpui::test]
fn the_menu_of_a_cell_pins_its_breakdown_and_copies_its_value(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_cell_menu")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let calcs = shell.calcs();
        shell.show_subject(CalcSubject::LifeAndMana);
        let at = shell.bounds(LIFE_TOTAL).ok_or("the cell shows")?.center();
        let right_click = |keys: &str, shell: &mut super::Shell<'_>| {
            shell
                .visual
                .simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
            shell.visual.simulate_keystrokes(keys);
            shell.settle();
        };
        // Show breakdown | Copy value
        right_click("down enter", &mut shell);
        assert!(calcs.read_with(shell.visual, |tab: &CalcsTab, cx| {
            tab.pinned_cell(cx).is_some()
        }));
        right_click("down down enter", &mut shell);
        let copied = shell
            .visual
            .read_from_clipboard()
            .and_then(|item| item.text());
        assert!(copied.is_some_and(|text| !text.is_empty()));
        Ok(())
    })());
}
