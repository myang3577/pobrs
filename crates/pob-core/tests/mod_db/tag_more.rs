//! Tags that `ModParser` and `SkillStatMap` need beyond the basic set.

use std::sync::Arc;

use pob_core::mod_db::{
    Combined, EvalConfig, ItemConditionTag, ItemInfo, ItemScope, Mod, ModDB, ModStore, ModTag,
    ModType, MultiplierTag, MultiplierThresholdTag, PerStatTag, PercentStatTag, SkillNameTag,
    SocketInfo, SocketSpec, SocketedInTag,
};

use super::support::{base, close, db_with};

/// Sums `Base` values of "X" for `tag`.
fn sum_with(db: &ModDB<'_>, cfg: &EvalConfig) -> f64 {
    db.sum(ModType::Base, &["X"], cfg)
}

fn tagged(tag: ModTag) -> ModDB<'static> {
    db_with(&[base("X", 10.0).with_tag(tag)])
}

#[test]
fn multiplier_var_list_div_var_and_no_floor() {
    let mut db = tagged(ModTag::Multiplier(MultiplierTag {
        var: "Ignored".into(),
        var_list: vec!["A".into(), "B".into()],
        div_var: Some("Div".into()),
        no_floor: true,
        ..MultiplierTag::default()
    }));
    db.state.set_multiplier("A", 2.0);
    db.state.set_multiplier("B", 3.0);
    db.state.set_multiplier("Div", 4.0);
    // 5 / 4 = 1.25 without flooring.
    assert!(close(sum_with(&db, &EvalConfig::default()), 12.5));
}

#[test]
fn multiplier_invert() {
    let mut db = tagged(ModTag::Multiplier(MultiplierTag {
        var: "A".into(),
        invert: true,
        ..MultiplierTag::default()
    }));
    let cfg = EvalConfig::default();
    assert!(close(sum_with(&db, &cfg), 0.0));
    db.state.set_multiplier("A", 4.0);
    assert!(close(sum_with(&db, &cfg), 2.5));
}

#[test]
fn multiplier_limit_stat_and_neg_total() {
    let mut db = tagged(ModTag::Multiplier(MultiplierTag {
        var: "A".into(),
        limit_stat: Some("Cap".into()),
        limit_total: true,
        ..MultiplierTag::default()
    }));
    db.state.set_multiplier("A", 5.0);
    db.state.set_stat("Cap", 30.0);
    assert!(close(sum_with(&db, &EvalConfig::default()), 30.0));

    let mut floor = tagged(ModTag::Multiplier(MultiplierTag {
        var: "A".into(),
        base: -100.0,
        limit: Some(-20.0),
        limit_neg_total: true,
        ..MultiplierTag::default()
    }));
    floor.state.set_multiplier("A", 2.0);
    // 10 * 2 - 100 = -80, raised to the lower bound of -20.
    assert!(close(sum_with(&floor, &EvalConfig::default()), -20.0));
}

#[test]
fn multiplier_limit_actor_reads_the_other_store() {
    let mut enemy = ModDB::new();
    enemy.state.set_multiplier("Cap", 3.0);
    let mut player = tagged(ModTag::Multiplier(MultiplierTag {
        var: "A".into(),
        limit_var: Some("Cap".into()),
        limit_actor: Some("enemy".into()),
        ..MultiplierTag::default()
    }));
    player.state.set_multiplier("A", 5.0);
    player.state.actors.insert("enemy".into(), &enemy);
    assert!(close(sum_with(&player, &EvalConfig::default()), 30.0));

    let mut missing = tagged(ModTag::Multiplier(MultiplierTag {
        var: "A".into(),
        limit_actor: Some("nobody".into()),
        ..MultiplierTag::default()
    }));
    missing.state.set_multiplier("A", 5.0);
    assert!(close(sum_with(&missing, &EvalConfig::default()), 0.0));
}

#[test]
fn per_stat_stat_list_and_div_var() {
    let mut db = tagged(ModTag::PerStat(PerStatTag {
        stat_list: vec!["Str".into(), "Dex".into()],
        div_var: Some("Per".into()),
        ..PerStatTag::default()
    }));
    db.state.set_stat("Str", 50.0);
    db.state.set_stat("Dex", 70.0);
    db.state.set_multiplier("Per", 40.0);
    // floor(120 / 40) = 3
    assert!(close(sum_with(&db, &EvalConfig::default()), 30.0));
}

