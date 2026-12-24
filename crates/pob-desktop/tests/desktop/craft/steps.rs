//! The Step by step part: the methods, the omens, the fossils, the reveal, and the history.

use gpui::TestAppContext;
use pob_core::Game;

use super::{open_craft, open_ring};

const ALCHEMY: &str = "craft-method-Orb of Alchemy";
const CHAOS: &str = "craft-method-Chaos Orb";
const EXALTED: &str = "craft-method-Exalted Orb";

#[gpui::test]
fn methods_change_the_item_and_the_history_goes_back_and_forth(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_history", Game::Poe1, cx) else {
        return;
    };
    shell.click(EXALTED);
    assert!(
        shell.craft_steps().is_empty(),
        "a normal item does not take an Exalted Orb"
    );
    shell.click(ALCHEMY);
    let rare = shell.craft_mods();
    assert!(rare.len() >= 4, "a rare item has 4 modifiers: {rare:?}");
    shell.click(CHAOS);
    let last = shell.craft_mods();
    let steps = |shell: &mut super::ItemsShell<'_>| {
        let rows = shell.craft_steps();
        rows.into_iter()
            .map(|(_, undone)| undone)
            .collect::<Vec<_>>()
    };
    assert_eq!(steps(&mut shell), [false, false]);
    assert_eq!(shell.bench(|bench| bench.used().len()), 2);
    assert!(shell.paints("craft-used"));

    shell.click("craft-undo");
    assert_eq!(steps(&mut shell), [false, true]);
    assert_eq!(shell.craft_mods(), rare);
    shell.click("craft-redo");
    assert_eq!(shell.craft_mods(), last);
    shell.click("craft-history-0");
    assert_eq!(shell.craft_mods(), rare, "a row goes to the item after it");
    shell.click("craft-restart");
    assert_eq!(shell.craft_mods(), Vec::<String>::new());
}

#[gpui::test]
fn the_search_shows_the_methods_with_the_text(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_search", Game::Poe1, cx) else {
        return;
    };
    assert!(shell.paints(CHAOS));
    shell.click("craft-method-search");
    shell.keys("a l c h");
    assert!(shell.paints(ALCHEMY));
    assert!(!shell.paints(CHAOS));
}

#[gpui::test]
fn fossils_wait_for_use_and_go_into_one_resonator(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_fossils", Game::Poe1, cx) else {
        return;
    };
    shell.click(ALCHEMY);
    shell.click("craft-group-fossils");
    shell.click("craft-method-Scorched Fossil");
    shell.click("craft-method-Frigid Fossil");
    assert_eq!(shell.craft_steps().len(), 1, "a fossil waits for Use");
    shell.click("craft-fossils-use");
    assert_eq!(shell.craft_steps().len(), 2);
    let mods = shell.craft_mods();
    assert!(
        mods.len() >= 4 && !mods.iter().any(|name| name.starts_with("Life")),
        "the mix has no life modifiers: {mods:?}"
    );
    assert_eq!(
        shell
            .bench(|bench| bench
                .used()
                .into_iter()
                .map(|cost| cost.base_id)
                .collect::<Vec<_>>())
            .len(),
        4,
        "an orb, 2 fossils, and a resonator"
    );
}

#[gpui::test]
fn an_omen_joins_only_the_next_currency_that_it_can_change(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_omens", Game::Poe2, cx) else {
        return;
    };
    shell.click(ALCHEMY);
    shell.click("craft-omen-Omen of Sinistral Erasure");
    shell.click(EXALTED);
    let used = |shell: &mut super::ItemsShell<'_>| {
        shell.bench(|bench| {
            let used = bench.used().into_iter();
            used.filter(|cost| cost.base_id.contains("Omen"))
                .map(|cost| cost.count)
                .sum::<u32>()
        })
    };
    assert_eq!(
        used(&mut shell),
        0,
        "an Exalted Orb does not take this omen"
    );
    let suffixes = |shell: &mut super::ItemsShell<'_>| {
        shell.bench(|bench| {
            let rows = bench.mods().into_iter();
            rows.filter(|row| row.slot == pob_craft::pool::Slot::Suffix)
                .map(|row| row.name)
                .collect::<Vec<_>>()
        })
    };
    let before = suffixes(&mut shell);
    shell.click(CHAOS);
    assert_eq!(used(&mut shell), 1);
    let after = suffixes(&mut shell);
    assert!(
        before.iter().all(|name| after.contains(name)),
        "only a prefix leaves the item"
    );
    shell.click(CHAOS);
    assert_eq!(used(&mut shell), 1, "a use spends the omen");
    assert!(shell.paints("craft-steps-estimate"));
}

#[gpui::test]
fn a_reveal_blocks_the_methods_until_the_user_picks_a_modifier(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_reveal", Game::Poe2, cx) else {
        return;
    };
    shell.click(ALCHEMY);
    shell.click("craft-group-bones");
    shell.click("craft-method-Preserved Collarbone");
    assert!(shell.paints("craft-reveal-2"));
    let picked = shell.bench(|bench| bench.choice().map(|choice| choice.options[1].name.clone()));
    shell.click("craft-reveal-1");
    assert!(!shell.paints("craft-reveal-0"));
    assert!(picked.is_some_and(|name| shell.craft_mods().contains(&name)));
}

#[gpui::test]
fn a_game_without_crafting_rules_shows_the_reason(cx: &mut TestAppContext) {
    let Some(mut shell) = open_craft("craft_no_rules", Game::Poe1, cx) else {
        return;
    };
    assert!(shell.paints("craft-start-base"));
    shell.click("rail-game-poe2");
    shell.click("rail-item-crafting");
    assert!(!shell.paints("craft-start-base"));
    assert!(shell.paints("craft-error"));
}

#[gpui::test]
fn a_history_row_shows_the_cost_of_its_step(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_row_cost", Game::Poe2, cx) else {
        return;
    };
    shell.click(ALCHEMY);
    shell.click("craft-omen-Omen of Sinistral Erasure");
    shell.click(CHAOS);
    shell.click("craft-remove-0");
    let costs = shell.bench(|bench| {
        let rows = bench.history().into_iter();
        rows.map(|row| bench.game().cost_text(&row.cost))
            .collect::<Vec<_>>()
    });
    assert!(costs[1].contains("Omen of Sinistral Erasure"), "{costs:?}");
    assert_eq!(costs[2], "", "an edit is free");
    shell.bounds(&format!("craft-history-cost-0-{}", costs[0]));
    shell.bounds(&format!("craft-history-cost-1-{}", costs[1]));
    assert!(!shell.paints("craft-history-cost-2-"));
}
