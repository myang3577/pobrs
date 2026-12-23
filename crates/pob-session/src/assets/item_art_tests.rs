use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use pob_core::Game;
use pob_data_gen::item_art::{ITEM_ART_DIR, ItemArtManifest, ItemCells};

use crate::assets::AssetStore;
use crate::assets::item_art::{
    ItemArtQuery, ItemArtSource, resolve_item_art, resolve_item_art_from_raw,
};
use crate::tests::{test_data_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Result<Self, std::io::Error> {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "pobrs-item-art-tests-{}-{id}-{name}",
            std::process::id()
        ));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const SHRINE_SCEPTRE: &str = "Metadata/Items/Weapons/Sceptres/ShrineSceptre";

/// The art path of an item, without its cells.
fn raw_art_path(manifest: &ItemArtManifest, source: ItemArtSource<'_>) -> Option<String> {
    resolve_item_art_from_raw(manifest, None, source).map(|art| art.path)
}

fn sample_manifest() -> ItemArtManifest {
    ItemArtManifest {
        game: Game::Poe2,
        client_build: 334_416,
        bases: BTreeMap::from([
            (
                "Metadata/Items/Rings/FourRing1".to_owned(),
                "items/Rings/Basetypes/IronRing.webp".to_owned(),
            ),
            (
                "Metadata/Items/Weapons/Sceptres/ShrineSceptre".to_owned(),
                "items/Weapons/OneHandWeapons/Scepters/Basetypes/ShrineSceptre.webp".to_owned(),
            ),
            (
                "Metadata/Items/Jewels/JewelStr".to_owned(),
                "items/Jewels/Basetypes/Ruby.webp".to_owned(),
            ),
        ]),
        cells: BTreeMap::from([(
            SHRINE_SCEPTRE.to_owned(),
            ItemCells {
                width: 1,
                height: 3,
            },
        )]),
        uniques: BTreeMap::from([
            (
                "Bramblejack".to_owned(),
                vec!["items/Armours/BodyArmours/Uniques/Bramblejack.webp".to_owned()],
            ),
            (
                "Grand Spectrum".to_owned(),
                vec![
                    "items/Jewels/Uniques/GrandSpectrum_Ruby.webp".to_owned(),
                    "items/Jewels/Uniques/GrandSpectrum_Emerald.webp".to_owned(),
                    "items/Jewels/Uniques/GrandSpectrum_Sapphire.webp".to_owned(),
                ],
            ),
            (
                "Guiding Palm".to_owned(),
                vec![
                    "items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmFire.webp".to_owned(),
                    "items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmCold.webp".to_owned(),
                    "items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmLightning.webp"
                        .to_owned(),
                ],
            ),
            (
                "Grip of Kulemak".to_owned(),
                vec![
                    "items/Rings/Uniques/TokenOfPassage01.webp".to_owned(),
                    "items/Rings/Uniques/TokenOfPassage02.webp".to_owned(),
                    "items/Rings/Uniques/TokenOfPassage03.webp".to_owned(),
                ],
            ),
        ]),
    }
}

#[test]
fn resolves_base_items_and_single_art_uniques() {
    let manifest = sample_manifest();
    assert_eq!(
        resolve_item_art(
            &manifest,
            &ItemArtQuery {
                is_unique: false,
                name: Some("Doom Loop"),
                base_name: Some("Iron Ring"),
                base_id: Some("Metadata/Items/Rings/FourRing1"),
                ..ItemArtQuery::default()
            }
        ),
        Some("items/Rings/Basetypes/IronRing.webp")
    );
    assert_eq!(
        resolve_item_art(
            &manifest,
            &ItemArtQuery {
                is_unique: true,
                name: Some("Bramblejack"),
                ..ItemArtQuery::default()
            }
        ),
        Some("items/Armours/BodyArmours/Uniques/Bramblejack.webp")
    );
    // Foulborn prefix strips to the base unique name.
    assert_eq!(
        resolve_item_art(
            &manifest,
            &ItemArtQuery {
                is_unique: true,
                name: Some("Foulborn Bramblejack"),
                ..ItemArtQuery::default()
            }
        ),
        Some("items/Armours/BodyArmours/Uniques/Bramblejack.webp")
    );
}

