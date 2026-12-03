//! Ports of upstream `spec/System` cases that use `ModList` and `ModStore` directly.
//!
//! Upstream has no `TestModStore_spec.lua` or `TestModDB_spec.lua`. Its specs build whole
//! builds. The only spec that tests a bare `ModList` is "negative limit mods after scaling" in
//! `PathOfBuilding-PoE2/spec/System/TestItemMods_spec.lua`. It showed that `Limit` had no `neg`
//! field, so `neg` was added. The other tests pin `ModStore.lua` rules the build specs rely on.

use pob_core::mod_db::{
    EvalConfig, ItemConditionTag, ItemInfo, Mod, ModDB, ModList, ModStore, ModTag, ModType,
    PercentStatTag,
};

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

fn limit_mod(value: f64, limit: f64, neg: bool) -> Mod {
    Mod::number("EnemyAilmentThreshold", ModType::Inc, value).with_tag(ModTag::Limit {
        limit: Some(limit),
        limit_var: None,
        neg,
    })
}

fn sum_inc(list: &ModList<'_>) -> f64 {
    list.sum(
        ModType::Inc,
        &["EnemyAilmentThreshold"],
        &EvalConfig::default(),
    )
}

#[test]
fn negative_limit_mods_after_scaling() {
    // PoE 2 spec: `NewMod(.., "INC", -35, .., { type = "Limit", limit = 90, neg = true })`
    // scaled by 4 sums to -90.
    let mut base = ModList::new();
    base.add_mod(limit_mod(-35.0, 90.0, true));
    let mut scaled = ModList::new();
    scaled.scale_add_list(base.mods(), 4.0);
    assert!(close(sum_inc(&scaled), -90.0));
}

#[test]
fn positive_limit_mods_cap_at_the_limit() {
    let mut list = ModList::new();
    list.add_mod(limit_mod(35.0, 90.0, false));
    assert!(close(sum_inc(&list), 35.0));
    let mut scaled = ModList::new();
    scaled.scale_add_list(list.mods(), 4.0);
    assert!(close(sum_inc(&scaled), 90.0));
    // A `neg` limit does not cap positive values from above.
    let mut neg = ModList::new();
    neg.add_mod(limit_mod(140.0, 90.0, true));
    assert!(close(sum_inc(&neg), 140.0));
}

fn item_tag_db(tag: ItemConditionTag, item: ItemInfo) -> ModDB<'static> {
    let mut db = ModDB::new();
    db.add_mod(Mod::number("X", ModType::Base, 10.0).with_tag(ModTag::ItemCondition(tag)));
    db.state.items.insert("Ring 1".into(), item);
    db
}

#[test]
fn false_item_conditions_are_skipped() {
    // Upstream `if tag.corruptedCond then`: `false` adds no check.
    let tag = ItemConditionTag {
        item_slot: "Ring 1".into(),
        corrupted_cond: Some(false),
        shaper_cond: Some(false),
        elder_cond: Some(false),
        ..ItemConditionTag::default()
    };
    let corrupted = ItemInfo {
        corrupted: true,
        shaper: true,
        elder: true,
        ..ItemInfo::default()
    };
    let cfg = EvalConfig::default();
    for item in [ItemInfo::default(), corrupted] {
        let db = item_tag_db(tag.clone(), item);
        assert!(close(db.sum(ModType::Base, &["X"], &cfg), 10.0));
    }
}

#[test]
fn true_item_conditions_still_check_the_item() {
    let tag = ItemConditionTag {
        item_slot: "Ring 1".into(),
        corrupted_cond: Some(true),
        ..ItemConditionTag::default()
    };
    let cfg = EvalConfig::default();
    let plain = item_tag_db(tag.clone(), ItemInfo::default());
    assert!(close(plain.sum(ModType::Base, &["X"], &cfg), 0.0));
    let corrupted = ItemInfo {
        corrupted: true,
        ..ItemInfo::default()
    };
    let db = item_tag_db(tag, corrupted);
    assert!(close(db.sum(ModType::Base, &["X"], &cfg), 10.0));
}

#[test]
fn percent_stat_without_percent_or_var_gives_zero() {
    // Upstream `GetMultiplier(nil)` is 0, so the scaled value is `ceil(value * 0 + base)`.
    let tag = |base: f64| {
        ModTag::PercentStat(PercentStatTag {
            stat: "Life".into(),
            base,
            ..PercentStatTag::default()
        })
    };
    let mut db = ModDB::new();
    db.add_mod(Mod::number("A", ModType::Base, 10.0).with_tag(tag(0.0)));
    db.add_mod(Mod::number("B", ModType::Base, 10.0).with_tag(tag(2.0)));
    db.state.set_stat("Life", 100.0);
    let cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["A"], &cfg), 0.0));
    assert!(close(db.sum(ModType::Base, &["B"], &cfg), 2.0));
}
