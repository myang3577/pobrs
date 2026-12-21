//! Going to a stat from the quick switcher: the Calcs tab expands its sub-section, scrolls it into
//! view, and outlines it for a moment. The tests do not refresh the window after `show_stat`: the
//! tab must draw the new frames itself.

use std::time::Duration;

use gpui::{TestAppContext, px, size};
use pob_fixtures::DesktopFixture;

use super::{LIFE_TOGGLE, Shell, TestResult, check, open_calcs};

const OUTLINE: &str = "calcs-stat-flash";

/// Goes to the last stat of the Life card in a small window, which puts the card below the visible
/// part of the grid, and checks that the outline shows in the window, then goes away.
fn show_last_life_stat(shell: &mut Shell<'_>) -> TestResult {
    shell.visual.simulate_resize(size(px(420.), px(320.)));
    shell.settle();
    let calcs = shell.calcs();
    let stat = shell
        .visual
        .update(|_, cx| calcs.read(cx).stat_entries(cx))
        .into_iter()
        .rev()
        .find(|entry| entry.stat.section == "Life")
        .map(|entry| entry.stat)
        .ok_or("no Life stat")?;
    assert_eq!(shell.bounds(OUTLINE), None);

    calcs.update(shell.visual, |calcs, cx| calcs.show_stat(stat.clone(), cx));
    shell.visual.run_until_parked();
    let outline = shell.bounds(OUTLINE).ok_or("no outline")?;
    let window = shell.visual.update(|window, _| window.viewport_size());
    assert!(
        outline.top() >= px(0.) && outline.bottom() <= window.height,
        "{outline:?} in {window:?}"
    );

    shell
        .visual
        .executor()
        .advance_clock(Duration::from_secs(2));
    shell.visual.run_until_parked();
    assert_eq!(shell.bounds(OUTLINE), None, "the outline goes away");
    Ok(())
}

#[gpui::test]
fn show_stat_scrolls_to_and_outlines_the_stat(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_show_stat")?;
        let mut shell = open_calcs(&fixture, cx)?;
        show_last_life_stat(&mut shell)
    })());
}

#[gpui::test]
fn show_stat_expands_a_collapsed_sub_section(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_show_collapsed_stat")?;
        let mut shell = open_calcs(&fixture, cx)?;
        shell.click(LIFE_TOGGLE)?;
        show_last_life_stat(&mut shell)
    })());
}
