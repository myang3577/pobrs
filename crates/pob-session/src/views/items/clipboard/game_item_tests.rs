//! Tests with item texts of both games.

use pob_core::Game;
use pob_fixtures::{DesktopFixture, desktop_game_data, desktop_tree, item_base};

use super::game_item::{GameItem, GameItemRarity, is_game_item_text};
use crate::Sessions;
use crate::assets::AssetStore;
use crate::tests::{test_data_internal, test_data_with_bases};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn read(text: &str) -> Result<GameItem, &'static str> {
    GameItem::read(text, None).ok_or("not an item of the game")
}

fn page(text: &str) -> Result<String, &'static str> {
    Ok(read(text)?.wiki_page().to_owned())
}

const MAGIC_MAUL: &str = "Item Class: Two Hand Maces\r
Rarity: Magic\r
Crackling Temple Maul of the Brute\r
--------\r
Physical Damage: 35-72\r
Lightning Damage: 1-50 (lightning)\r
--------\r
Item Level: 32\r
--------\r
{ Prefix Modifier \"Crackling\" (Tier: 7) — Damage, Elemental, Lightning, Attack }\r
Adds 1(1-4) to 50(46-66) Lightning Damage\r
{ Suffix Modifier \"of the Brute\" (Tier: 8) — Attribute }\r
+8(5-8) to Strength\r
";

#[test]
fn reads_a_rare_item() -> TestResult {
    let item = read(
        "Item Class: Bows\nRarity: Rare\nOblivion Strike\nRider Bow\n--------\nItem Level: 80\n",
    )?;
    assert_eq!(item.class, "Bows");
    assert_eq!(item.rarity, GameItemRarity::Rare);
    assert_eq!(item.title.as_deref(), Some("Oblivion Strike"));
    assert_eq!(item.base_type, "Rider Bow");
    assert_eq!(item.wiki_page(), "Rider Bow");
    Ok(())
}

#[test]
fn a_unique_item_has_the_page_of_its_name() -> TestResult {
    for (name, expected) in [
        ("Subsume the Source", "Subsume the Source"),
        ("Foulborn Headhunter", "Headhunter"),
    ] {
        let text = format!("Item Class: Belts\nRarity: Unique\n{name}\nLeather Belt\n--------\n");
        assert_eq!(page(&text)?, expected);
    }
    Ok(())
}

#[test]
fn an_unidentified_item_has_the_page_of_its_base() -> TestResult {
    let text = "Item Class: Belts\nRarity: Unique\nSuperior Leather Belt\n--------\nUnidentified\n";
    assert_eq!(page(text)?, "Leather Belt");
    assert_eq!(read(text)?.title, None);
    Ok(())
}

#[test]
fn the_words_before_a_base_are_not_a_part_of_it() -> TestResult {
    for (rarity, name) in [
        ("Normal", "Superior Divine Crown"),
        ("Normal", "Exceptional Divine Crown"),
        ("Normal", "Synthesised Divine Crown"),
        ("Rare", "Grim Peak\nSynthesised Divine Crown"),
        ("Unique", "Kaom's Heart\nVestigial Divine Crown"),
    ] {
        let item = read(&format!(
            "Item Class: Helmets\nRarity: {rarity}\n{name}\n--------\n"
        ))?;
        assert_eq!(item.base_type, "Divine Crown");
    }
    Ok(())
}

#[test]
fn the_affix_names_give_the_base_of_a_magic_item() -> TestResult {
    assert_eq!(page(MAGIC_MAUL)?, "Temple Maul");
    Ok(())
}

#[test]
fn the_game_data_gives_the_base_of_a_magic_item_without_affix_lines() -> TestResult {
    let data = test_data_with_bases(
        Game::Poe1,
        &[("Iron Ring", "Ring"), ("Two-Stone Ring", "Ring")],
    )?;
    let text = "Item Class: Rings\nRarity: Magic\nBurning Two-Stone Ring of Skill\n--------\n";
    let item = GameItem::read(text, Some(&data.data)).ok_or("not an item of the game")?;
    assert_eq!(item.base_type, "Two-Stone Ring");
    assert_eq!(read(text)?.base_type, "Burning Two-Stone Ring of Skill");
    Ok(())
}

#[test]
fn the_class_gives_the_base_of_a_magic_item_that_the_game_data_does_not_have() -> TestResult {
    for (class, name, expected) in [
        (
            "Tablet",
            "Breeding Delirium Tablet of Phobia",
            "Delirium Tablet",
        ),
        ("Tablet", "Irradiated Tablet of Phobia", "Irradiated Tablet"),
        ("Relics", "Urn Relic of Honour", "Urn Relic"),
        ("Idols", "Burning Minor Idol", "Minor Idol"),
        (
            "Waystones",
            "Chilling Waystone (Tier 15) of Ice",
            "Waystone (Tier 15)",
        ),
        ("Maps", "Chilling Map (Tier 16) of Ice", "Map (Tier 16)"),
        (
            "Maps",
            "Chilling Blighted Map (Tier 14)",
            "Blighted Map (Tier 14)",
        ),
        ("Maps", "Chilling Vaal Temple Map of Ice", "Vaal Temple Map"),
    ] {
        let text = format!("Item Class: {class}\nRarity: Magic\n{name}\n--------\n");
        assert_eq!(read(&text)?.base_type, expected);
    }
    let text = "Item Class: Tablet\nRarity: Magic\nBreeding Delirium Precursor Tablet\n--------\n\
                { Prefix Modifier \"Breeding\" }\n7% increased Pack Size in Map\n";
    assert_eq!(read(text)?.base_type, "Delirium Precursor Tablet");
    Ok(())
}

#[test]
fn an_item_that_the_character_cannot_use_has_a_name_too() -> TestResult {
    let text = "Item Class: Rings\nRarity: Rare\nYou cannot use this item. Its stats will be \
                ignored\n--------\nGale Loop\nRuby Ring\n--------\n";
    let item = read(text)?;
    assert_eq!(item.title.as_deref(), Some("Gale Loop"));
    assert_eq!(item.base_type, "Ruby Ring");
    assert_eq!(
        item.text,
        "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------"
    );
    Ok(())
}

#[test]
fn a_vaal_gem_has_its_own_name() -> TestResult {
    let vaal = "Item Class: Skill Gems\nRarity: Gem\nArc\n--------\nVaal, Spell\nLevel: 20 (Max)\n\
                --------\nAn arc of lightning.\n--------\nVaal Arc\n--------\nSouls Per Use: 25\n";
    assert_eq!(page(vaal)?, "Vaal Arc");
    let normal = "Item Class: Skill Gems\nRarity: Gem\nArc of Surging\n--------\nSpell\n";
    assert_eq!(page(normal)?, "Arc of Surging");
    Ok(())
}

#[test]
fn a_transfigured_vaal_gem_has_the_page_of_the_vaal_gem() -> TestResult {
    let text = "Item Class: Skill Gems\nRarity: Gem\nArc of Surging\n--------\nVaal, Spell\n\
                --------\nVaal Arc\n--------\nSouls Per Use: 25\n";
    let data = pob_fixtures::shipped_bundle(Game::Poe1)?;
    let item = GameItem::read(text, Some(data)).ok_or("not an item of the game")?;
    assert_eq!(item.base_type, "Vaal Arc of Surging");
    assert_eq!(item.wiki_page(), "Vaal Arc");
    Ok(())
}

#[test]
fn currency_has_the_page_of_its_name() -> TestResult {
    let text = "Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack \
                Size: 3/20\n";
    assert_eq!(page(text)?, "Divine Orb");
    assert_eq!(read(text)?.rarity, GameItemRarity::Other);
    Ok(())
}

#[test]
fn a_viscera_has_no_rarity_line_and_strips_its_tier_word() -> TestResult {
    for (name, expected) in [
        ("Greater Scorched Arm", "Scorched Arm"),
        ("Lesser Scorched Arm", "Scorched Arm"),
        ("Scorched Arm", "Scorched Arm"),
        ("Coven Queen's Crown", "Coven Queen's Crown"),
    ] {
        let text = format!("Item Class: Viscera\n{name}\n--------\nUpper Limb\n--------\n");
        let item = read(&text)?;
        assert_eq!(item.rarity, GameItemRarity::Normal);
        assert_eq!(item.title, None);
        assert_eq!(item.base_type, expected);
    }
    // Other classes keep tier words that are part of their name.
    let gem =
        read("Item Class: Support Gems\nRarity: Gem\nGreater Multiple Projectiles Support\n")?;
    assert_eq!(gem.base_type, "Greater Multiple Projectiles Support");
    Ok(())
}

#[test]
fn other_texts_are_not_items_of_the_game() -> TestResult {
    let data = test_data_internal(Game::Poe2)?;
    for text in [
        "",
        "hello",
        "Item Class: Rings",
        "Item Class: Rings\nRarity: Rare",
        "Item Class: Rings\nRarity: Rare\n--------\n",
        "Rarity: Rare\nGale Loop\nRuby Ring",
    ] {
        assert_eq!(GameItem::read(text, Some(&data.data)), None, "{text}");
    }
    assert!(is_game_item_text(MAGIC_MAUL));
    assert!(!is_game_item_text("Rarity: Rare\nGale Loop\nRuby Ring"));
    Ok(())
}

#[test]
fn a_map_has_one_page_for_all_tiers_and_a_waystone_has_one_for_each() -> TestResult {
    for (class, name, expected) in [
        ("Maps", "Map (Tier 16)", "Map"),
        ("Maps", "Blighted Map (Tier 14)", "Blighted Map"),
        ("Waystones", "Waystone (Tier 15)", "Waystone (Tier 15)"),
    ] {
        let text = format!("Item Class: {class}\nRarity: Rare\nGrim Way\n{name}\n--------\n");
        assert_eq!(page(&text)?, expected);
    }
    Ok(())
}

#[test]
fn a_name_has_no_invisible_characters() -> TestResult {
    let text = "Item Class: Skill Gems\nRarity: Gem\n\u{200b}Arc\n--------\nSpell\n";
    assert_eq!(page(text)?, "Arc");
    Ok(())
}

#[test]
fn the_sessions_read_an_item_with_the_data_of_its_game() -> TestResult {
    let fixture = DesktopFixture::new("game_item_data")?;
    let mut data = desktop_game_data(Game::Poe2)?;
    data.bases = vec![serde_json::from_value(item_base("Ruby Ring", "Ring", &[]))?];
    let dir = fixture.write_game_data_with_tree("data", &desktop_tree(Game::Poe2)?, &data)?;
    let sessions = Sessions::new(fixture.root(), AssetStore::default());
    sessions.load_game_data(&Ok(dir));
    let text = "Item Class: Rings\nRarity: Magic\nHale Ruby Ring of Skill\n--------\n";
    let base = |game| {
        let item = sessions.read_game_item(game, text);
        item.map(|item| item.base_type)
    };
    assert_eq!(base(Game::Poe2).as_deref(), Some("Ruby Ring"));
    assert_eq!(base(Game::Poe1).as_deref(), Some("Hale Ruby Ring of Skill"));
    Ok(())
}
