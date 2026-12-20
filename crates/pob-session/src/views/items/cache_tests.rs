//! Tests for the item view metadata cache: reuse of unchanged items, invalidation on item, game
//! data, and game changes, and the bound on cached entries.

use std::sync::Arc;

use pob_build::{AllocationCounts, GameData};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ModRange};
use serde_json::json;

use super::super::{SessionView, build_view};
use super::cache::{ItemMeta, ItemViewCache};
use crate::tests::{loaded_state, test_data_internal};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ITEMS_XML: &str = r#"<PathOfBuilding>
  <Build level="72" className="Marauder"/>
  <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Bite
Steel Ring
+(30-40) to maximum Life</Item>
    <Item id="2">Rarity: UNIQUE
Test Belt
Leather Belt
Variant: Fire
Variant: Cold
{variant:1}+10% to Fire Resistance
{variant:2}+10% to Cold Resistance</Item>
    <Item id="3">Rarity: RARE
Brood Eye
Cobalt Jewel
+15 to Strength</Item>
    <Item id="4">Rarity: MAGIC
Glinting Steel Ring of the Fox
+10 to Dexterity</Item>
    <ItemSet id="1">
      <Slot name="Ring 1" itemId="1" active="true"/>
      <Slot name="Belt" itemId="2" active="true"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

fn data_with_bases(game: Game) -> Result<Arc<GameData>, Box<dyn std::error::Error>> {
    let mut game_data = test_data_internal(game)?;
    game_data.data.bases = serde_json::from_value(json!([
        {"implicit_mod_types": [], "name": "Steel Ring", "item_type": "Ring", "tags": ["ring", "default"],
         "implicit": "Adds (3-4) to (10-14) Physical Damage to Attacks",
         "req_level": 80, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false},
        {"implicit_mod_types": [], "name": "Leather Belt", "item_type": "Belt", "tags": ["belt", "default"],
         "implicit": "+(25-40) to maximum Life",
         "req_level": 8, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false}
    ]))?;
    Ok(Arc::new(game_data))
}

/// The metadata of each item read without a cache.
fn uncached(doc: &BuildDocument, game_data: Option<&Arc<GameData>>) -> Vec<Arc<ItemMeta>> {
    ItemViewCache::default().item_metas(doc, game_data)
}

/// Whether each item of `after` reuses the cached metadata of the same item of `before`.
fn reused(before: &[Arc<ItemMeta>], after: &[Arc<ItemMeta>]) -> Vec<bool> {
    before
        .iter()
        .zip(after)
        .map(|(old, new)| Arc::ptr_eq(old, new))
        .collect()
}

fn values(metas: &[Arc<ItemMeta>]) -> Vec<&ItemMeta> {
    metas.iter().map(AsRef::as_ref).collect()
}

