//! Every essence, bone, Liquid Emotion, orb, and omen of the committed game data.

use std::collections::BTreeSet;

use pob_core::Game;
use pob_data_gen::crafting::CraftingData;
use pob_fixtures::{shipped_bundle, workspace_data_dir};

use super::fixtures::{TestError, TestResult, bone_of, currency, emotion, essence_of, steps};
use crate::Crafting;
use crate::item::CraftItem;
use crate::method::NotUsable;
use crate::poe2::{
    Method,
    currency::is_supported,
    essence::{FRACTURING_ESSENCE, is_emotion},
    omens::effect_of,
};
use crate::sampler::Sampler;

fn shipped() -> Result<Crafting, TestError> {
    let bundle = shipped_bundle(Game::Poe2)?;
    Ok(Crafting::new(
        CraftingData::from_data_dir(&workspace_data_dir(), Game::Poe2)?,
        &bundle.bases,
        &bundle.item_types,
        &bundle.item_affixes,
    )?)
}

fn currency_with(game: &Crafting, action: &str) -> Result<Method, TestError> {
    let def = game
        .data()
        .currencies
        .iter()
        .find(|def| def.action == action);
    Ok(currency(&def.ok_or("no such currency")?.base_id, &[]))
}

/// One base for each item type and sub type, and every jewel, whose name decides its Liquid
/// Emotions.
fn bases(game: &Crafting) -> Vec<u32> {
    let mut seen = BTreeSet::new();
    (0..)
        .map_while(|index| game.base(index).map(|base| (index, &base.def)))
        .filter(|(_, def)| {
            let name = (def.item_type == "Jewel").then_some(&def.name);
            seen.insert((&def.item_type, &def.sub_type, name))
        })
        .map(|(index, _)| index)
        .collect()
}

/// `item` after `method`, or `None` when it cannot take it.
fn after(
    game: &Crafting,
    sampler: &mut Sampler<'_>,
    item: &CraftItem,
    method: &Method,
) -> Option<CraftItem> {
    let steps = steps(game, item, method).ok()?;
    let mut item = item.clone();
    sampler.apply(&mut item, &steps, &|_, _| 0);
    Some(item)
}

/// Normal, magic, rare, and desecrated items of each base.
fn items(game: &Crafting) -> Result<Vec<CraftItem>, TestError> {
    let mut sampler = Sampler::new(game, 31);
    let transmute = currency_with(game, "transmute_to_magic")?;
    let alchemy = currency_with(game, "transmute_to_rare")?;
    let bones = bones(game);
    let mut items = Vec::new();
    let of_levels = |base| [64, 100].map(|level| CraftItem::new(base, level));
    for normal in bases(game).into_iter().flat_map(of_levels) {
        let magic = after(game, &mut sampler, &normal, &transmute);
        let rare = after(game, &mut sampler, &normal, &alchemy);
        let desecrated = rare.as_ref().and_then(|rare| {
            bones
                .iter()
                .find_map(|bone| after(game, &mut sampler, rare, bone))
        });
        items.extend(
            [Some(normal), magic, rare, desecrated]
                .into_iter()
                .flatten(),
        );
    }
    Ok(items)
}

fn bones(game: &Crafting) -> Vec<Method> {
    let bones = game.data().bones.iter();
    bones.map(|bone| bone_of(&bone.base_id, &[])).collect()
}

/// The reasons of all items, or an empty set when one of them takes the method.
fn reasons(game: &Crafting, items: &[CraftItem], method: &Method) -> BTreeSet<String> {
    let mut reasons = BTreeSet::new();
    for item in items {
        match steps(game, item, method) {
            Ok(_) => return BTreeSet::new(),
            Err(reason) => reasons.insert(reason.to_string()),
        };
    }
    reasons
}

