//! Condition, multiplier, per-stat, threshold, and ramp tags.

use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, MultiplierTag, PerStatTag, StatThresholdTag,
};

use super::support::{base, close, db_with, more};

#[test]
fn condition_positive_and_negated() {
    let mut db = db_with(&[
        base("Dmg", 10.0).with_tag(ModTag::condition("Hit")),
        base("Dmg", 1.0).with_tag(ModTag::not_condition("Hit")),
    ]);
    let cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 1.0));
    db.state.set_condition("Hit", true);
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 10.0));
}

#[test]
fn condition_reads_flag_mods_and_cfg_conditions() {
    let db = db_with(&[
        Mod::flag("Condition:Leeching"),
        base("Dmg", 4.0).with_tag(ModTag::condition("Leeching")),
        base("Dmg", 2.0).with_tag(ModTag::condition("Skill")),
    ]);
    let mut cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 4.0));
    cfg.conditions.insert("Skill".into(), true);
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 6.0));
    cfg.override_conditions.insert("Leeching".into(), false);
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 2.0));
}

#[test]
fn condition_list_matches_any() {
    let tag = ModTag::ConditionList {
        var_list: vec!["A".into(), "B".into()],
        neg: false,
    };
    let neg = ModTag::ConditionList {
        var_list: vec!["A".into(), "B".into()],
        neg: true,
    };
    let mut db = db_with(&[base("X", 1.0).with_tag(tag), base("Y", 1.0).with_tag(neg)]);
    let cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["X"], &cfg), 0.0));
    assert!(close(db.sum(ModType::Base, &["Y"], &cfg), 1.0));
    db.state.set_condition("B", true);
    assert!(close(db.sum(ModType::Base, &["X"], &cfg), 1.0));
    assert!(close(db.sum(ModType::Base, &["Y"], &cfg), 0.0));
}

#[test]
fn multiplier_div_base_and_floor() {
    let tag = ModTag::Multiplier(MultiplierTag {
        var: "Charge".into(),
        div: Some(2.0),
        base: 1.0,
        ..MultiplierTag::default()
    });
    let mut db = db_with(&[base("Dmg", 3.0).with_tag(tag)]);
    let cfg = EvalConfig::default();
    db.state.set_multiplier("Charge", 5.0);
    // floor(5 / 2) = 2 -> 3 * 2 + 1
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 7.0));
}

#[test]
fn multiplier_limit_caps_the_count() {
    let tag = ModTag::Multiplier(MultiplierTag {
        var: "Charge".into(),
        limit: Some(4.0),
        ..MultiplierTag::default()
    });
    let mut db = db_with(&[base("Dmg", 2.0).with_tag(tag)]);
    db.state.set_multiplier("Charge", 10.0);
    assert!(close(
        db.sum(ModType::Base, &["Dmg"], &EvalConfig::default()),
        8.0
    ));
}

#[test]
fn multiplier_limit_var_and_limit_total() {
    let by_var = ModTag::Multiplier(MultiplierTag {
        var: "Charge".into(),
        limit_var: Some("MaxCharge".into()),
        ..MultiplierTag::default()
    });
    let total = ModTag::Multiplier(MultiplierTag {
        var: "Charge".into(),
        limit: Some(15.0),
        limit_total: true,
        ..MultiplierTag::default()
    });
    let mut db = db_with(&[
        base("A", 2.0).with_tag(by_var),
        base("B", 2.0).with_tag(total),
    ]);
    db.state.set_multiplier("Charge", 10.0);
    db.state.set_multiplier("MaxCharge", 3.0);
    let cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["A"], &cfg), 6.0));
    // Total 2 * 10 = 20 is capped at 15; the count is not capped.
    assert!(close(db.sum(ModType::Base, &["B"], &cfg), 15.0));
}

#[test]
fn multiplier_reads_multiplier_mods_and_cfg() {
    let db = db_with(&[
        base("Multiplier:Charge", 2.0),
        base("Dmg", 10.0).with_tag(ModTag::multiplier("Charge")),
    ]);
    let mut cfg = EvalConfig::default();
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 20.0));
    cfg.multipliers.insert("Charge".into(), 1.0);
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 30.0));
}

#[test]
fn multiplier_override_replaces_count() {
    let mut db = db_with(&[
        Mod::number("Multiplier:Charge", ModType::Override, 1.0),
        base("Dmg", 10.0).with_tag(ModTag::multiplier("Charge")),
    ]);
    db.state.set_multiplier("Charge", 6.0);
    assert!(close(
        db.sum(ModType::Base, &["Dmg"], &EvalConfig::default()),
        10.0
    ));
}

#[test]
fn multiplier_on_more_mod() {
    let db = db_with(&[
        more("Dmg", 5.0).with_tag(ModTag::multiplier("Charge")),
        base("Multiplier:Charge", 4.0),
    ]);
    assert!(close(db.more(&["Dmg"], &EvalConfig::default()), 1.2));
}

#[test]
fn per_stat_scales_with_div_and_limit() {
    let tag = ModTag::PerStat(PerStatTag {
        stat: "Dex".into(),
        div: Some(10.0),
        limit: Some(5.0),
        ..PerStatTag::default()
    });
    let mut db = db_with(&[base("Acc", 2.0).with_tag(tag)]);
    let cfg = EvalConfig::default();
    db.state.set_stat("Dex", 47.0);
    assert!(close(db.sum(ModType::Base, &["Acc"], &cfg), 8.0));
    db.state.set_stat("Dex", 400.0);
    assert!(close(db.sum(ModType::Base, &["Acc"], &cfg), 10.0));
}