#[test]
fn warm_view_equals_cold_view() -> TestResult {
    let state = loaded_state()?;
    state.import_build(ITEMS_XML)?;
    let cold = state.build_view()?.ok_or("missing build view")?;
    let warm = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(warm, cold);

    let app = state.lock()?;
    let doc = app.active_build().ok_or("missing build")?;
    let uncached = build_view(
        doc,
        app.active_tree()?,
        app.game_data_shared(doc.game).as_ref(),
        None,
        AllocationCounts::default(),
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    assert_eq!(uncached.all_items, warm.all_items);
    assert_eq!(uncached.items, warm.items);
    assert_eq!(warm.items[1].craft_state, warm.all_items[1].craft_state);
    Ok(())
}

#[test]
fn reads_again_only_the_items_that_changed() -> TestResult {
    let mut doc = BuildDocument::parse(ITEMS_XML)?;
    let game_data = data_with_bases(Game::Poe1)?;
    let mut cache = ItemViewCache::default();
    let first = cache.item_metas(&doc, Some(&game_data));
    let unchanged = cache.item_metas(&doc, Some(&game_data));
    assert_eq!(reused(&first, &unchanged), [true, true, true, true]);

    doc.items[0].text = doc.items[0].text.replace("Doom Bite", "Storm Loop");
    let text_edit = cache.item_metas(&doc, Some(&game_data));
    assert_eq!(reused(&unchanged, &text_edit), [false, true, true, true]);
    assert_eq!(text_edit[0].title, "Storm Loop — Steel Ring");

    doc.items[0].mod_ranges.push(ModRange { id: 1, range: 0.0 });
    let range_edit = cache.item_metas(&doc, Some(&game_data));
    assert_eq!(reused(&text_edit, &range_edit), [false, true, true, true]);
    assert_ne!(
        range_edit[0].controls.rollable_mods,
        text_edit[0].controls.rollable_mods
    );

    doc.items[1].variant = Some(2);
    let variant_edit = cache.item_metas(&doc, Some(&game_data));
    assert_eq!(
        reused(&range_edit, &variant_edit),
        [true, false, true, true]
    );
    assert_eq!(variant_edit[1].controls.selected_variant, Some(2));

    assert_eq!(
        values(&variant_edit),
        values(&uncached(&doc, Some(&game_data)))
    );
    Ok(())
}

#[test]
fn game_data_changes_read_all_items_again() -> TestResult {
    let doc = BuildDocument::parse(ITEMS_XML)?;
    let game_data = data_with_bases(Game::Poe1)?;
    let mut cache = ItemViewCache::default();
    let without_data = cache.item_metas(&doc, None);

    let with_data = cache.item_metas(&doc, Some(&game_data));
    assert_eq!(
        reused(&without_data, &with_data),
        [false, false, false, false]
    );
    assert_eq!(
        values(&with_data),
        values(&uncached(&doc, Some(&game_data)))
    );
    assert_ne!(values(&with_data), values(&without_data));

    // Reloaded game data can have a different address even with equal contents.
    let reloaded = data_with_bases(Game::Poe1)?;
    let after_reload = cache.item_metas(&doc, Some(&reloaded));
    assert_eq!(
        reused(&with_data, &after_reload),
        [false, false, false, false]
    );

    let unloaded = cache.item_metas(&doc, None);
    assert_eq!(
        reused(&after_reload, &unloaded),
        [false, false, false, false]
    );
    assert_eq!(values(&unloaded), values(&without_data));
    Ok(())
}

#[test]
fn games_do_not_share_cached_items() -> TestResult {
    let poe1 = BuildDocument::parse(ITEMS_XML)?;
    let mut poe2 = poe1.clone();
    poe2.game = Game::Poe2;
    let mut cache = ItemViewCache::default();
    let poe1_metas = cache.item_metas(&poe1, None);
    let poe2_metas = cache.item_metas(&poe2, None);
    assert_eq!(
        reused(&poe1_metas, &poe2_metas),
        [false, false, false, false]
    );
    assert_eq!(values(&poe2_metas), values(&uncached(&poe2, None)));
    assert_ne!(
        poe1_metas[0].craft_state.influence_options,
        poe2_metas[0].craft_state.influence_options
    );

    let poe1_again = cache.item_metas(&poe1, None);
    assert_eq!(
        reused(&poe2_metas, &poe1_again),
        [false, false, false, false]
    );
    assert_eq!(values(&poe1_again), values(&poe1_metas));
    Ok(())
}

#[test]
fn keeps_only_the_items_of_the_last_viewed_build() -> TestResult {
    let large = BuildDocument::parse(ITEMS_XML)?;
    let mut small = large.clone();
    small.items.truncate(1);
    small.items[0].id = 7;
    let mut cache = ItemViewCache::default();
    let _ = cache.item_metas(&large, None);
    assert_eq!(cache.len(), 4);
    let _ = cache.item_metas(&small, None);
    assert_eq!(cache.len(), 1);
    let _ = cache.item_metas(&BuildDocument::parse(ITEMS_XML)?, None);
    assert_eq!(cache.len(), 4);
    Ok(())
}
