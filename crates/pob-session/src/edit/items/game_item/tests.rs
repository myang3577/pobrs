//! Items as each game copies them, with the shipped data.

use std::path::Path;
use std::sync::OnceLock;

use pob_build::CancelToken;
use pob_core::Game;

use super::best_change;
use crate::assets::AssetStore;
use crate::views::items::pool::comparison_heading;
use crate::{BuildSession, SessionKind, Sessions};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// Worn items. The unique ring in the first slot is better than the ring in the second one.
const WORN: &str = "<Item id=\"1\">Rarity: RARE\nOld Bow\nShort Bow</Item>\
    <Item id=\"2\">Rarity: RARE\nOld Loop\nIron Ring\n+10 to maximum Life</Item>\
    <Item id=\"3\">Rarity: UNIQUE\nGood Loop\nIron Ring\n+90 to maximum Life</Item>\
    <Item id=\"4\">Rarity: RARE\nOld Belt\nLeather Belt</Item>\
    <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Ring 1\" itemId=\"3\"/>\
    <Slot name=\"Ring 2\" itemId=\"2\"/><Slot name=\"Belt\" itemId=\"4\"/></ItemSet>";

/// The sessions of the tests. The load of the data of both games takes the most time.
fn sessions() -> &'static Sessions {
    static SESSIONS: OnceLock<Sessions> = OnceLock::new();
    SESSIONS.get_or_init(|| {
        let folder = std::env::temp_dir().join("pobrs-unused-user-folder");
        let sessions = Sessions::new(&folder, AssetStore::default());
        sessions.load_game_data(&Ok(pob_fixtures::workspace_data_dir()));
        sessions
    })
}

/// A Ranger with a bow, two rings, a belt, and a free jewel socket.
fn build(game: Game) -> TestResult<BuildSession> {
    let (_, session) = sessions().open(SessionKind::Windowless, game);
    let (root, tree, nodes, skill, items) = match game {
        Game::Poe1 => (
            "PathOfBuilding",
            "3_30",
            "6230",
            "Split Arrow",
            WORN.to_owned(),
        ),
        Game::Poe2 => (
            "PathOfBuilding2",
            "1_0",
            "50459,13828,1140,15507,48401,61312,21280,30047,18882,29941,28268,61104,60735",
            "Lightning Arrow",
            WORN.replace("Short Bow", "Shortbow").replace(
                "Leather Belt",
                "Utility Belt\nImplicits: 1\nHas 2 Charm Slots",
            ),
        ),
    };
    session.import_build(&format!(
        "<{root}><Build level=\"90\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"{tree}\" classId=\"2\" nodes=\"{nodes}\"/></Tree>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"{skill}\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
         </Skill></SkillSet></Skills><Items activeItemSet=\"1\">{items}</Items></{root}>"
    ))?;
    Ok(session)
}

/// The text of a fixture, with the line ends that the game writes on Windows.
fn text(game: Game, name: &str) -> TestResult<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/edit/items/game_item/fixtures")
        .join(game.to_string())
        .join(format!("{name}.txt"));
    let text = std::fs::read_to_string(path)?.replace("\r\n", "\n");
    Ok(text.replace('\n', "\r\n"))
}

/// The heading and the stat changes of an item, each with a mark for better or worse.
fn effect(session: &BuildSession, game: Game, text: &str) -> TestResult<Option<Vec<String>>> {
    let item = sessions()
        .read_game_item(game, text)
        .ok_or("not an item of the game")?;
    let comparison = match session.game_item_comparison(game, &item)? {
        Some(snapshot) => best_change(&snapshot, &CancelToken::new())?,
        None => None,
    };
    Ok(comparison.map(|comparison| {
        let deltas = comparison.deltas.iter().map(|delta| {
            let mark = if delta.improved { "good" } else { "bad" };
            format!("{mark}: {}", delta.line)
        });
        std::iter::once(comparison_heading(&comparison))
            .chain(deltas)
            .collect()
    }))
}