#[test]
fn percent_stat_rounds_up() {
    let mut db = tagged(ModTag::PercentStat(PercentStatTag {
        stat: "Life".into(),
        percent: Some(5.0),
        ..PercentStatTag::default()
    }));
    db.state.set_stat("Life", 101.0);
    // ceil(10 * 5.05) = 51
    assert!(close(sum_with(&db, &EvalConfig::default()), 51.0));

    let mut limited = tagged(ModTag::PercentStat(PercentStatTag {
        stat: "Life".into(),
        percent_var: Some("Pct".into()),
        floor: true,
        limit: Some(40.0),
        limit_total: true,
        ..PercentStatTag::default()
    }));
    limited.state.set_stat("Life", 101.0);
    limited.state.set_multiplier("Pct", 5.0);
    // floor(5.05) = 5 -> ceil(10 * 5) = 50, capped at 40
    assert!(close(sum_with(&limited, &EvalConfig::default()), 40.0));
}

#[test]
fn limit_tag_caps_the_value() {
    let fixed = tagged(ModTag::Limit {
        limit: Some(4.0),
        limit_var: None,
        neg: false,
    });
    assert!(close(sum_with(&fixed, &EvalConfig::default()), 4.0));
    let mut var = tagged(ModTag::Limit {
        limit: None,
        limit_var: Some("Cap".into()),
        neg: false,
    });
    var.state.set_multiplier("Cap", 7.0);
    assert!(close(sum_with(&var, &EvalConfig::default()), 7.0));
}

#[test]
fn multiplier_threshold_bounds() {
    let tag = |upper, equals| {
        ModTag::MultiplierThreshold(MultiplierThresholdTag {
            var: "A".into(),
            threshold: Some(5.0),
            upper,
            equals,
            ..MultiplierThresholdTag::default()
        })
    };
    let sum = |value: f64, upper, equals| {
        let mut db = tagged(tag(upper, equals));
        db.state.set_multiplier("A", value);
        sum_with(&db, &EvalConfig::default())
    };
    assert!(close(sum(5.0, false, false), 10.0));
    assert!(close(sum(4.0, false, false), 0.0));
    assert!(close(sum(5.0, true, false), 10.0));
    assert!(close(sum(6.0, true, false), 0.0));
    assert!(close(sum(5.0, false, true), 10.0));
    assert!(close(sum(6.0, false, true), 0.0));
}

#[test]
fn melee_proximity_ramp() {
    let db = tagged(ModTag::MeleeProximity { max_factor: 1.0 });
    let sum = |distance: Option<f64>| {
        sum_with(
            &db,
            &EvalConfig {
                distance,
                ..EvalConfig::default()
            },
        )
    };
    assert!(close(sum(Some(10.0)), 10.0));
    assert!(close(sum(Some(27.5)), 5.0));
    assert!(close(sum(Some(45.0)), 0.0));
    // Upstream leaves the gap between 15 and 16 unscaled.
    assert!(close(sum(Some(15.5)), 10.0));
    assert!(close(sum(None), 0.0));
}

#[test]
fn skill_part_and_base_flag() {
    let part = tagged(ModTag::SkillPart {
        skill_parts: vec![2, 3],
        neg: false,
    });
    let not_part = tagged(ModTag::SkillPart {
        skill_parts: vec![2],
        neg: true,
    });
    let flag = tagged(ModTag::BaseFlag {
        base_flag: "spell".into(),
        neg: false,
    });
    let mut cfg = EvalConfig::default();
    assert!(close(sum_with(&part, &cfg), 0.0));
    assert!(close(sum_with(&not_part, &cfg), 10.0));
    assert!(close(sum_with(&flag, &cfg), 0.0));
    cfg.skill_part = Some(3);
    cfg.base_flags.insert("spell".into());
    assert!(close(sum_with(&part, &cfg), 10.0));
    assert!(close(sum_with(&not_part, &cfg), 10.0));
    assert!(close(sum_with(&flag, &cfg), 10.0));
    cfg.skill_part = Some(2);
    assert!(close(sum_with(&not_part, &cfg), 0.0));
}

#[test]
fn skill_name_summon_skill_and_transfigured() {
    let mut db = tagged(ModTag::SkillName(SkillNameTag {
        skill_names: vec!["Raise Spectre".into()],
        summon_skill: true,
        ..SkillNameTag::default()
    }));
    let cfg = EvalConfig {
        skill_name: Some("Other".into()),
        summon_skill_name: Some("raise spectre".into()),
        ..EvalConfig::default()
    };
    assert!(close(sum_with(&db, &cfg), 10.0));

    db = tagged(ModTag::SkillName(SkillNameTag {
        skill_names: vec!["Arc".into()],
        include_transfigured: true,
        ..SkillNameTag::default()
    }));
    let cfg = EvalConfig {
        skill_name: Some("Arc of Surging".into()),
        ..EvalConfig::default()
    };
    assert!(close(sum_with(&db, &cfg), 0.0));
    for name in ["arc", "arc of surging"] {
        Arc::make_mut(&mut db.state.gem_game_ids).insert(name.into(), "Arc".into());
    }
    assert!(close(sum_with(&db, &cfg), 10.0));
}

