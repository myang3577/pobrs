//! Skill, slot, actor, and limit tags and tabulation.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue, SkillNameTag};

use super::support::{base, close, db_with};

#[test]
fn skill_name_filters_ignoring_case() {
    let tag = ModTag::skill_name(&["Arc", "Spark"]);
    let neg = ModTag::SkillName(SkillNameTag {
        skill_names: vec!["Arc".into()],
        neg: true,
        ..SkillNameTag::default()
    });
    let db = db_with(&[base("A", 1.0).with_tag(tag), base("B", 1.0).with_tag(neg)]);
    let cfg = |name: &str| EvalConfig {
        skill_name: Some(name.into()),
        ..EvalConfig::default()
    };
    assert!(close(db.sum(ModType::Base, &["A"], &cfg("spark")), 1.0));
    assert!(close(db.sum(ModType::Base, &["A"], &cfg("Fireball")), 0.0));
    assert!(close(db.sum(ModType::Base, &["B"], &cfg("ARC")), 0.0));
    assert!(close(db.sum(ModType::Base, &["B"], &cfg("Fireball")), 1.0));
    assert!(close(
        db.sum(ModType::Base, &["A"], &EvalConfig::default()),
        0.0
    ));
}

#[test]
fn skill_type_and_skill_id_filters() {
    let has = ModTag::SkillType {
        skill_type: 2,
        neg: false,
    };
    let lacks = ModTag::SkillType {
        skill_type: 2,
        neg: true,
    };
    let id = ModTag::SkillId {
        skill_id: "Arc".into(),
    };
    let db = db_with(&[
        base("Has", 1.0).with_tag(has),
        base("Lacks", 1.0).with_tag(lacks),
        base("Id", 1.0).with_tag(id),
    ]);
    let spell = EvalConfig {
        skill_types: [1, 2].into_iter().collect(),
        skill_id: Some("Arc".into()),
        ..EvalConfig::default()
    };
    let none = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["Has"], &spell), 1.0));
    assert!(close(db.sum(ModType::Base, &["Has"], &none), 0.0));
    assert!(close(db.sum(ModType::Base, &["Lacks"], &spell), 0.0));
    assert!(close(db.sum(ModType::Base, &["Lacks"], &none), 1.0));
    assert!(close(db.sum(ModType::Base, &["Id"], &spell), 1.0));
    assert!(close(db.sum(ModType::Base, &["Id"], &none), 0.0));
}

#[test]
fn slot_tags() {
    let name = ModTag::SlotName {
        slot_name: "Weapon 1".into(),
        neg: false,
    };
    let num = ModTag::SlotNumber { num: 2 };
    let db = db_with(&[base("N", 1.0).with_tag(name), base("M", 1.0).with_tag(num)]);
    let cfg = EvalConfig {
        slot_name: Some("Weapon 1".into()),
        slot_number: Some(2),
        ..EvalConfig::default()
    };
    assert!(close(db.sum(ModType::Base, &["N", "M"], &cfg), 2.0));
    // `SlotNumber` is metadata for the parser. Upstream `EvalMod` never rejects on it.
    let none = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["N"], &none), 0.0));
    assert!(close(db.sum(ModType::Base, &["M"], &none), 1.0));
}

#[test]
fn global_effect_tag_does_not_gate() {
    let tag = ModTag::GlobalEffect {
        effect_type: "Buff".into(),
        effect_name: "Haste".into(),
    };
    let db = db_with(&[base("Speed", 10.0).with_tag(tag)]);
    assert!(close(
        db.sum(ModType::Base, &["Speed"], &EvalConfig::default()),
        10.0
    ));
}

fn frozen_enemy() -> ModDB<'static> {
    let mut enemy = ModDB::new();
    enemy.state.set_condition("Frozen", true);
    enemy
}

#[test]
fn actor_condition_reads_other_actor() {
    let enemy = frozen_enemy();
    let mut player = ModDB::new();
    player.state.actors.insert("enemy".into(), &enemy);
    let on_enemy = ModTag::ActorCondition {
        actor: Some("enemy".into()),
        var: Some("Frozen".into()),
        neg: false,
    };
    let missing = ModTag::ActorCondition {
        actor: Some("minion".into()),
        var: Some("Frozen".into()),
        neg: true,
    };
    player.add_mod(base("Dmg", 5.0).with_tag(on_enemy));
    player.add_mod(base("Dmg", 1.0).with_tag(missing));
    assert!(close(
        player.sum(ModType::Base, &["Dmg"], &EvalConfig::default()),
        6.0
    ));
}