/// Checks the heading of the fixture `name` and that its stat changes contain `changes`.
fn check(session: &BuildSession, game: Game, (name, heading, changes): Expected) -> TestResult {
    let lines = effect(session, game, &text(game, name)?)?.ok_or(name)?;
    assert_eq!(lines[0], heading, "{game} {name}");
    for change in changes {
        assert!(
            lines.iter().any(|line| line == change),
            "{game} {name}: {change} is not in {lines:#?}"
        );
    }
    Ok(())
}

type Expected<'a> = (&'a str, &'a str, &'a [&'a str]);

#[test]
fn a_poe1_item_shows_what_it_changes() -> TestResult {
    let session = build(Game::Poe1)?;
    let items: [Expected; 7] = [
        (
            "magic_ring",
            "Equip in Ring 2 (replacing Old Loop)",
            &[
                "good: +8 Total Life (+0.7%)",
                "good: +25% Fire Resistance",
                "good: +15% Cold Resistance",
            ],
        ),
        (
            "rare_ring",
            "Equip in Ring 2 (replacing Old Loop)",
            &[
                "good: +50 Total Life (+4.1%)",
                "good: +30 Total Mana (+5.2%)",
                "good: +25% Fire Resistance",
                "good: +20% Cold Resistance",
            ],
        ),
        (
            "rare_gloves",
            "Equip in Gloves",
            &[
                "good: +63 Total Life (+5.1%)",
                "good: +636 Evasion rating (+3,975.0%)",
                "good: +16% Fire Resistance",
                "good: +16% Chaos Resistance",
            ],
        ),
        (
            "rare_bow",
            "Equip in Weapon 1 (replacing Old Bow)",
            &[
                "good: +0.33 Attack Rate (+20.0%)",
                "good: +62.4 Hit DPS (+3,758.8%)",
                "bad: +24 Dexterity Required",
            ],
        ),
        (
            "unique_belt",
            "Equip in Belt (replacing Old Belt)",
            &["good: +49 Strength", "good: +52 Dexterity"],
        ),
        (
            "rare_jewel",
            "Equip in Jewel Socket #1",
            &[
                "good: +86 Total Life (+7.0%)",
                "good: +9% Lightning Resistance",
            ],
        ),
        ("magic_flask", "Activate", &["good: +2,325 Armour"]),
    ];
    for item in items {
        check(&session, Game::Poe1, item)?;
    }
    Ok(())
}

#[test]
fn a_poe2_item_shows_what_it_changes() -> TestResult {
    let session = build(Game::Poe2)?;
    let items: [Expected; 7] = [
        (
            "magic_ring",
            "Equip in Ring 2 (replacing Old Loop)",
            &[
                "good: +8 Total Life (+0.7%)",
                "good: +25% Fire Resistance",
                "good: +15% Cold Resistance",
            ],
        ),
        (
            "rare_ring",
            "Equip in Ring 2 (replacing Old Loop)",
            &[
                "good: +50 Total Life (+4.1%)",
                "good: +30 Total Mana (+7.4%)",
                "good: +25% Fire Resistance",
                "good: +20% Cold Resistance",
            ],
        ),
        (
            "rare_body_armour",
            "Equip in Body Armour",
            &[
                "good: +32 Strength",
                "good: +2,939 Armour",
                "bad: +121 Strength Required",
            ],
        ),
        (
            "rare_bow",
            "Equip in Weapon 1 (replacing Old Bow)",
            &[
                "good: +0.07 Attack Rate (+5.6%)",
                "good: +150.9 Hit DPS (+1,234.6%)",
            ],
        ),
        (
            "unique_belt",
            "Equip in Belt (replacing Old Belt)",
            &[
                "good: +2,000 Evasion rating (+8,695.7%)",
                "good: +30.0% Movement Speed Modifier",
            ],
        ),
        (
            "magic_jewel",
            "Equip in Jewel Socket #1",
            &["good: +0.05 Attack Rate (+4.0%)"],
        ),
        ("magic_charm", "Activate", &["good: +25% Fire Resistance"]),
    ];
    for item in items {
        check(&session, Game::Poe2, item)?;
    }
    Ok(())
}

#[test]
fn an_item_that_a_build_cannot_use_shows_nothing() -> TestResult {
    for (game, texts) in [
        (
            Game::Poe1,
            [
                "Item Class: Rings\nRarity: Normal\nRuby Ring\n--------\nItem Level: 84\n--------\n\
                 +25% to Fire Resistance (implicit)",
                "Item Class: Rings\nRarity: Rare\nRuby Ring\n--------\nItem Level: 84\n--------\n\
                 +25% to Fire Resistance (implicit)\n--------\nUnidentified",
                "Item Class: Maps\nRarity: Rare\nDire Bluff\nMap (Tier 16)\n--------\nItem Level: 84\n\
                 --------\n+25% to Fire Resistance",
                "Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\n\
                 Stack Size: 3/20",
                "Item Class: Support Gems\nRarity: Gem\nAdded Fire Damage Support\n--------\n\
                 Level: 20",
            ],
        ),
        (
            Game::Poe2,
            [
                "Item Class: Rings\nRarity: Normal\nRuby Ring\n--------\nItem Level: 84\n--------\n\
                 +25% to Fire Resistance (implicit)",
                "Item Class: Rings\nRarity: Magic\nRuby Ring\n--------\nItem Level: 84\n--------\n\
                 +25% to Fire Resistance (implicit)\n--------\nUnidentified (Tier 4)",
                "Item Class: Waystones\nRarity: Rare\nTwisted Vector\nWaystone (Tier 14)\n--------\n\
                 Item Level: 82\n--------\n+25% to Fire Resistance",
                "Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\n\
                 Stack Size: 3/20",
                "Item Class: Skill Gems\nRarity: Gem\nMirage Archer\n--------\nLevel: 14",
            ],
        ),
    ] {
        let session = build(game)?;
        for text in texts {
            assert_eq!(effect(&session, game, text)?, None, "{game} {text}");
        }
    }
    Ok(())
}

#[test]
fn an_item_that_changes_nothing_in_its_best_place_shows_nothing() -> TestResult {
    let text = "Item Class: Rings\nRarity: Rare\nSame Loop\nIron Ring\n--------\nItem Level: 80\n\
                --------\n+10 to maximum Life";
    for game in [Game::Poe1, Game::Poe2] {
        assert_eq!(effect(&build(game)?, game, text)?, None, "{game}");
    }
    Ok(())
}

#[test]
fn only_an_open_build_of_the_game_shows_the_item() -> TestResult {
    for (game, other) in [(Game::Poe1, Game::Poe2), (Game::Poe2, Game::Poe1)] {
        let ring = text(game, "rare_ring")?;
        let (_, empty) = sessions().open(SessionKind::Windowless, game);
        assert_eq!(effect(&empty, game, &ring)?, None, "{game}");
        assert_eq!(effect(&build(other)?, game, &ring)?, None, "{game}");
    }
    Ok(())
}

#[test]
fn a_build_that_is_not_active_shows_the_item() -> TestResult {
    for (game, other) in [(Game::Poe1, Game::Poe2), (Game::Poe2, Game::Poe1)] {
        let session = build(game)?;
        session.switch_game(other)?;
        assert_eq!(session.active_game(), other);
        let ring = effect(&session, game, &text(game, "rare_ring")?)?;
        assert!(ring.is_some(), "{game}");
    }
    Ok(())
}

#[test]
fn the_comparison_does_not_change_the_build() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let session = build(game)?;
        let state = || -> TestResult<_> {
            let view = session.build_view()?.ok_or("missing build")?;
            Ok((
                session.revision()?,
                session.is_dirty(),
                session.can_undo(),
                view.all_items.len(),
            ))
        };
        let before = state()?;
        assert!(effect(&session, game, &text(game, "rare_ring")?)?.is_some());
        assert_eq!(state()?, before, "{game}");
    }
    Ok(())
}