fn ring(name: &str, lines: &[&str]) -> ItemInfo {
    ItemInfo {
        name: name.into(),
        item_type: "Ring".into(),
        rarity: "RARE".into(),
        explicit_lines: lines.iter().map(|l| (*l).to_owned()).collect(),
        ..ItemInfo::default()
    }
}

fn with_rings(tag: ItemConditionTag) -> ModDB<'static> {
    let mut db = tagged(ModTag::ItemCondition(tag));
    let mut one = ring("Ring A", &["+10 to Maximum Life"]);
    one.other_lines.push("+10% to Fire Resistance".into());
    one.other_lines.push("Has a Cold modifier".into());
    one.shaper = true;
    db.state.items.insert("Ring 1".into(), one);
    db.state
        .items
        .insert("Ring 2".into(), ring("Ring B", &["+5 to Mana"]));
    db
}

#[test]
fn item_condition_searches_modifier_lines() {
    let tag = |search: &str, slot: &str, neg| ItemConditionTag {
        item_slot: slot.into(),
        search_cond: Some(search.into()),
        neg,
        ..ItemConditionTag::default()
    };
    let cfg = EvalConfig::default();
    assert!(close(
        sum_with(&with_rings(tag("maximum life", "ring 1", false)), &cfg),
        10.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("maximum life", "Ring 2", false)), &cfg),
        0.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("maximum life", "Ring 2", true)), &cfg),
        10.0
    ));
    // Lines of other kinds count, but not with the `explicit ` prefix, and not as a modifier name.
    assert!(close(
        sum_with(&with_rings(tag("fire", "Ring 1", false)), &cfg),
        10.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("explicit fire", "Ring 1", false)), &cfg),
        0.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("fire", "Ring 1", true)), &cfg),
        0.0
    ));
    // A missing item fails, unless the tag is negated.
    assert!(close(
        sum_with(&with_rings(tag("life", "Amulet", false)), &cfg),
        0.0
    ));
    assert!(close(
        sum_with(&with_rings(tag("life", "Amulet", true)), &cfg),
        10.0
    ));
}

#[test]
fn item_condition_excludes_non_life_body_armour_lines() {
    let body_tag = ItemConditionTag {
        item_slot: "Body Armour".into(),
        search_cond: Some("life".into()),
        neg: true,
        ..ItemConditionTag::default()
    };
    let make_db = |lines: &[&str]| {
        let mut db = ModDB::new();
        db.add_mod(
            Mod::number("Life", ModType::Inc, 15.0)
                .with_tag(ModTag::ItemCondition(body_tag.clone())),
        );
        db.state.items.insert(
            "Body Armour".into(),
            ItemInfo {
                name: "Servant of Decay".into(),
                item_type: "Body Armour".into(),
                explicit_lines: lines.iter().map(|s| (*s).to_owned()).collect(),
                ..ItemInfo::default()
            },
        );
        db
    };
    let cfg = EvalConfig::default();
    assert!(close(
        make_db(&[
            "6% of Damage from Hits is taken from Void Spawns' Life before you per Void Spawn"
        ])
        .sum(ModType::Inc, &["Life"], &cfg),
        15.0
    ));
    assert!(close(
        make_db(&["+80 to maximum Life"]).sum(ModType::Inc, &["Life"], &cfg),
        0.0
    ));
}

#[test]
fn item_condition_flags_both_slots_and_cfg_item() {
    let shaper = ItemConditionTag {
        item_slot: "Ring 1".into(),
        shaper_cond: Some(true),
        ..ItemConditionTag::default()
    };
    let cfg = EvalConfig::default();
    assert!(close(sum_with(&with_rings(shaper), &cfg), 10.0));

    let both = ItemConditionTag {
        item_slot: "Ring".into(),
        scope: ItemScope::BothSlots,
        rarity_cond: Some("RARE".into()),
        ..ItemConditionTag::default()
    };
    assert!(close(sum_with(&with_rings(both.clone()), &cfg), 10.0));
    let named = ItemConditionTag {
        name_cond: Some("ring b".into()),
        ..both
    };
    // Ring A does not have that name.
    assert!(close(sum_with(&with_rings(named), &cfg), 0.0));

    let fallback = tagged(ModTag::ItemCondition(ItemConditionTag {
        item_slot: "Ring 1".into(),
        rarity_cond: Some("UNIQUE".into()),
        ..ItemConditionTag::default()
    }));
    let cfg = EvalConfig {
        item: Some(ItemInfo {
            rarity: "UNIQUE".into(),
            ..ItemInfo::default()
        }),
        ..EvalConfig::default()
    };
    assert!(close(sum_with(&fallback, &cfg), 10.0));
}

