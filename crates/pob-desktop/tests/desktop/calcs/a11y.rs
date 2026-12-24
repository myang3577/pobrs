//! The states that assistive technology reads for the Calcs tab.

use gpui::TestAppContext;
use pob_fixtures::DesktopFixture;
use pob_session::views::calcs_tab::CalcSubject;

use super::{LIFE_TOTAL, Shell, TestResult, check, open_calcs};

/// The number of toggle buttons that read as pressed.
fn pressed_count(shell: &mut Shell<'_>) -> usize {
    shell.settle();
    shell
        .visual
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
        .matches("\"toggled\": \"True\"")
        .count()
}

#[gpui::test]
fn a_pinned_cell_reads_as_pressed(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_a11y_pinned")?;
        let mut shell = open_calcs(&fixture, cx)?;
        shell.show_subject(CalcSubject::LifeAndMana);
        shell.visual.simulate_accessibility_activation();
        let unpinned = pressed_count(&mut shell);

        shell.click(LIFE_TOTAL)?;
        assert_eq!(pressed_count(&mut shell), unpinned + 1, "the pinned cell");

        shell.visual.simulate_keystrokes("escape");
        assert_eq!(
            pressed_count(&mut shell),
            unpinned,
            "Escape unpins the cell"
        );
        Ok(())
    })());
}