#[test]
fn per_stat_limit_total_and_cfg_stats() {
    let tag = ModTag::PerStat(PerStatTag {
        stat: "SkillStat".into(),
        limit: Some(5.0),
        limit_total: true,
        ..PerStatTag::default()
    });
    let db = db_with(&[base("X", 2.0).with_tag(tag)]);
    let mut cfg = EvalConfig::default();
    cfg.stats.insert("SkillStat".into(), 10.0);
    assert!(close(db.sum(ModType::Base, &["X"], &cfg), 5.0));
}

#[test]
fn stat_threshold_lower_and_upper() {
    let lower = ModTag::StatThreshold(StatThresholdTag {
        stat: "Str".into(),
        threshold: 100.0,
        upper: false,
        threshold_stat: None,
    });
    let upper = ModTag::StatThreshold(StatThresholdTag {
        stat: "Str".into(),
        threshold: 100.0,
        upper: true,
        threshold_stat: None,
    });
    let mut db = db_with(&[
        base("L", 1.0).with_tag(lower),
        base("U", 1.0).with_tag(upper),
    ]);
    let cfg = EvalConfig::default();
    db.state.set_stat("Str", 99.0);
    assert!(close(db.sum(ModType::Base, &["L"], &cfg), 0.0));
    assert!(close(db.sum(ModType::Base, &["U"], &cfg), 1.0));
    db.state.set_stat("Str", 100.0);
    assert!(close(db.sum(ModType::Base, &["L"], &cfg), 1.0));
    assert!(close(db.sum(ModType::Base, &["U"], &cfg), 1.0));
    db.state.set_stat("Str", 101.0);
    assert!(close(db.sum(ModType::Base, &["U"], &cfg), 0.0));
}

#[test]
fn stat_threshold_compares_against_another_stat() {
    let lowest = ModTag::StatThreshold(StatThresholdTag {
        stat: "LightningResistTotal".into(),
        threshold: 0.0,
        upper: true,
        threshold_stat: Some("ColdResistTotal".into()),
    });
    let mut db = db_with(&[base("X", 1.0).with_tag(lowest)]);
    let cfg = EvalConfig::default();
    db.state.set_stat("ColdResistTotal", 100.0);
    db.state.set_stat("LightningResistTotal", 120.0);
    assert!(close(db.sum(ModType::Base, &["X"], &cfg), 0.0));
    // A tie passes.
    db.state.set_stat("LightningResistTotal", 100.0);
    assert!(close(db.sum(ModType::Base, &["X"], &cfg), 1.0));
    db.state.set_stat("LightningResistTotal", 73.0);
    assert!(close(db.sum(ModType::Base, &["X"], &cfg), 1.0));
}

#[test]
fn distance_ramp_interpolates_linearly() {
    let tag = ModTag::DistanceRamp {
        ramp: vec![(10.0, 1.0), (30.0, 0.5), (50.0, 0.0)],
    };
    let db = db_with(&[base("Dmg", 100.0).with_tag(tag)]);
    let at = |distance: Option<f64>| {
        let cfg = EvalConfig {
            distance,
            ..EvalConfig::default()
        };
        db.sum(ModType::Base, &["Dmg"], &cfg)
    };
    assert!(close(at(Some(0.0)), 100.0));
    assert!(close(at(Some(10.0)), 100.0));
    assert!(close(at(Some(20.0)), 75.0));
    assert!(close(at(Some(30.0)), 50.0));
    assert!(close(at(Some(40.0)), 25.0));
    assert!(close(at(Some(80.0)), 0.0));
    assert!(close(at(None), 0.0));
}

#[test]
fn multiplier_reads_actor_store() {
    let mut enemy = ModDB::new();
    enemy.state.set_multiplier("Stacks", 3.0);
    let tag = ModTag::Multiplier(MultiplierTag {
        var: "Stacks".into(),
        actor: Some("enemy".into()),
        ..MultiplierTag::default()
    });
    let mut player = ModDB::new();
    player.state.actors.insert("enemy".into(), &enemy);
    player.add_mod(base("Dmg", 2.0).with_tag(tag.clone()));
    assert!(close(
        player.sum(ModType::Base, &["Dmg"], &EvalConfig::default()),
        6.0
    ));
    let orphan = db_with(&[base("Dmg", 2.0).with_tag(tag)]);
    assert!(close(
        orphan.sum(ModType::Base, &["Dmg"], &EvalConfig::default()),
        0.0
    ));
}

#[test]
fn global_limit_caps_combined_sum() {
    let limit = ModTag::GlobalLimit {
        limit: 10.0,
        key: "cap".into(),
    };
    let db = db_with(&[
        base("Dmg", 6.0)
            .with_tag(ModTag::condition("On"))
            .with_tag(limit.clone()),
        base("Dmg", 6.0)
            .with_tag(ModTag::condition("On"))
            .with_tag(limit),
    ]);
    let cfg = EvalConfig {
        conditions: [("On".to_owned(), true)].into(),
        ..EvalConfig::default()
    };
    assert!(close(db.sum(ModType::Base, &["Dmg"], &cfg), 10.0));
}
