//! The entries of the items of the game.

use std::collections::HashSet;

use pob_data_gen::reference::ReferenceCategory;
use pob_fixtures::{DesktopFixture, workspace_data_dir};

use super::*;
use crate::Sessions;
use crate::assets::AssetStore;
use crate::views::items::clipboard::game_item::GameItemRarity;

fn sessions(folder: &DesktopFixture) -> Sessions {
    let sessions = Sessions::new(folder.root(), AssetStore::default());
    sessions.load_game_data(&Ok(workspace_data_dir()));
    sessions
}

/// The category and the key of the entry of an item with the lines `class`, `rarity` and `rest`.
fn entry(
    sessions: &Sessions,
    game: Game,
    (class, rarity, rest): (&str, &str, &str),
) -> Result<Option<(DatabaseCategory, String)>, Box<dyn std::error::Error>> {
    let text = format!("Item Class: {class}\nRarity: {rarity}\n{rest}");
    let item = sessions.read_game_item(game, &text).ok_or("not an item")?;
    let entry = sessions.item_entry(game, &item)?;
    Ok(entry.map(|entry| (entry.category, entry.key)))
}

#[test]
fn each_item_of_the_data_opens_an_entry_of_the_database() -> TestResult {
    let folder = DesktopFixture::new("named_entries")?;
    let sessions = sessions(&folder);
    for game in [Game::Poe1, Game::Poe2] {
        let database = Database::open(game)?;
        let keys: HashSet<(DatabaseCategory, &str)> = database
            .categories
            .iter()
            .flat_map(|rows| {
                let entries = rows.entries.iter();
                entries.map(|entry| (rows.category, entry.key.as_str()))
            })
            .collect();
        let data = database.game_data()?;
        let bundle = &data.data;
        let uniques = bundle.uniques.iter().map(|unique| &unique.name);
        let uniques = uniques.map(|name| (GameItemRarity::Unique, name));
        let bases = bundle.bases.iter().filter(|base| !base.hidden);
        let bases = bases.map(|base| (&base.name, base.item_type == "Viscera"));
        let things = bundle.runes.iter().map(|rune| (&rune.name, false));
        let things = things.chain(bundle.tattoos.iter().map(|tattoo| (&tattoo.name, false)));
        let things: Vec<_> = things.chain(bases).collect();
        let optional = things.iter().filter(|(_, optional)| *optional);
        let optional: HashSet<&String> = optional.map(|(name, _)| *name).collect();
        let things = things
            .iter()
            .map(|(name, _)| (GameItemRarity::Other, *name));
        for (rarity, name) in uniques.chain(things) {
            match sessions.named_entry(&data, rarity, name) {
                Some(id) => assert!(
                    keys.contains(&(id.category, id.key.as_str())),
                    "{game}: {id:?}"
                ),
                None => assert!(optional.contains(name), "{game}: no entry for {name}"),
            }
        }
    }
    Ok(())
}

#[test]
fn an_item_opens_its_own_entry_or_the_one_of_its_base() -> TestResult {
    use DatabaseCategory::{Bases, Gems, Runes, Tattoos, Uniques};
    let folder = DesktopFixture::new("item_entry")?;
    let sessions = sessions(&folder);
    for (game, item, category, key) in [
        (
            Game::Poe1,
            ("Belts", "Unique", "Headhunter\nLeather Belt"),
            Uniques,
            "Headhunter, Leather Belt",
        ),
        (
            Game::Poe1,
            (
                "Body Armours",
                "Unique",
                "Foulborn Skin of the Loyal\nSimple Robe",
            ),
            Uniques,
            "Skin of the Loyal, Simple Robe",
        ),
        (
            Game::Poe1,
            ("Jewels", "Unique", "Grand Spectrum\nViridian Jewel"),
            Uniques,
            "Grand Spectrum, Viridian Jewel",
        ),
        (
            Game::Poe1,
            ("Belts", "Unique", "Leather Belt\n--------\nUnidentified"),
            Bases,
            "Leather Belt",
        ),
        (
            Game::Poe1,
            ("Belts", "Rare", "Doom Cord\nLeather Belt"),
            Bases,
            "Leather Belt",
        ),
        (
            Game::Poe1,
            (
                "Rings",
                "Magic",
                "Burning Two-Stone Ring of Skill\n--------\n+15% to Cold and Lightning Resistances (implicit)",
            ),
            Bases,
            "Two-Stone Ring (Cold/Lightning)",
        ),
        (
            Game::Poe1,
            (
                "Boots",
                "Normal",
                "Two-Toned Boots\n--------\nArmour: 120\nEvasion Rating: 121",
            ),
            Bases,
            "Two-Toned Boots (Armour/Evasion)",
        ),
        (
            Game::Poe1,
            (
                "Stackable Currency",
                "Currency",
                "Tattoo of the Ngamahu Firewalker",
            ),
            Tattoos,
            "Tattoo of the Ngamahu Firewalker",
        ),
        (
            Game::Poe1,
            ("Support Gems", "Gem", "Added Fire Damage Support"),
            Gems,
            "SkillGemSupportAddedFireDamage",
        ),
        (
            Game::Poe2,
            ("Socketable", "Currency", "Desert Rune"),
            Runes,
            "Metadata/Items/SoulCores/RuneFire",
        ),
    ] {
        let found = entry(&sessions, game, item)?.ok_or(format!("no entry: {item:?}"))?;
        assert_eq!(found.0, category, "{item:?}");
        assert!(found.1.ends_with(key), "{item:?}: {}", found.1);
    }
    Ok(())
}