#[test]
fn every_method_of_the_client_works_on_some_item() -> TestResult {
    let game = shipped()?;
    let data = game.data();
    let items = items(&game)?;
    assert!(items.iter().all(|item| game.is_valid(item)));
    let known = |id: &String| !game.affixes_with_mod_id(id).is_empty();
    let mut methods = Vec::new();
    for def in &data.currencies {
        if is_emotion(&def.action) {
            methods.push((emotion(&def.base_id), true));
        } else if is_supported(&def.action) {
            methods.push((currency(&def.base_id, &[]), true));
        }
    }
    for def in &data.essences {
        // The game data bundle does not have the modifiers of some essences.
        let in_bundle = def
            .outcomes
            .iter()
            .any(|outcome| outcome.mods.iter().all(|(id, _)| known(id)));
        methods.push((essence_of(&def.base_id, &[]), in_bundle));
    }
    for def in &data.bones {
        let in_bundle = def.tag.as_ref().is_none_or(|tag| game.tag(tag).is_some());
        methods.push((bone_of(&def.base_id, &[]), in_bundle));
    }
    for (method, in_bundle) in &methods {
        let reasons = reasons(&game, &items, method);
        assert_eq!(reasons.is_empty(), *in_bundle, "{method:?}: {reasons:?}");
        assert!(*in_bundle || reasons.contains(&NotUsable::Unknown.to_string()));
    }
    Ok(())
}

#[test]
fn every_supported_omen_works_with_some_method() -> TestResult {
    let game = shipped()?;
    let items = items(&game)?;
    let methods: Vec<Method> = (game.data().currencies.iter())
        .filter(|def| is_supported(&def.action))
        .map(|def| currency(&def.base_id, &[]))
        .chain((game.data().essences.iter()).map(|def| essence_of(&def.base_id, &[])))
        .chain(bones(&game))
        .collect();
    let mut unsupported = Vec::new();
    for omen in &game.data().omens {
        if effect_of(&omen.base_id).is_none() {
            unsupported.push(omen.base_id.rsplit('/').next().unwrap_or_default());
            continue;
        }
        let works = methods
            .iter()
            .filter(|method| {
                let possible = method.possible_omens(&game);
                possible.iter().any(|other| other.base_id == omen.base_id)
            })
            .any(|method| {
                let mut method = method.clone();
                match &mut method {
                    Method::Currency { omens, .. }
                    | Method::Essence { omens, .. }
                    | Method::Bone { omens, .. } => omens.push(omen.base_id.clone()),
                    Method::Emotion { .. } => {}
                }
                reasons(&game, &items, &method).is_empty()
            });
        assert!(works, "{}", omen.name);
    }
    unsupported.sort_unstable();
    assert_eq!(
        unsupported,
        [
            "OmenOnChanceAncientOrb",
            "OmenOnChanceNotDestroy",
            "OmenOnDivineRerollImplicits",
            "OmenOnDivineSanctify",
            "OmenOnExaltConsumeQuality",
            "OmenOnVaalRemoveDoNothingOutcome",
        ]
    );
    Ok(())
}

#[test]
fn random_methods_keep_shipped_items_valid() -> TestResult {
    let game = shipped()?;
    let mut sampler = Sampler::new(&game, 47);
    for start in items(&game)?.iter().step_by(3) {
        let mut item = start.clone();
        for _ in 0..3 {
            let mut methods = game.methods(&item);
            methods.retain(|info| info.blocked.is_none());
            if methods.is_empty() {
                break;
            }
            let info = &methods[sampler.rng().below(methods.len())];
            let steps = game.steps(&item, &info.method, &game.equal_assumptions());
            let steps = steps.map_err(|reason| format!("{}: {reason}", info.name))?;
            let before = item.clone();
            sampler.apply(&mut item, &steps, &|_, _| 0);
            assert!(
                game.is_valid(&item),
                "{} on {before:?}: {item:?}",
                info.name
            );
        }
    }
    Ok(())
}

#[test]
fn the_client_has_the_essence_that_fractures() -> TestResult {
    let game = shipped()?;
    let mut essences = game.data().essences.iter();
    assert!(essences.any(|def| def.base_id == FRACTURING_ESSENCE));
    Ok(())
}