#[test]
fn list_tags_accept_any_member() {
    let enemy = frozen_enemy();
    let mut player = ModDB::new();
    player.state.actors.insert("enemy".into(), &enemy);
    for neg in [false, true] {
        let name = |text: &str| {
            if neg {
                format!("No{text}")
            } else {
                text.into()
            }
        };
        let on_enemy = ModTag::ActorConditionList {
            actor: "enemy".into(),
            var_list: vec!["Chilled".into(), "Frozen".into()],
            neg,
        };
        let types = ModTag::SkillTypeList {
            skill_types: vec![2, 3],
            neg,
        };
        let slots = ModTag::SlotNameList {
            slot_names: vec!["Helmet".into(), "Boots".into()],
            neg,
        };
        player.add_mod(base(&name("Enemy"), 1.0).with_tag(on_enemy));
        player.add_mod(base(&name("Type"), 1.0).with_tag(types));
        player.add_mod(base(&name("Slot"), 1.0).with_tag(slots));
    }
    let sum = |name: &str, cfg: &EvalConfig| player.sum(ModType::Base, &[name], cfg);
    let matching = EvalConfig {
        skill_types: [1, 3].into_iter().collect(),
        slot_name: Some("Boots".into()),
        ..EvalConfig::default()
    };
    let other = EvalConfig {
        skill_types: [1].into_iter().collect(),
        slot_name: Some("Gloves".into()),
        ..EvalConfig::default()
    };
    assert!(close(sum("Enemy", &matching), 1.0));
    assert!(close(sum("NoEnemy", &matching), 0.0));
    for kind in ["Type", "Slot"] {
        assert!(close(sum(kind, &matching), 1.0));
        assert!(close(sum(kind, &other), 0.0));
        assert!(close(sum(&format!("No{kind}"), &matching), 0.0));
        assert!(close(sum(&format!("No{kind}"), &other), 1.0));
    }
}

#[test]
fn a_store_without_a_link_to_the_actor_reads_its_own_condition() {
    let tag = ModTag::ActorCondition {
        actor: Some("enemy".into()),
        var: Some("Frozen".into()),
        neg: false,
    };
    let mut db = db_with(&[base("Dmg", 5.0).with_tag(tag)]);
    let sum = |db: &ModDB<'_>| db.sum(ModType::Base, &["Dmg"], &EvalConfig::default());
    assert!(close(sum(&db), 0.0));
    db.state.set_condition("EnemyFrozen", true);
    assert!(close(sum(&db), 5.0));
    // The linked actor decides.
    let enemy = ModDB::new();
    let mut linked = ModDB::with_parent(&db);
    linked.state.actors.insert("enemy".into(), &enemy);
    assert!(close(sum(&linked), 0.0));
}

#[test]
fn actor_condition_matches_query_actor() {
    let tag = ModTag::ActorCondition {
        actor: Some("enemy".into()),
        var: None,
        neg: false,
    };
    let db = db_with(&[base("Dmg", 5.0).with_tag(tag)]);
    let cfg = EvalConfig {
        actor: Some("enemy".into()),
        ..EvalConfig::default()
    };
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 5.0));
    assert!(close(
        db.sum(ModType::Base, &["Dmg"], &EvalConfig::default()),
        0.0
    ));
}

#[test]
fn tabulate_skips_zero_but_keeps_zero_override() {
    let db = db_with(&[
        base("A", 0.0),
        base("A", 2.0),
        Mod::number("A", ModType::Override, 0.0),
    ]);
    let cfg = EvalConfig::default();
    let all = db.tabulate(None, &["A"], &cfg);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].value, ModValue::Number(2.0));
    assert_eq!(all[1].source_mod.mod_type, ModType::Override);
}

#[test]
fn eval_mod_returns_none_when_a_tag_rejects() {
    let db = ModDB::new();
    let rejected = base("A", 1.0).with_tag(ModTag::condition("Never"));
    assert_eq!(db.eval_mod(&rejected, &EvalConfig::default()), None);
    assert_eq!(
        db.eval_mod(&base("A", 1.0), &EvalConfig::default()),
        Some(ModValue::Number(1.0))
    );
}

#[test]
fn list_entry_value_scales_with_multiplier() {
    let entry = ModValue::ListEntry(
        [
            ("value".to_owned(), ModValue::Number(2.0)),
            ("name".to_owned(), "Aura".into()),
        ]
        .into(),
    );
    let m = Mod::new("Buff", ModType::List, entry).with_tag(ModTag::multiplier("Stacks"));
    let mut db = db_with(&[m]);
    db.state.set_multiplier("Stacks", 3.0);
    let values = db.list(&["Buff"], &EvalConfig::default());
    let expected = ModValue::ListEntry(
        [
            ("value".to_owned(), ModValue::Number(6.0)),
            ("name".to_owned(), "Aura".into()),
        ]
        .into(),
    );
    assert_eq!(values, vec![expected]);
}