#[test]
fn unique_names_match_the_game_spelling_of_quotes_diacritics_and_case() {
    let mut manifest = sample_manifest();
    for (key, art) in [
        (
            "Emperor\u{2019}s Vigilance",
            "items/Armours/Shields/HighPriestShield.webp",
        ),
        (
            "Mj\u{f6}lner",
            "items/Weapons/OneHandWeapons/OneHandMaces/Mjolner.webp",
        ),
        ("Bound By Destiny", "items/Jewels/BoundByDestiny.webp"),
    ] {
        manifest
            .uniques
            .insert(key.to_owned(), vec![art.to_owned()]);
    }
    let resolve = |name| {
        resolve_item_art(
            &manifest,
            &ItemArtQuery {
                is_unique: true,
                name: Some(name),
                ..ItemArtQuery::default()
            },
        )
    };
    assert_eq!(
        resolve("Emperor's Vigilance"),
        Some("items/Armours/Shields/HighPriestShield.webp")
    );
    assert_eq!(
        resolve("Foulborn Mjolner"),
        Some("items/Weapons/OneHandWeapons/OneHandMaces/Mjolner.webp")
    );
    assert_eq!(
        resolve("Bound by Destiny"),
        Some("items/Jewels/BoundByDestiny.webp")
    );
    assert_eq!(resolve("Emperors Vigilance"), None);
}

#[test]
fn resolves_multi_art_uniques_by_base_variant_text_and_stash_order() {
    let manifest = sample_manifest();

    // Grand Spectrum picks by base name (Ruby / Emerald / Sapphire).
    for (base, expected) in [
        ("Ruby", "items/Jewels/Uniques/GrandSpectrum_Ruby.webp"),
        ("Emerald", "items/Jewels/Uniques/GrandSpectrum_Emerald.webp"),
        (
            "Sapphire",
            "items/Jewels/Uniques/GrandSpectrum_Sapphire.webp",
        ),
    ] {
        let raw = format!("Rarity: UNIQUE\nGrand Spectrum\n{base}\nLimited to: 3");
        assert_eq!(
            raw_art_path(&manifest, ItemArtSource::text(&raw)).as_deref(),
            Some(expected),
            "Grand Spectrum base {base}"
        );
    }

    // Guiding Palm picks by selected variant (Fire / Cold / Lightning).
    let guiding_cold = "\
Rarity: UNIQUE
Guiding Palm
Shrine Sceptre
Variant: Fire
Variant: Cold
Variant: Lightning
Selected Variant: 2";
    assert_eq!(
        raw_art_path(&manifest, ItemArtSource::text(guiding_cold)).as_deref(),
        Some("items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmCold.webp")
    );

    // Without Selected Variant, PoB picks the last variant (Lightning).
    let guiding_default = "\
Rarity: UNIQUE
Guiding Palm
Shrine Sceptre
Variant: Fire
Variant: Cold
Variant: Lightning";
    assert_eq!(
        raw_art_path(&manifest, ItemArtSource::text(guiding_default)).as_deref(),
        Some("items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmLightning.webp")
    );

    // Pasted unique without Variant headers matches modifier text keywords.
    let guiding_pasted = "\
Rarity: UNIQUE
Guiding Palm
Shrine Sceptre
--------
Allies in your Presence deal 15 to 30 added Attack Fire Damage";
    assert_eq!(
        raw_art_path(&manifest, ItemArtSource::text(guiding_pasted)).as_deref(),
        Some("items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmFire.webp")
    );

    // Grip of Kulemak has numbered arts only; falls back to first art in stash order.
    let grip = "Rarity: UNIQUE\nGrip of Kulemak\nAbyssal Signet";
    assert_eq!(
        raw_art_path(&manifest, ItemArtSource::text(grip)).as_deref(),
        Some("items/Rings/Uniques/TokenOfPassage01.webp")
    );
}

#[test]
fn unique_art_takes_the_cells_of_its_base() {
    let source = ItemArtSource {
        raw: "Rarity: UNIQUE\nGuiding Palm\nShrine Sceptre",
        base_name: Some("Shrine Sceptre"),
        base_id: Some(SHRINE_SCEPTRE),
        selected_variant: None,
    };
    let mut manifest = sample_manifest();
    let art = resolve_item_art_from_raw(&manifest, None, source);
    let cells = |width, height| Some(ItemCells { width, height });
    assert_eq!(art.and_then(|art| art.cells), cells(1, 3));
    manifest.cells.insert(
        SHRINE_SCEPTRE.to_owned(),
        ItemCells {
            width: 2,
            height: 4,
        },
    );
    let art = resolve_item_art_from_raw(&manifest, None, source);
    assert_eq!(art.and_then(|art| art.cells), cells(2, 4));
    // Without a known base, the art has no cells.
    let art = resolve_item_art_from_raw(&manifest, None, ItemArtSource::text(source.raw));
    assert_eq!(art.and_then(|art| art.cells), None);
}

