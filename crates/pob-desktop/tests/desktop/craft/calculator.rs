//! The Calculator part: the goal, the result table, and the way to Step by step.

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::tabs::craft::CancelCalculation;

use super::{ItemsShell, open_ring};

/// Opens the Calculator with a rare Steel Ring and "+# to maximum Life" as a wanted modifier. Its
/// lowest tier is at `tier` of 2.
fn open_with_life<'a>(
    label: &str,
    game: Game,
    tier: usize,
    cx: &'a mut TestAppContext,
) -> Option<ItemsShell<'a>> {
    let mut shell = open_ring(label, game, cx)?;
    shell.click("craft-rarity-rare");
    shell.click("craft-part-calculator");
    shell.add_wanted("l i f e", tier);
    Some(shell)
}

impl ItemsShell<'_> {
    fn add_wanted(&mut self, search: &str, tier: usize) {
        self.click("craft-goal-add-wanted");
        self.keys(search);
        self.click(&format!("craft-mod-tier-{tier}"));
    }

    /// Which commands of the Calculator the quick switcher lists.
    fn calculator_commands(&mut self) -> [bool; 2] {
        self.keys("secondary-k");
        let listed = self.app.read_with(self.cx, |app, cx| {
            let switcher = app.quick_switcher().map(|switcher| switcher.read(cx));
            ["Calculate", "Cancel Calculation"]
                .map(|title| switcher.is_some_and(|own| own.shown_row(title).is_some()))
        });
        self.keys("escape");
        listed
    }

    fn start_and_cancel(&mut self) {
        let run = self.bounds("craft-odds-run").center();
        self.click_before_loading(run);
        assert!(self.cx.debug_bounds("craft-odds-progress").is_some());
        let cancel = self.cx.debug_bounds("craft-odds-cancel");
        assert!(cancel.is_some(), "Cancel replaces Calculate");
        self.click_before_loading(cancel.unwrap_or_default().center());
        assert!(!self.paints("craft-odds-progress"));
    }
}

#[gpui::test]
fn the_calculator_compares_the_methods_for_a_goal(cx: &mut TestAppContext) {
    let Some(mut shell) = open_with_life("calculator_goal", Game::Poe1, 1, cx) else {
        return;
    };
    assert!(shell.paints("craft-goal-wanted-0"));
    assert!(!shell.paints("craft-odds-0"), "it waits for Calculate");
    shell.click("craft-odds-run");
    // The Chaos Orb, the Exalted Orb, and the 2 fossils. The Frigid Fossil removes life.
    assert!(shell.paints("craft-odds-2"));
    assert!(!shell.paints("craft-odds-3"));
    assert!(shell.paints("craft-odds-missing"), "no item has a price");
    assert!(!shell.paints("craft-odds-outdated"));

    shell.click("craft-goal-remove-wanted-0");
    assert!(shell.paints("craft-odds-outdated"));
    assert!(!shell.paints("craft-goal-wanted-0"));
}

#[gpui::test]
fn the_item_needs_only_some_of_the_wanted_modifiers(cx: &mut TestAppContext) {
    let Some(mut shell) = open_with_life("calculator_needed", Game::Poe1, 0, cx) else {
        return;
    };
    assert!(
        !shell.paints("craft-goal-needed"),
        "one modifier has no choice"
    );
    shell.click("craft-goal-add-unwanted");
    shell.keys("m a n a enter");
    assert!(shell.paints("craft-goal-unwanted-0"));
    shell.add_wanted("m a n a", 0);
    assert!(
        !shell.paints("craft-goal-unwanted-0"),
        "a modifier is in one list"
    );
    shell.add_wanted("a r m o u r", 0);
    shell.add_wanted("s t r e n g t h", 0);
    shell.add_wanted("d e x t e r i t y", 0);
    shell.add_wanted("f i r e", 0);
    shell.add_wanted("c o l d", 0);
    shell.click("craft-odds-run");
    assert!(shell.paints("craft-odds-none"), "7 modifiers do not fit");
    shell.click("craft-goal-needed");
    shell.keys("secondary-a 2 enter");
    assert!(shell.paints("craft-odds-outdated"));
    shell.click("craft-odds-run");
    assert!(shell.paints("craft-odds-0"));
}