#[test]
fn currency_fragments_cards_and_maps_open_their_reference_entry() -> TestResult {
    use ReferenceCategory::{Currency, DivinationCards, Fragments, Maps};
    let folder = DesktopFixture::new("reference_item_entry")?;
    let sessions = sessions(&folder);
    for (game, item, category, key) in [
        (
            Game::Poe1,
            ("Stackable Currency", "Currency", "Divine Orb"),
            Currency,
            "CurrencyModValues",
        ),
        (
            Game::Poe1,
            ("Map Fragments", "Normal", "Simulacrum"),
            Fragments,
            "CurrencyAfflictionFragment",
        ),
        (
            Game::Poe1,
            ("Divination Cards", "Divination Card", "The Doctor"),
            DivinationCards,
            "DivinationCardTheDoctor",
        ),
        (
            Game::Poe1,
            ("Maps", "Rare", "Doom Chambers\nMap (Tier 16)"),
            Maps,
            "MapKeyTier16",
        ),
        (
            Game::Poe1,
            ("Maps", "Normal", "Blighted Map (Tier 14)"),
            Maps,
            "MapKeyTier14",
        ),
        (
            Game::Poe1,
            ("Maps", "Unique", "Vaults of Atziri\nMap (Tier 3)"),
            Maps,
            "MapWorldsVaalPyramidUnique",
        ),
        (
            Game::Poe2,
            ("Waystones", "Normal", "Waystone (Tier 15)"),
            Maps,
            "MapKeyTier15",
        ),
    ] {
        let found = entry(&sessions, game, item)?.ok_or(format!("no entry: {item:?}"))?;
        assert_eq!(found.0, DatabaseCategory::Reference(category), "{item:?}");
        assert!(found.1.ends_with(key), "{item:?}: {}", found.1);
    }
    Ok(())
}

#[test]
fn an_item_outside_the_database_has_no_entry() -> TestResult {
    let folder = DesktopFixture::new("item_without_entry")?;
    let sessions = sessions(&folder);
    let item = ("Quest Items", "Quest", "The Eye of Nowhere");
    assert_eq!(entry(&sessions, Game::Poe1, item)?, None);
    Ok(())
}

#[test]
fn a_captured_beast_opens_its_monster() -> TestResult {
    let folder = DesktopFixture::new("beast_entry")?;
    let sessions = sessions(&folder);
    let database = Database::open(Game::Poe1)?;
    let monsters = database.entries(DatabaseCategory::Monsters);
    for species in ["Craicic Sand Spitter", "Wild Bristle Matron"] {
        let text = format!(
            "Silverband the Drooling\n{species}\n--------\nRight-click to add this to your bestiary."
        );
        let item = ("Stackable Currency", "Rare", text.as_str());
        let (category, key) = entry(&sessions, Game::Poe1, item)?.ok_or("no entry")?;
        assert_eq!(category, DatabaseCategory::Monsters);
        let monster = monsters.iter().find(|entry| entry.key == key);
        assert_eq!(monster.map(|entry| entry.name.as_str()), Some(species));
    }
    Ok(())
}