#[test]
fn item_art_has_the_art_of_the_socketed_runes() -> TestResult {
    let mut manifest = sample_manifest();
    manifest.bases.insert(
        "Metadata/Items/SoulCores/RuneFire".to_owned(),
        "items/Currency/Runes/FireRune.webp".to_owned(),
    );
    let data = serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2",
        "upstream_commit": "t",
        "runes": [
            {"name": "Desert Rune", "base_id": "Metadata/Items/SoulCores/RuneFire", "slots": []},
            {"name": "Glacial Rune", "base_id": "Metadata/Items/SoulCores/RuneCold", "slots": []},
        ],
    })))?;
    let source = ItemArtSource {
        raw: "Rarity: RARE\nDoom Core\nShrine Sceptre\nSockets: S S S S\nRune: Desert Rune\n\
              Rune: Glacial Rune\nRune: Unknown Rune\nRune: None",
        base_name: Some("Shrine Sceptre"),
        base_id: Some(SHRINE_SCEPTRE),
        selected_variant: None,
    };
    let art = resolve_item_art_from_raw(&manifest, Some(&data), source).ok_or("no item art")?;
    // Only a rune with art in the manifest has a path.
    assert_eq!(
        art.runes,
        BTreeMap::from([(
            "Desert Rune".to_owned(),
            "items/Currency/Runes/FireRune.webp".to_owned()
        )])
    );
    Ok(())
}

/// A `PoE` 2 jewel shows the Refined catalyst, and the quality line of in-game text names the
/// catalyst too.
#[test]
fn item_art_has_the_art_of_the_catalyst_for_the_item() -> TestResult {
    let base = |name: &str, item_type: &str| {
        serde_json::json!({"implicit_mod_types": [], "name": name, "item_type": item_type,
            "base_id": name, "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false, "tags": []})
    };
    let data = serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2",
        "upstream_commit": "t",
        "bases": [base("Gold Ring", "Ring"), base("Emerald", "Jewel")],
    })))?;
    let mut manifest = sample_manifest();
    for (id, path) in [
        ("Gold Ring", "ring"),
        ("Emerald", "jewel"),
        (
            "Metadata/Items/Currency/CurrencyJewelleryQualityLife",
            "flesh",
        ),
        (
            "Metadata/Items/Currency/CurrencyJewelQualityLife",
            "refined",
        ),
        (
            "Metadata/Items/Currency/CurrencyJewelleryQualityMana",
            "neural",
        ),
    ] {
        manifest.bases.insert(id.to_owned(), path.to_owned());
    }
    for (base, line, expected) in [
        ("Gold Ring", "Catalyst: Flesh", Some("flesh")),
        ("Emerald", "Catalyst: Flesh", Some("refined")),
        ("Emerald", "Quality (Life Modifiers): +20%", Some("refined")),
        (
            "Gold Ring",
            "Catalyst: Neural\nQuality (Life Modifiers): +20%",
            Some("flesh"),
        ),
        ("Gold Ring", "Quality: +20%", None),
    ] {
        let raw = format!("Rarity: RARE\nEye\n{base}\n{line}");
        let art = resolve_item_art_from_raw(&manifest, Some(&data), ItemArtSource::text(&raw))
            .ok_or("no item art")?;
        assert_eq!(art.catalyst.as_deref(), expected, "{raw}");
    }
    Ok(())
}

