//! The Simulator part: the plan, its run, its way from the history, and the saved plans.

use gpui::{Action, TestAppContext, px, size};
use pob_core::Game;
use pob_desktop::tabs::craft::{
    AddCraftPlanStep, NewCraftPlan, RunCraftPlan, SaveCraftPlan, StopCraftPlan,
};
use pob_session::crafting::saved::SavedCrafting;

use super::open_ring;
use crate::items::ItemsShell;

const ALCHEMY: &str = "craft-method-Orb of Alchemy";
const CHAOS: &str = "craft-method-Chaos Orb";

/// Opens the menu with `selector` and chooses the entry at `at`. Separators and disabled entries
/// do not count.
fn choose(shell: &mut ItemsShell<'_>, selector: &str, at: usize) {
    shell.click(selector);
    shell.keys(&format!("{}enter", "down ".repeat(at + 1)));
}

fn add_step(shell: &mut ItemsShell<'_>, method: &str) {
    shell.click("craft-sim-add-step");
    shell.click(method);
}

/// Adds the best life tier to the goal.
fn want_life(shell: &mut ItemsShell<'_>) {
    choose(shell, "craft-sim-goal-add", 0);
    shell.keys("l i f e");
    shell.click("craft-mod-tier-0");
}

/// A plan that makes a rare ring, and rolls it until it has the best life tier.
fn make_plan(shell: &mut ItemsShell<'_>) {
    shell.click("craft-part-simulator");
    add_step(shell, ALCHEMY);
    // The normal ring cannot take it now, but the item of the plan can.
    add_step(shell, CHAOS);
    choose(shell, "craft-sim-step-1-uses", 2);
    want_life(shell);
}

fn plan_names(shell: &mut ItemsShell<'_>, game: Game) -> Vec<String> {
    shell.cx.run_until_parked();
    shell.app.read_with(shell.cx, |app, cx| {
        let session = app.session().read(cx).build_session().clone();
        let plans = session.saved_crafting(game).plans.into_iter();
        plans.map(|plan| plan.name).collect()
    })
}

#[gpui::test]
fn a_plan_runs_and_tells_when_its_result_is_old(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_run", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-part-simulator");
    assert!(shell.paints("craft-sim-problem"), "a plan needs a step");
    make_plan(&mut shell);
    assert!(shell.paints("craft-sim-goal-wanted-0"));
    assert!(!shell.paints("craft-sim-problem"));

    shell.click("craft-sim-items");
    shell.keys("secondary-a 2 0 0 enter");
    shell.click("craft-sim-run");
    assert!(shell.paints("craft-sim-chance"), "a run shows its result");
    assert!(shell.paints("craft-sim-missing-prices"));
    assert!(shell.paints("craft-sim-run"), "the run is over");
    assert!(!shell.paints("craft-sim-stale"));

    choose(&mut shell, "craft-sim-goal-add", 2);
    assert!(shell.paints("craft-sim-goal-state-0"));
    assert!(shell.paints("craft-sim-stale"));
    shell.click("craft-sim-goal-state-0-remove");
    assert!(
        !shell.paints("craft-sim-stale"),
        "the plan is the same again"
    );
}

#[gpui::test]
fn a_narrow_part_shows_the_plan_or_the_result(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_narrow", Game::Poe1, cx) else {
        return;
    };
    make_plan(&mut shell);
    assert!(!shell.paints("craft-sim-show-plan"));
    shell.cx.simulate_resize(size(px(1440.), px(900.)));
    assert!(shell.paints("craft-sim-goal-wanted-0"));
    shell.click("craft-sim-run");
    assert!(shell.paints("craft-sim-outcome"), "a run shows its result");
    assert!(!shell.paints("craft-sim-goal-wanted-0"));
    shell.click("craft-sim-show-plan");
    assert!(shell.paints("craft-sim-goal-wanted-0"));
}

#[gpui::test]
fn a_canceled_run_without_a_finished_item_has_no_result(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_cancel", Game::Poe2, cx) else {
        return;
    };
    make_plan(&mut shell);
    shell.click("craft-sim-items");
    shell.cx.update(|window, cx| {
        window.dispatch_action(Box::new(RunCraftPlan), cx);
        window.dispatch_action(Box::new(StopCraftPlan), cx);
    });
    assert!(shell.paints("craft-sim-run"));
    assert!(!shell.paints("craft-sim-outcome"));
}

#[gpui::test]
fn an_empty_plan_starts_from_the_history(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_history", Game::Poe1, cx) else {
        return;
    };
    shell.click(ALCHEMY);
    shell.click(CHAOS);
    shell.click(CHAOS);
    shell.click("craft-part-simulator");
    shell.click("craft-sim-from-history");
    assert_eq!(
        shell.craft_mods(),
        Vec::<String>::new(),
        "the item goes back to the one before the steps"
    );
    assert!(shell.paints("craft-sim-step-1"));
    assert!(!shell.paints("craft-sim-step-2"), "equal steps are one");
    want_life(&mut shell);
    assert!(!shell.paints("craft-sim-problem"));
}

