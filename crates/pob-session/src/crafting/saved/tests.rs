//! Tests of the saved crafting state.

use pob_core::Game;
use pob_craft::item::{CraftItem, ItemMod, ModKind};
use pob_craft::method::Method;
use pob_craft::plan::{Condition, CraftPlan, PlanLimit, PlanStep};
use pob_craft::poe1;
use pob_craft::pool::Slot;
use pob_craft::target::{Requirement, Target};

use super::SavedPlan;
use crate::crafting::CraftingGame;
use crate::crafting::prices::{PriceUnit, UserPrice};
use crate::crafting::tests::{TestResult, affix, base, shipped};
use crate::tests::open_session;

fn plan(game: &CraftingGame) -> Result<CraftPlan, String> {
    let mut start = CraftItem::new(base(game, "Vaal Regalia")?, 86);
    let life = affix(game, "IncreasedLife5")?;
    start.mods.push(ItemMod::Known {
        affix: life,
        slot: Slot::Prefix,
        kind: ModKind::Crafted,
        fractured: true,
    });
    start.extra_tags = game.engine().tag("ring").into_iter().collect();
    let bench = &game.engine().data().bench[3];
    let bench_affix = affix(game, &bench.affix_id)?;
    let goal = Target::all(vec![Requirement(vec![life, bench_affix])]);
    let blocked = Target {
        blocked: vec![affix(game, "Strength6")?],
        ..Target::default()
    };
    Ok(CraftPlan {
        start,
        steps: vec![PlanStep {
            method: Method::Poe1(poe1::Method::Bench(bench.affix_id.clone())),
            repeat_until: Some(Condition::Not(Box::new(Condition::Has(blocked)))),
            branches: Vec::new(),
            blocked: None,
        }],
        goal: Condition::All(vec![Condition::Has(goal)]),
        limit: PlanLimit(100),
    })
}

#[test]
fn a_plan_comes_back_from_its_client_ids() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let plan = plan(&game)?;
    let saved = SavedPlan::new(&game, "Life".to_owned(), plan.clone());
    let text = serde_json::to_string(&saved)?;
    let bench = &game.engine().data().bench[3];
    assert!(
        text.contains(&bench.mod_id) && !text.contains(&bench.affix_id),
        "{text}"
    );
    let restored = serde_json::from_str::<SavedPlan>(&text)?.restore(&game)?;
    assert_eq!(restored.gone, [""; 0]);
    assert_eq!(restored.plan, plan);
    Ok(())
}

#[test]
fn a_plan_follows_moved_positions_and_names_what_is_gone() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let plan = plan(&game)?;
    let life = plan.start.mods[0].affix().ok_or("no modifier")?;
    let saved = SavedPlan::new(&game, "Life".to_owned(), plan);
    // The file of another client build: other positions, and ids that this one does not have.
    let text = serde_json::to_string(&saved)?
        .replace(&format!("\"{}\":{{", life.0), "\"4000000\":{")
        .replace(&format!("\"affix\":{}", life.0), "\"affix\":4000000")
        .replace(&format!("[{},", life.0), "[4000000,")
        .replace("\"Strength6\"", "\"OldStrength\"")
        .replace("\"ring\"", "\"old_tag\"");
    let restored = serde_json::from_str::<SavedPlan>(&text)?.restore(&game)?;
    assert_eq!(restored.plan.start.mods[0].affix(), Some(life));
    assert_eq!(restored.gone.len(), 2, "{:?}", restored.gone);
    assert!(restored.gone[1].contains("to Strength"));
    restored.plan.check(game.engine())?;

    let no_base = text.replace("\"Vaal Regalia\"", "\"Old Regalia\"");
    let error = serde_json::from_str::<SavedPlan>(&no_base)?.restore(&game);
    assert!(error.is_err_and(|error| error.to_string().contains("Old Regalia")));
    Ok(())
}

#[test]
fn the_settings_keep_the_state_of_each_game() -> TestResult {
    let game = shipped(Game::Poe1)?;
    let folder = std::env::temp_dir().join(format!("pobrs-crafting-{}", std::process::id()));
    let session = open_session(&folder);
    let saved = SavedPlan::new(&game, "Life".to_owned(), plan(&game)?);
    session.update_saved_crafting(Game::Poe1, |state| {
        state.league = Some("Standard".to_owned());
        state.assumptions = Some(game.engine().equal_assumptions());
        state.plans.push(saved);
        let price = UserPrice {
            amount: 0.1,
            unit: PriceUnit::Chaos,
        };
        let table = state.prices.entry("Standard".to_owned()).or_default();
        table.set_user_price("orb", Some(price));
    })?;
    let read = open_session(&folder);
    let same = read.saved_crafting(Game::Poe1) == session.saved_crafting(Game::Poe1);
    let status = read.status()?.settings_error;
    let other = read.saved_crafting(Game::Poe2);
    std::fs::remove_dir_all(&folder)?;
    assert_eq!(status, None);
    assert!(same);
    assert_eq!(other, super::SavedCrafting::default());
    Ok(())
}
