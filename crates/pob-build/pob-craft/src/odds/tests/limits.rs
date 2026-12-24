//! The estimate for too many results, its error, and the cancel of both ways.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use pob_data_gen::game_data::AffixType::{Prefix, Suffix};

use super::fixtures::{RUN, TestAffix, TestResult, add, affix, all_of, game, rare, rolled};
use crate::item::ModKind;
use crate::odds::contexts::Contexts;
use crate::odds::model::Model;
use crate::odds::solver::Solver;
use crate::odds::{Basis, Odds, Stop, float};
use crate::pool::{AffixId, Slot};
use crate::step::Step;
use crate::target::Target;

/// Families with different weights, so that no two of them join.
fn many_classes() -> Vec<TestAffix> {
    (0..80)
        .map(|at| {
            let kind = if at % 2 == 0 { Prefix } else { Suffix };
            affix(kind, &format!("Family{at}"), 1000 + at)
        })
        .collect()
}

/// A target that stays open until the last pick.
fn late_target() -> Target {
    Target {
        min_required: 2,
        ..all_of(&[&[0], &[1], &[2], &[3]])
    }
}

#[test]
fn too_many_results_give_an_estimate() -> TestResult {
    let game = game(&many_classes())?;
    let item = rare(vec![]);
    let odds = game
        .odds(&item, &[add(6)], &late_target(), &RUN)
        .ok_or("cancelled")?;
    let Basis::Sampled { items, std_error } = odds.basis else {
        return Err(format!("not an estimate: {odds:?}").into());
    };
    assert!(items >= 200_000);
    assert!(std_error > 0.0 && std_error < odds.chance);
    Ok(())
}

#[test]
fn too_many_results_give_an_estimate_of_each_modifier() -> TestResult {
    let game = game(&many_classes())?;
    let item = rare(vec![]);
    let all = game
        .chance_by_affix(&item, &[add(6)], &RUN)
        .ok_or("cancelled")?;
    assert_eq!(all.len(), 80);
    // Every item has six different modifiers.
    let sum: f64 = all.iter().map(|(_, odds)| odds.chance).sum();
    assert!((sum - 6.0).abs() < 1e-9, "{sum}");
    Ok(())
}

#[test]
fn the_limit_counts_the_stored_items() -> TestResult {
    let game = game(&many_classes())?;
    let item = rare(vec![]);
    // One item gives 80 different ones.
    let step = Step::AddOneOf {
        affixes: (0..80).map(|at| (AffixId(at), 1 + at)).collect(),
        kind: ModKind::Crafted,
        fractured: false,
    };
    let steps = [step];
    let contexts =
        Contexts::new(&game, &item, &steps, true, &RUN).map_err(|stop| format!("{stop:?}"))?;
    let model = Model::new(&game, &item, &contexts, None).map_err(|stop| format!("{stop:?}"))?;
    let run = |limit| {
        let mut solver = Solver::new(&model, &RUN);
        solver.items_left = limit;
        solver.run(&item, &steps).map(|_| ())
    };
    assert_eq!(run(80), Ok(()));
    assert_eq!(run(79), Err(Stop::TooLarge));
    Ok(())
}

#[test]
fn an_estimate_without_a_hit_is_an_upper_bound() -> TestResult {
    let mut affixes = many_classes();
    // Its family is on the item.
    affixes.push(affix(Prefix, "Family0", 0));
    let game = game(&affixes)?;
    // Two modifiers of one family break a rule, so there is no exact way.
    let item = rare(vec![rolled(0, Slot::Prefix), rolled(80, Slot::Prefix)]);
    let target = Target {
        blocked: vec![AffixId(0)],
        ..all_of(&[])
    };
    let odds = game
        .odds(&item, &[add(1)], &target, &RUN)
        .ok_or("cancelled")?;
    let Basis::UpperBound { items } = odds.basis else {
        return Err(format!("not a bound: {odds:?}").into());
    };
    assert!((odds.chance - 3.0 / float(items)).abs() < 1e-15);
    Ok(())
}

#[test]
fn an_exact_zero_is_not_a_bound() -> TestResult {
    let game = game(&many_classes())?;
    let item = rare(vec![
        rolled(4, Slot::Prefix),
        rolled(6, Slot::Prefix),
        rolled(8, Slot::Prefix),
    ]);
    let odds = game.odds(&item, &[add(3)], &all_of(&[&[0]]), &RUN);
    assert_eq!(odds, Some(Odds::exact(0.0)));
    Ok(())
}

#[test]
fn a_cancelled_run_gives_nothing() -> TestResult {
    let game = game(&many_classes())?;
    let cancelled = AtomicBool::new(true);
    let item = rare(vec![]);
    let steps = [add(6)];
    let target = late_target();
    assert_eq!(game.odds(&item, &steps, &target, &cancelled), None);
    assert_eq!(game.chance_by_affix(&item, &steps, &cancelled), None);
    let sampled = crate::odds::sampled::odds(&game, &item, &steps, &target, &cancelled);
    assert_eq!(sampled, None);
    Ok(())
}

#[test]
fn a_cancel_stops_a_run_that_started() -> TestResult {
    let game = game(&many_classes())?;
    let cancel = AtomicBool::new(false);
    let odds = thread::scope(|scope| {
        let run = scope.spawn(|| game.odds(&rare(vec![]), &[add(6)], &late_target(), &cancel));
        thread::sleep(Duration::from_millis(20));
        cancel.store(true, Ordering::Relaxed);
        let start = Instant::now();
        run.join().map(|odds| (odds, start.elapsed()))
    });
    let (odds, wait) = odds.map_err(|_| "the run failed")?;
    assert_eq!(odds, None);
    assert!(wait < Duration::from_millis(500), "{wait:?}");
    Ok(())
}