#[gpui::test]
fn a_step_needs_its_condition_and_can_move(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_steps", Game::Poe1, cx) else {
        return;
    };
    make_plan(&mut shell);
    choose(&mut shell, "craft-sim-step-0-uses", 1);
    assert!(shell.paints("craft-sim-problem"), "the check is empty");
    choose(&mut shell, "craft-sim-step-0-add", 3);
    assert!(!shell.paints("craft-sim-problem"));
    assert!(shell.paints("craft-sim-step-0-failure"));
    shell.click("craft-sim-step-0-down");
    assert!(shell.paints("craft-sim-step-1-failure"));
    assert!(!shell.paints("craft-sim-step-0-failure"));
    shell.click("craft-sim-step-0-remove");
    assert!(!shell.paints("craft-sim-step-1"));
}

#[gpui::test]
fn plans_are_saved_renamed_opened_and_deleted(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_saved", Game::Poe1, cx) else {
        return;
    };
    make_plan(&mut shell);
    shell.click("craft-sim-items");
    shell.cx.dispatch_action(SaveCraftPlan);
    shell.keys("a b enter");
    assert_eq!(plan_names(&mut shell, Game::Poe1), ["ab"]);
    assert_eq!(plan_names(&mut shell, Game::Poe2), Vec::<String>::new());

    // The entries: New plan, Open, Save, Save as, Rename, and Delete.
    choose(&mut shell, "craft-sim-plans", 4);
    shell.keys("secondary-a c enter");
    assert_eq!(plan_names(&mut shell, Game::Poe1), ["c"]);
    choose(&mut shell, "craft-sim-plans", 4);
    shell.keys("enter");
    assert!(!shell.paints("craft-error"), "the own name is free");

    choose(&mut shell, "craft-sim-plans", 0);
    assert!(
        !shell.paints("craft-sim-step-0"),
        "a saved plan needs no question"
    );
    choose(&mut shell, "craft-sim-plans", 1);
    shell.click("craft-sim-saved-row-0");
    assert!(shell.paints("craft-sim-step-1"), "the plan is open again");
    assert!(shell.paints("craft-sim-goal-wanted-0"));

    shell.click("craft-sim-step-1-remove");
    choose(&mut shell, "craft-sim-plans", 0);
    assert!(shell.paints("craft-sim-step-0"), "the change is not saved");
    shell.click("craft-sim-confirm-yes");
    assert!(!shell.paints("craft-sim-step-0"));

    choose(&mut shell, "craft-sim-plans", 1);
    shell.click("craft-sim-saved-row-0");
    choose(&mut shell, "craft-sim-plans", 5);
    shell.click("craft-sim-confirm-yes");
    assert_eq!(plan_names(&mut shell, Game::Poe1), Vec::<String>::new());
    assert!(shell.paints("craft-sim-step-1"), "the steps stay");
}

/// Changes the settings as another window does.
fn change_in_other_window(shell: &mut ItemsShell<'_>, change: impl FnOnce(&mut SavedCrafting)) {
    shell.cx.run_until_parked();
    let written = shell.app.read_with(shell.cx, |app, cx| {
        let session = app.session().read(cx).build_session().clone();
        session.update_saved_crafting(Game::Poe1, change)
    });
    assert!(written.is_ok(), "write the settings");
}

/// Adds a copy of the first saved plan with the name `name`.
fn copy_plan(saved: &mut SavedCrafting, name: &str) {
    let copy = saved.plans.first().cloned();
    saved.plans.extend(copy.map(|mut plan| {
        name.clone_into(&mut plan.name);
        plan
    }));
}

#[gpui::test]
fn the_dialogs_know_the_plans_of_another_window(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_windows", Game::Poe1, cx) else {
        return;
    };
    make_plan(&mut shell);
    shell.cx.dispatch_action(SaveCraftPlan);
    shell.keys("a enter");
    change_in_other_window(&mut shell, |saved| copy_plan(saved, "b"));

    // The entries: New plan, Open, Save, Save as, Rename, and Delete.
    choose(&mut shell, "craft-sim-plans", 3);
    shell.keys("secondary-a b");
    assert!(shell.paints("craft-sim-name-taken"), "Save tells it");
    shell.keys("escape");
    choose(&mut shell, "craft-sim-plans", 4);
    shell.keys("secondary-a b enter");
    assert!(shell.paints("craft-sim-name-taken"), "Rename refuses it");
    assert_eq!(plan_names(&mut shell, Game::Poe1), ["a", "b"]);

    // The other window takes the name while the dialog is open.
    shell.keys("secondary-a c");
    change_in_other_window(&mut shell, |saved| copy_plan(saved, "c"));
    shell.keys("enter");
    assert_eq!(plan_names(&mut shell, Game::Poe1), ["a", "b", "c"]);

    choose(&mut shell, "craft-sim-plans", 1);
    assert!(shell.paints("craft-sim-saved-row-2"), "Open lists them");
}

