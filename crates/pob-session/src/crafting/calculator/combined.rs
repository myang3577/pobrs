//! Methods that use several items at once, for [`super::CalculatorQuery::extra`].

use pob_craft::item::CraftItem;
use pob_craft::method::{Method, MethodInfo};
use pob_craft::poe1;

use crate::crafting::CraftingGame;

/// Each pair of fossils in one resonator, and each method with one of the omens that can change
/// it. It has no omens that the current league does not have.
#[must_use]
pub fn combined_methods(game: &CraftingGame, item: &CraftItem) -> Vec<Method> {
    let engine = game.engine();
    let listed: Vec<Method> = engine
        .methods(item)
        .into_iter()
        .map(|info: MethodInfo| info.method)
        .collect();
    let fossils: Vec<&String> = listed
        .iter()
        .filter_map(|method| match method {
            Method::Poe1(poe1::Method::Fossils { fossils, .. }) => fossils.first(),
            _ => None,
        })
        .collect();
    let pairs = fossils.iter().enumerate().flat_map(|(at, first)| {
        let others = fossils[at + 1..].iter();
        others.filter_map(move |second| {
            let pair = vec![(*first).clone(), (*second).clone()];
            poe1::Method::fossils(engine, item, pair).map(Method::Poe1)
        })
    });
    let with_omen = listed.iter().flat_map(|method| {
        let Method::Poe2(method) = method else {
            return Vec::new();
        };
        let omens = method.possible_omens(engine).into_iter();
        omens
            .filter(|omen| !omen.disabled)
            .map(|omen| {
                let omen = [omen.base_id.clone()];
                Method::Poe2(method.clone().with_omens(engine, &omen))
            })
            .collect()
    });
    pairs.chain(with_omen).collect()
}