#[gpui::test]
fn a_result_opens_its_method_in_step_by_step(cx: &mut TestAppContext) {
    let Some(mut shell) = open_with_life("calculator_open", Game::Poe2, 1, cx) else {
        return;
    };
    shell.click("craft-goal-remove-wanted-0");
    shell.click("craft-goal-add-unwanted");
    shell.keys("l i f e enter");
    shell.click("craft-goal-add-unwanted");
    shell.keys("m a n a enter");
    shell.click("craft-odds-combined");
    shell.click("craft-odds-run");
    assert!(
        shell.paints("craft-odds-estimate-0"),
        "the client has no weights of Path of Exile 2"
    );
    shell.click("craft-odds-0");
    assert!(shell.paints("craft-method-search"));
    assert!(!shell.paints("craft-odds-0"));
}

#[gpui::test]
fn a_canceled_calculation_keeps_the_last_results(cx: &mut TestAppContext) {
    let Some(mut shell) = open_with_life("calculator_cancel", Game::Poe1, 1, cx) else {
        return;
    };
    shell.start_and_cancel();
    assert!(!shell.paints("craft-odds-0"), "a canceled one has no rows");

    shell.click("craft-odds-run");
    assert!(shell.paints("craft-odds-2"));
    shell.add_wanted("m a n a", 0);
    shell.start_and_cancel();
    assert!(shell.paints("craft-odds-2"), "the last rows stay");
    assert!(shell.paints("craft-odds-outdated"));
}

/// Each iteration gives the calculation and the switches another order.
#[gpui::test(iterations = 10)]
fn a_game_switch_stops_the_first_calculation(cx: &mut TestAppContext) {
    let Some(mut shell) = open_with_life("calculator_switch", Game::Poe2, 1, cx) else {
        return;
    };
    let run = shell.bounds("craft-odds-run").center();
    shell.click_before_loading(run);
    for game in [Game::Poe1, Game::Poe2] {
        shell
            .session
            .update(shell.cx, |session, cx| session.switch_game(game, cx));
    }
    assert!(shell.paints("craft-odds-run"));
    assert!(
        !shell.paints("craft-odds-0"),
        "the calculation did not go on"
    );
}

#[gpui::test]
fn the_rows_are_outdated_while_the_modifiers_of_a_changed_item_load(cx: &mut TestAppContext) {
    let Some(mut shell) = open_with_life("calculator_load", Game::Poe1, 1, cx) else {
        return;
    };
    shell.click("craft-odds-run");
    assert!(!shell.paints("craft-odds-outdated"));
    let influence = shell.bounds("craft-influence-shaper").center();
    shell.click_before_loading(influence);
    assert!(shell.cx.debug_bounds("craft-odds-outdated").is_some());
}

#[gpui::test]
fn the_quick_switcher_has_the_commands_of_the_calculator_while_it_shows(cx: &mut TestAppContext) {
    let Some(mut shell) = open_with_life("calculator_commands", Game::Poe1, 1, cx) else {
        return;
    };
    shell.click("craft-part-steps");
    assert_eq!(shell.calculator_commands(), [false, false]);
    shell.click("craft-part-calculator");
    assert_eq!(shell.calculator_commands(), [true, true]);
    shell.keys("secondary-k");
    shell.cx.simulate_input("calculate");
    shell.keys("enter");
    assert!(shell.paints("craft-odds-2"));

    shell.add_wanted("m a n a", 0);
    let run = shell.bounds("craft-odds-run").center();
    shell.click_before_loading(run);
    shell.cx.dispatch_action(CancelCalculation);
    assert!(shell.paints("craft-odds-outdated"), "the old rows stay");
}
