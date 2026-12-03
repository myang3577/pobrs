//! Store behavior: precedence, parents, lists, and scaling.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModList, ModStore, ModTag, ModType, ModValue};

use super::support::{base, close, db_with, inc, more};

#[test]
fn base_inc_more_combine() {
    let db = db_with(&[
        base("Damage", 100.0),
        inc("Damage", 20.0),
        inc("Damage", 30.0),
        more("Damage", 10.0),
        more("Damage", 20.0),
    ]);
    let cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["Damage"], &cfg), 100.0));
    assert!(close(db.sum(ModType::Inc, &["Damage"], &cfg), 50.0));
    assert!(close(db.more(&["Damage"], &cfg), 1.32));
    assert!(close(db.combine(&["Damage"], &cfg), 100.0 * 1.5 * 1.32));
}

#[test]
fn sum_adds_across_names_and_ignores_other_types() {
    let db = db_with(&[base("A", 1.0), base("B", 2.0), inc("A", 50.0)]);
    let cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["A", "B"], &cfg), 3.0));
    assert!(close(db.sum(ModType::Base, &["C"], &cfg), 0.0));
}

#[test]
fn more_rounds_each_name_to_two_decimals() {
    let db = db_with(&[more("A", 3.0), more("A", 3.0), more("B", 3.0)]);
    let cfg = EvalConfig::default();
    // A: 1.03 * 1.03 = 1.0609 -> 1.06. B: 1.03. Product 1.0918.
    assert!(close(db.more(&["A", "B"], &cfg), 1.06 * 1.03));
}

#[test]
fn override_wins_in_combine() {
    let db = db_with(&[
        base("Life", 100.0),
        inc("Life", 50.0),
        Mod::number("Life", ModType::Override, 7.0),
    ]);
    let cfg = EvalConfig::default();
    assert_eq!(
        db.override_val(&["Life"], &cfg),
        Some(ModValue::Number(7.0))
    );
    assert!(close(db.combine(&["Life"], &cfg), 7.0));
}

#[test]
fn override_skips_false_but_keeps_zero() {
    let db = db_with(&[
        Mod::new("X", ModType::Override, ModValue::Bool(false)),
        Mod::number("X", ModType::Override, 0.0),
    ]);
    let cfg = EvalConfig::default();
    assert_eq!(db.override_val(&["X"], &cfg), Some(ModValue::Number(0.0)));
}

#[test]
fn flag_and_list_queries() {
    let mut db = db_with(&[Mod::flag("Onslaught")]);
    db.add_mod(Mod::new("Auras", ModType::List, "Wrath".into()));
    db.add_mod(Mod::new("Auras", ModType::List, "Grace".into()));
    let cfg = EvalConfig::default();
    assert!(db.flag(&["Onslaught"], &cfg));
    assert!(!db.flag(&["Fortify"], &cfg));
    let expected = vec![
        ModValue::Text("Wrath".into()),
        ModValue::Text("Grace".into()),
    ];
    assert_eq!(db.list(&["Auras"], &cfg), expected);
}

#[test]
fn max_and_min_values() {
    let db = db_with(&[
        Mod::number("Cap", ModType::Max, 3.0),
        Mod::number("Cap", ModType::Max, 5.0),
        Mod::number("Floor", ModType::Min, 4.0),
        Mod::number("Floor", ModType::Min, 2.0),
    ]);
    let cfg = EvalConfig::default();
    assert_eq!(db.max_val(&["Cap"], &cfg), Some(5.0));
    assert_eq!(db.min_val(&["Floor"], &cfg), Some(2.0));
    assert_eq!(db.max_val(&["None"], &cfg), None);
    assert_eq!(db.min_val(&["None"], &cfg), None);
}

#[test]
fn parent_store_is_included() {
    let parent = db_with(&[
        base("Life", 50.0),
        more("Life", 10.0),
        Mod::flag("Fortify"),
        Mod::number("Life", ModType::Override, 9.0),
    ]);
    let mut child = ModDB::with_parent(&parent);
    child.add_mod(base("Life", 25.0));
    child.add_mod(more("Life", 10.0));
    let cfg = EvalConfig::default();
    assert!(close(child.sum(ModType::Base, &["Life"], &cfg), 75.0));
    assert!(close(parent.sum(ModType::Base, &["Life"], &cfg), 50.0));
    assert!(close(child.more(&["Life"], &cfg), 1.21));
    assert!(child.flag(&["Fortify"], &cfg));
    assert_eq!(
        child.override_val(&["Life"], &cfg),
        Some(ModValue::Number(9.0))
    );
    assert!(child.has_mod(ModType::Flag, &["Fortify"], &cfg));
}

#[test]
fn parent_conditions_and_multipliers_are_visible() {
    let mut parent = ModDB::new();
    parent.state.set_condition("Moving", true);
    parent.state.set_multiplier("Charge", 3.0);
    let mut child = ModDB::with_parent(&parent);
    child.add_mod(base("Speed", 10.0).with_tag(ModTag::condition("Moving")));
    child.add_mod(base("Speed", 1.0).with_tag(ModTag::multiplier("Charge")));
    assert!(close(
        child.sum(ModType::Base, &["Speed"], &EvalConfig::default()),
        13.0
    ));
}

#[test]
fn mod_list_queries_and_chains() {
    let mut list = ModList::new();
    list.add_mod(base("Life", 10.0));
    list.add_mod(base("Mana", 99.0));
    list.add_mod(more("Life", 50.0));
    let mut top = ModList::with_parent(&list);
    top.add_mod(base("Life", 5.0));
    let cfg = EvalConfig::default();
    assert!(close(top.sum(ModType::Base, &["Life"], &cfg), 15.0));
    assert!(close(top.more(&["Life"], &cfg), 1.5));
    assert_eq!(list.mods().len(), 3);
}

#[test]
fn add_db_copies_mods() {
    let source = db_with(&[base("A", 1.0), base("B", 2.0)]);
    let mut target = db_with(&[base("A", 10.0)]);
    target.add_db(&source);
    let cfg = EvalConfig::default();
    assert!(close(target.sum(ModType::Base, &["A", "B"], &cfg), 13.0));
}

#[test]
fn scale_add_list_scales_numbers() {
    let mods = vec![
        base("Life", 10.0),
        base("Regen", 1.5),
        base("Fixed", 10.0).with_tag(ModTag::Unscalable),
        Mod::flag("Flag"),
    ];
    let mut db = ModDB::new();
    db.scale_add_list(&mods, 1.5);
    let cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["Life"], &cfg), 15.0));
    assert!(close(db.sum(ModType::Base, &["Regen"], &cfg), 2.2));
    assert!(close(db.sum(ModType::Base, &["Fixed"], &cfg), 10.0));
    assert!(db.flag(&["Flag"], &cfg));
}