#[test]
fn guiding_palm_art_follows_the_build_variant_without_a_text_selection() -> TestResult {
    let game = Game::Poe2;
    let state = test_state();
    let data = test_data_internal(game)?;
    let version = &data.tree.tree_version;
    let raw = "\
Rarity: UNIQUE
Guiding Palm
Shrine Sceptre
Variant: Fire (Pre 0.2.1 )
Variant: Cold (Pre 0.2.1 )
Variant: Lightning (Pre 0.2.1 )
Variant: Fire
Variant: Cold
Variant: Lightning";
    state.import_build(&format!(
        r#"<PathOfBuilding2>
  <Build level="12" className="Marauder"/>
  <Tree activeSpec="1"><Spec treeVersion="{version}" classId="1" nodes="1"/></Tree>
  <Items><Item id="1" variant="4">{raw}</Item></Items>
</PathOfBuilding2>"#
    ))?;
    state.lock()?.load_game_data(data);
    let temp = TempDir::new("guiding-palm")?;
    write_manifest(temp.path(), &sample_manifest())?;
    state.assets().set_data_dir(game, temp.path());

    let imported = state.build_view()?.ok_or("missing imported build")?;
    let edited = state.set_item_variant(1, 5)?;
    for (build, expected) in [
        (
            imported,
            "items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmFire.webp",
        ),
        (
            edited,
            "items/Weapons/OneHandWeapons/Scepters/Uniques/GuidingPalmCold.webp",
        ),
    ] {
        let item = &build.all_items[0];
        assert_eq!(item.raw, raw);
        assert_eq!(
            state
                .resolve_item_art(game, item.into())
                .map(|art| art.path)
                .as_deref(),
            Some(expected)
        );
    }
    Ok(())
}

#[test]
fn missing_art_returns_none_and_unmapped_unique_falls_back_to_base() {
    let manifest = sample_manifest();
    // Unique absent from manifest.uniques falls back to its base item art.
    assert_eq!(
        resolve_item_art(
            &manifest,
            &ItemArtQuery {
                is_unique: true,
                name: Some("Unlisted Unique Ring"),
                base_id: Some("Metadata/Items/Rings/FourRing1"),
                ..ItemArtQuery::default()
            }
        ),
        Some("items/Rings/Basetypes/IronRing.webp")
    );
    // Neither unique nor base in manifest -> None.
    assert_eq!(
        resolve_item_art(
            &manifest,
            &ItemArtQuery {
                is_unique: true,
                name: Some("Unknown Unique"),
                base_id: Some("Metadata/Items/Unknown"),
                ..ItemArtQuery::default()
            }
        ),
        None
    );
    assert_eq!(resolve_item_art(&manifest, &ItemArtQuery::default()), None);
}

fn write_manifest(dir: &Path, manifest: &ItemArtManifest) -> TestResult {
    let poe2_items = dir.join("assets/poe2").join(ITEM_ART_DIR);
    fs::create_dir_all(&poe2_items)?;
    fs::write(
        poe2_items.join("manifest.json"),
        serde_json::to_string_pretty(manifest)?,
    )?;
    Ok(())
}

#[test]
fn asset_store_handles_missing_poe1_manifest_silently_and_caches_poe2() -> TestResult {
    let temp = TempDir::new("manifest-store")?;
    let manifest = sample_manifest();
    write_manifest(temp.path(), &manifest)?;

    let assets = AssetStore::default();
    assets.set_data_dir(Game::Poe1, temp.path());
    assets.set_data_dir(Game::Poe2, temp.path());

    // PoE 1 has no items/manifest.json: returns Ok(None) silently.
    assert_eq!(assets.item_art_manifest(Game::Poe1)?, None);
    // Repeated lookup hits the negative cache cleanly.
    assert_eq!(assets.item_art_manifest(Game::Poe1)?, None);

    // PoE 2 loads and caches the Arc<ItemArtManifest>.
    let first = assets
        .item_art_manifest(Game::Poe2)?
        .ok_or("expected PoE 2 item art manifest")?;
    let second = assets
        .item_art_manifest(Game::Poe2)?
        .ok_or("expected cached PoE 2 item art manifest")?;
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(first.as_ref(), &manifest);
    Ok(())
}

#[test]
fn unique_art_aliases_resolve_in_the_committed_manifests() -> TestResult {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
    for (game, names) in [
        ("poe1", &["The Goddess Unleashed", "The Broken Elegy"][..]),
        (
            "poe2",
            &["Byrnabas", "Splinter of Lorrata", "The Road Warrior"][..],
        ),
    ] {
        let path = data.join(game).join(ITEM_ART_DIR).join("manifest.json");
        let manifest: ItemArtManifest = serde_json::from_str(&fs::read_to_string(path)?)?;
        for name in names {
            let art = resolve_item_art(
                &manifest,
                &ItemArtQuery {
                    is_unique: true,
                    name: Some(name),
                    ..ItemArtQuery::default()
                },
            );
            // No `base_id`, so only a unique-name match returns art.
            assert!(art.is_some(), "{game} {name} has no unique art");
        }
    }
    Ok(())
}
