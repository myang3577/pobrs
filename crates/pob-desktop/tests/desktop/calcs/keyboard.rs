//! The keyboard on the Calcs tab: Enter and Space act on the focused cell or header button.

use gpui::TestAppContext;
use pob_desktop::tabs::calcs::CalcsTab;
use pob_fixtures::DesktopFixture;

use super::{LIFE_TOGGLE, LIFE_TOTAL, TestResult, check, open_calcs};
use crate::support::keys::press;

#[gpui::test]
fn enter_pins_the_focused_cell_and_space_toggles_the_focused_section(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_keyboard")?;
        let mut shell = open_calcs(&fixture, cx)?;
        let calcs = shell.calcs();
        let pinned = |shell: &mut super::Shell<'_>| {
            calcs.read_with(shell.visual, |tab: &CalcsTab, _| {
                tab.pinned_cell().is_some()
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
