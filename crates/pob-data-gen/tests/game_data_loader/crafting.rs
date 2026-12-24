//! Loads the committed crafting files and checks facts of the game clients.

use std::path::Path;

use pob_core::Game;

use pob_data_gen::crafting::{CraftingData, EssenceUse, ModLimits};

fn committed(game: Game) -> Result<CraftingData, String> {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    CraftingData::from_data_dir(&data, game)
}

const RARE: ModLimits = ModLimits {
    min_mods: 4,
    max_mods: 6,
    max_prefixes: 3,
    max_suffixes: 3,
};

#[test]
fn poe1_file_has_the_client_facts() -> Result<(), String> {
    let data = committed(Game::Poe1)?;
    assert_eq!(data.rarities.rare, RARE);
    let scorched = data
        .fossils
        .iter()
        .find(|fossil| fossil.name == "Scorched Fossil")
        .ok_or("no Scorched Fossil")?;
    assert_eq!(
        scorched.tag_weights,
        [("fire".to_owned(), 1000), ("cold".to_owned(), 0)]
    );
    let whispering = data
        .essences
        .iter()
        .find(|essence| essence.name == "Whispering Essence of Hatred")
        .ok_or("no Whispering Essence of Hatred")?;
    assert_eq!(whispering.usage, EssenceUse::UpgradeNormal);
    assert_eq!(whispering.max_mod_level, Some(35));
    for option in &data.bench {
        assert!(data.mods.contains_key(&option.mod_id), "{}", option.mod_id);
    }
    assert_eq!(data.harvest.len(), 43);
    Ok(())
}

#[test]
fn poe2_file_has_the_client_facts() -> Result<(), String> {
    let data = committed(Game::Poe2)?;
    assert_eq!(data.rarities.rare, RARE);
    for (name, level) in [
        ("Exalted Orb", 0),
        ("Greater Exalted Orb", 35),
        ("Perfect Exalted Orb", 50),
    ] {
        let orb = data
            .currencies
            .iter()
            .find(|currency| currency.name == name)
            .ok_or_else(|| format!("no {name}"))?;
        assert_eq!(orb.min_mod_level, level, "{name}");
    }
    let gnawed = data
        .bones
        .iter()
        .find(|bone| bone.name == "Gnawed Rib")
        .ok_or("no Gnawed Rib")?;
    assert_eq!(gnawed.max_item_level, Some(64));
    assert_eq!(
        data.mods["LocalIncreasedAccuracy7"].families,
        ["IncreasedAccuracy"]
    );
    Ok(())
}