#[gpui::test]
fn a_plan_that_another_window_deleted_is_not_saved(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_gone", Game::Poe1, cx) else {
        return;
    };
    make_plan(&mut shell);
    shell.cx.dispatch_action(SaveCraftPlan);
    shell.keys("a enter");
    change_in_other_window(&mut shell, |saved| saved.plans.clear());
    choose(&mut shell, "craft-sim-plans", 4);
    shell.keys("secondary-a c enter");
    assert!(shell.paints("craft-error"), "the page tells it");
    assert_eq!(plan_names(&mut shell, Game::Poe1), Vec::<String>::new());
    choose(&mut shell, "craft-sim-plans", 0);
    assert!(shell.paints("craft-sim-confirm-yes"));
    assert!(shell.paints("craft-sim-step-1"), "the steps stay");
}

#[gpui::test]
fn a_plan_of_another_window_opens_without_an_own_plan(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_other_plan", Game::Poe1, cx) else {
        return;
    };
    make_plan(&mut shell);
    shell.cx.dispatch_action(SaveCraftPlan);
    shell.keys("a enter");
    shell.cx.run_until_parked();
    let mut other = SavedCrafting::default();
    change_in_other_window(&mut shell, |saved| other.plans.clone_from(&saved.plans));
    choose(&mut shell, "craft-sim-plans", 5);
    shell.click("craft-sim-confirm-yes");
    choose(&mut shell, "craft-sim-plans", 0);
    shell.click("craft-sim-confirm-yes");
    assert!(!shell.paints("craft-sim-step-0"));

    change_in_other_window(&mut shell, |saved| saved.plans = other.plans);
    choose(&mut shell, "craft-sim-plans", 1);
    shell.click("craft-sim-saved-row-0");
    assert!(shell.paints("craft-sim-step-1"));
}

#[gpui::test]
fn a_new_plan_asks_before_it_discards_a_goal(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_goal", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-part-simulator");
    want_life(&mut shell);
    choose(&mut shell, "craft-sim-plans", 0);
    assert!(shell.paints("craft-sim-goal-wanted-0"), "the goal stays");
    shell.click("craft-sim-confirm-yes");
    assert!(!shell.paints("craft-sim-goal-wanted-0"));
}

/// The test runs the tasks in a random order, so a run can end before the switch. One of the runs
/// must stop.
#[gpui::test]
fn a_switch_of_the_game_stops_the_run(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_switch", Game::Poe1, cx) else {
        return;
    };
    make_plan(&mut shell);
    let stopped = (2..12).any(|seed| {
        shell.click("craft-sim-items");
        shell.keys("secondary-a 5 0 enter");
        shell.click("craft-sim-seed");
        shell.keys(&format!("secondary-a {} enter", digits(seed)));
        let session = shell.session.clone();
        shell.cx.update(|window, cx| {
            window.dispatch_action(Box::new(RunCraftPlan), cx);
            session.update(cx, |session, cx| session.switch_game(Game::Poe2, cx));
        });
        shell.cx.run_until_parked();
        session.update(shell.cx, |session, cx| session.switch_game(Game::Poe1, cx));
        assert!(shell.paints("craft-sim-run"), "no run is left");
        // A run that ends has a result of the plan as it is.
        !shell.paints("craft-sim-chance") || shell.paints("craft-sim-stale")
    });
    assert!(stopped);
}

/// The keys that type `number`.
fn digits(number: u32) -> String {
    let digits = number.to_string();
    let keys: Vec<String> = digits.chars().map(String::from).collect();
    keys.join(" ")
}

#[gpui::test]
fn the_open_part_has_its_commands(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_sim_commands", Game::Poe1, cx) else {
        return;
    };
    let actions: [&dyn Action; 5] = [
        &RunCraftPlan,
        &StopCraftPlan,
        &AddCraftPlanStep,
        &SaveCraftPlan,
        &NewCraftPlan,
    ];
    for part in [
        "craft-part-simulator",
        "craft-part-steps",
        "craft-part-simulator",
        "craft-rarity-magic",
        "rail-item-gear",
        "rail-item-crafting",
    ] {
        shell.click(part);
        shell.cx.run_until_parked();
        let shows = !matches!(part, "craft-part-steps" | "rail-item-gear");
        for action in actions {
            let has = shell
                .cx
                .update(|window, cx| window.is_action_available(action, cx));
            assert_eq!(has, shows, "{} in {part}", action.name());
        }
    }
}
