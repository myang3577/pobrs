//! The committed data of both games for the crafting tests, and tests of its names.

use std::sync::{Arc, OnceLock};

use pob_build::trade::TradeData;
use pob_build::{GameData, GameModParser};
use pob_core::Game;
use pob_craft::item::CraftItem;
use pob_craft::method::{Method, MethodInfo};
use pob_craft::pool::AffixId;
use pob_data_gen::crafting::CraftingData;
use pob_fixtures::{shipped_bundle, workspace_data_dir};

use super::CraftingGame;
use crate::tests::test_data_internal;

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

fn load(game: Game) -> Result<Arc<CraftingGame>, Box<dyn std::error::Error>> {
    let dir = workspace_data_dir();
    let game_data = GameData {
        data: shipped_bundle(game)?.clone(),
        mod_parser: GameModParser::empty(game),
        ..test_data_internal(game)?
    };
    let names = TradeData::load_from_dir(game, &dir)?.currency_names;
    let rules = CraftingData::from_data_dir(&dir, game)?;
    Ok(Arc::new(CraftingGame::new(
        Arc::new(game_data),
        rules,
        &names,
    )?))
}

/// The crafting engine for the committed data, loaded once.
pub(super) fn shipped(game: Game) -> Result<Arc<CraftingGame>, String> {
    static GAMES: [OnceLock<Result<Arc<CraftingGame>, String>>; 2] =
        [OnceLock::new(), OnceLock::new()];
    GAMES[usize::from(game == Game::Poe2)]
        .get_or_init(|| load(game).map_err(|error| error.to_string()))
        .clone()
}

/// The position of the base `name`.
pub(super) fn base(game: &CraftingGame, name: &str) -> Result<u32, String> {
    let bases = &game.game_data().data.bases;
    let index = bases.iter().position(|base| base.name == name);
    index
        .and_then(|index| u32::try_from(index).ok())
        .ok_or_else(|| format!("no base {name}"))
}

/// The modifier with the client id `id`.
pub(super) fn affix(game: &CraftingGame, id: &str) -> Result<AffixId, String> {
    let affixes = game.engine().affixes_with_mod_id(id);
    affixes
        .first()
        .copied()
        .ok_or_else(|| format!("no modifier {id}"))
}

/// The method with the client name `name`.
pub(super) fn method(game: &CraftingGame, item: &CraftItem, name: &str) -> Result<Method, String> {
    let found = |info: &MethodInfo| game.method_name(&info.method).as_deref() == Some(name);
    let mut methods = game.engine().methods(item).into_iter();
    methods
        .find(found)
        .map(|info| info.method)
        .ok_or_else(|| format!("no method {name}"))
}

#[test]
fn every_method_and_cost_has_a_client_name() -> TestResult {
    for (game, base_name) in [(Game::Poe1, "Vaal Regalia"), (Game::Poe2, "Sapphire Ring")] {
        let crafting = shipped(game)?;
        let item = CraftItem::new(base(&crafting, base_name)?, 86);
        let methods = crafting.engine().methods(&item);
        assert!(methods.len() > 20);
        for info in methods {
            let name = crafting.method_name(&info.method).ok_or("no name")?;
            assert!(!name.contains('/') && !name.is_empty(), "{name}");
            let cost = crafting.cost_text(&crafting.engine().cost(&info.method));
            assert!(!cost.contains("Metadata"), "{cost}");
        }
    }
    Ok(())
}

#[test]
fn lists_only_bases_that_roll_modifiers() -> TestResult {
    let crafting = shipped(Game::Poe1)?;
    let bases = crafting.bases();
    let regalia = base(&crafting, "Vaal Regalia")?;
    assert!(
        bases
            .iter()
            .any(|(index, option)| { *index == regalia && option.name == "Vaal Regalia" })
    );
    assert!(bases.len() > 500);
    Ok(())
}