#[test]
fn item_condition_kalandras_touch_uses_the_other_slot() {
    let mut db = tagged(ModTag::ItemCondition(ItemConditionTag {
        item_slot: "Ring 1".into(),
        rarity_cond: Some("RARE".into()),
        ..ItemConditionTag::default()
    }));
    let mut touch = ring("Kalandra's Touch", &[]);
    touch.rarity = "UNIQUE".into();
    db.state.items.insert("Ring 1".into(), touch);
    db.state.items.insert("Ring 2".into(), ring("Ring B", &[]));
    assert!(close(sum_with(&db, &EvalConfig::default()), 10.0));
}

#[test]
fn socketed_in_checks_slot_keyword_and_sockets() {
    let slot_keyword = tagged(ModTag::SocketedIn(SocketedInTag {
        slot_name: Some("Helmet".into()),
        keyword: Some("golem".into()),
        ..SocketedInTag::default()
    }));
    let mut cfg = EvalConfig {
        slot_name: Some("Helmet".into()),
        ..EvalConfig::default()
    };
    assert!(close(sum_with(&slot_keyword, &cfg), 0.0));
    cfg.gem_keywords.insert("golem".into());
    assert!(close(sum_with(&slot_keyword, &cfg), 10.0));
    cfg.slot_name = Some("Gloves".into());
    assert!(close(sum_with(&slot_keyword, &cfg), 0.0));

    let empty = tagged(ModTag::SocketedIn(SocketedInTag::default()));
    assert!(close(sum_with(&empty, &cfg), 0.0));

    let negated = tagged(ModTag::SocketedIn(SocketedInTag {
        slot_name: Some("Helmet".into()),
        neg: true,
        ..SocketedInTag::default()
    }));
    assert!(close(sum_with(&negated, &cfg), 10.0));
}

#[test]
fn socketed_in_socket_rules() {
    let tag = |sockets| {
        tagged(ModTag::SocketedIn(SocketedInTag {
            socket_color: Some("R".into()),
            sockets: Some(sockets),
            ..SocketedInTag::default()
        }))
    };
    let cfg = |socket| EvalConfig {
        socket,
        ..EvalConfig::default()
    };
    let red = SocketInfo {
        color: Some("R".into()),
        strength_gems: 2,
        number: Some(3),
        ..SocketInfo::default()
    };
    assert!(close(
        sum_with(&tag(SocketSpec::All), &cfg(red.clone())),
        10.0
    ));
    let mixed = SocketInfo {
        dexterity_gems: 1,
        ..red.clone()
    };
    assert!(close(sum_with(&tag(SocketSpec::All), &cfg(mixed)), 0.0));
    assert!(close(
        sum_with(&tag(SocketSpec::Fewer(3)), &cfg(red.clone())),
        10.0
    ));
    assert!(close(
        sum_with(&tag(SocketSpec::Fewer(2)), &cfg(red.clone())),
        0.0
    ));
    let list = tag(SocketSpec::Numbers(vec![1, 3]));
    assert!(close(sum_with(&list, &cfg(red.clone())), 10.0));
    let no_number = SocketInfo {
        number: None,
        ..red
    };
    assert!(close(sum_with(&list, &cfg(no_number)), 0.0));
}

#[test]
fn combine_by_type_dispatches_like_upstream() {
    let mut db = db_with(&[
        base("X", 2.0),
        Mod::number("X", ModType::More, 10.0),
        Mod::flag("X"),
        Mod::number("X", ModType::Max, 4.0),
    ]);
    db.add_mod(Mod::number("X", ModType::Override, 7.0));
    let cfg = EvalConfig::default();
    assert_eq!(
        db.combine_by_type(ModType::Base, &["X"], &cfg),
        Combined::Number(2.0)
    );
    assert!(matches!(
        db.combine_by_type(ModType::More, &["X"], &cfg),
        Combined::Number(n) if close(n, 1.1)
    ));
    assert_eq!(
        db.combine_by_type(ModType::Flag, &["X"], &cfg),
        Combined::Flag(true)
    );
    assert_eq!(
        db.combine_by_type(ModType::Max, &["X"], &cfg),
        Combined::Max(Some(4.0))
    );
    assert!(matches!(
        db.combine_by_type(ModType::Override, &["X"], &cfg),
        Combined::Override(Some(_))
    ));
    assert!(matches!(
        db.combine_by_type(ModType::List, &["X"], &cfg),
        Combined::List(list) if list.is_empty()
    ));
}
