//! Tests for the import of the user data of upstream Path of Building.

use std::fs;

use pob_core::Game;

use super::shared_items_tests::TempDir;
use super::upstream::{UpstreamFolder, read_shared};
use crate::Sessions;
use crate::assets::AssetStore;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// An upstream `Settings.xml` as upstream `main:SaveSettings` writes it.
const POE1_SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding>
	<Mode mode="LIST"/>
	<SharedItems>
		<Item>
Rarity: RARE
Doom Bite
Steel Ring
+10 to Strength
		</Item>
		<ItemSet title="Boss set">
			<Item slotName="Ring 1">
Rarity: RARE
Doom Bite
Steel Ring
			</Item>
			<Item slotName="Weapon 1">
Rarity: NORMAL
Rusted Sword
			</Item>
		</ItemSet>
	</SharedItems>
	<Misc buildSortMode="NAME"/>
</PathOfBuilding>
"#;

const POE2_SETTINGS: &str = r"<PathOfBuilding2>
	<SharedItems>
		<Item>Rarity: NORMAL
Iron Ring</Item>
	</SharedItems>
</PathOfBuilding2>
";

/// Writes an upstream user folder `name` in `<home>/Documents` with one build and the settings
/// file `settings`.
fn upstream_folder(home: &std::path::Path, name: &str, build: &str, settings: &str) -> TestResult {
    let dir = home.join("Documents").join(name);
    fs::create_dir_all(dir.join("Builds/Leveling"))?;
    fs::write(
        dir.join("Builds/Leveling").join(format!("{build}.xml")),
        "<PathOfBuilding/>",
    )?;
    fs::write(dir.join("Settings.xml"), settings)?;
    Ok(())
}

#[test]
fn reads_the_shared_items_and_item_sets_of_upstream_settings() -> TestResult {
    let shared = read_shared(POE1_SETTINGS)?;
    assert_eq!(shared.game, Game::Poe1);
    let texts: Vec<&str> = shared.items.iter().map(|item| item.text.as_str()).collect();
    assert_eq!(
        texts,
        ["Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength"]
    );
    let [set] = shared.item_sets.as_slice() else {
        return Err("expected one item set".into());
    };
    assert_eq!(set.title, "Boss set");
    let slots: Vec<(&str, &str)> = set
        .slots
        .iter()
        .map(|(slot, item)| (slot.name.as_str(), item.text.as_str()))
        .collect();
    assert_eq!(
        slots,
        [
            ("Ring 1", "Rarity: RARE\nDoom Bite\nSteel Ring"),
            ("Weapon 1", "Rarity: NORMAL\nRusted Sword"),
        ]
    );
    assert_eq!(read_shared(POE2_SETTINGS)?.game, Game::Poe2);
    assert!(read_shared("<Other/>").is_err());
    Ok(())
}

#[test]
fn detects_the_upstream_folders_of_both_games() -> TestResult {
    let home = TempDir::new("upstream_detect")?;
    assert_eq!(UpstreamFolder::detect(&home.0), []);
    upstream_folder(&home.0, "Path of Building (PoE2)", "Two", POE2_SETTINGS)?;
    let documents = home.0.join("Documents");
    assert_eq!(
        UpstreamFolder::detect(&home.0),
        [UpstreamFolder {
            builds: documents.join("Path of Building (PoE2)/Builds"),
            settings: documents.join("Path of Building (PoE2)/Settings.xml"),
        }]
    );

    let user = documents.join("Path of Building (PoE2)");
    assert_eq!(
        UpstreamFolder::picked(&user),
        UpstreamFolder::detect(&home.0)[0]
    );
    assert_eq!(
        UpstreamFolder::picked(&user.join("Builds")),
        UpstreamFolder::detect(&home.0)[0]
    );
    Ok(())
}

#[test]
fn copies_builds_and_shared_items_once_and_keeps_upstream_unchanged() -> TestResult {
    let home = TempDir::new("upstream_import")?;
    upstream_folder(&home.0, "Path of Building", "One", POE1_SETTINGS)?;
    upstream_folder(&home.0, "Path of Building (PoE2)", "Two", POE2_SETTINGS)?;
    let sources = UpstreamFolder::detect(&home.0);
    let user = home.0.join("pobrs");
    let library = Sessions::new(&user, AssetStore::default())
        .library()
        .clone();

    let report = library.import_upstream(&sources);
    assert_eq!(report.builds.copied, ["Leveling/One", "Leveling/Two"]);
    assert_eq!(report.builds.clashes, Vec::<String>::new());
    assert_eq!((report.shared_items, report.shared_item_sets), (2, 1));
    assert_eq!(report.errors, Vec::<String>::new());
    assert!(user.join("builds/Leveling/One.xml").is_file());
    assert!(user.join("shared-items/poe1.json").is_file());
    assert!(user.join("shared-items/poe2.json").is_file());
    assert!(user.join("shared-item-sets/poe1.json").is_file());
    assert_eq!(library.list_shared_item_sets(Game::Poe1)?.len(), 1);

    let again = library.import_upstream(&sources);
    assert_eq!(again.builds.copied, Vec::<String>::new());
    assert_eq!(again.builds.clashes, ["Leveling/One", "Leveling/Two"]);
    assert_eq!((again.shared_items, again.shared_item_sets), (0, 0));
    assert!(again.summary().contains("Leveling/One, Leveling/Two"));

    let upstream = home.0.join("Documents/Path of Building");
    assert_eq!(
        fs::read_to_string(upstream.join("Settings.xml"))?,
        POE1_SETTINGS
    );
    assert_eq!(fs::read_dir(upstream.join("Builds/Leveling"))?.count(), 1);
    Ok(())
}

#[test]
fn a_damaged_upstream_settings_file_is_reported() -> TestResult {
    let home = TempDir::new("upstream_damaged")?;
    upstream_folder(&home.0, "Path of Building", "One", "<PathOfBuilding>")?;
    let library = Sessions::new(&home.0.join("pobrs"), AssetStore::default())
        .library()
        .clone();
    let report = library.import_upstream(&UpstreamFolder::detect(&home.0));
    assert_eq!(report.builds.copied, ["Leveling/One"]);
    let [error] = report.errors.as_slice() else {
        return Err("expected one error".into());
    };
    assert!(error.contains("Settings.xml"), "{error}");
    Ok(())
}

#[test]
fn a_folder_that_contains_or_is_inside_the_user_folder_is_not_copied() -> TestResult {
    let home = TempDir::new("upstream_overlap")?;
    let documents = home.0.join("Documents");
    let user = documents.join("pobrs");
    fs::create_dir_all(&user)?;
    fs::write(documents.join("Notes.xml"), "<PathOfBuilding/>")?;
    let library = Sessions::new(&user, AssetStore::default())
        .library()
        .clone();

    for picked in [documents.clone(), user.clone(), user.join("builds")] {
        fs::create_dir_all(user.join("builds"))?;
        let report = library.import_upstream(&[UpstreamFolder::picked(&picked)]);
        assert_eq!(report.builds.copied, Vec::<String>::new(), "{picked:?}");
        let [error] = report.errors.as_slice() else {
            return Err(format!("expected one error for {picked:?}").into());
        };
        assert!(error.contains("pobrs folder"), "{error}");
    }
    assert_eq!(fs::read_dir(user.join("builds"))?.count(), 0);
    Ok(())
}
