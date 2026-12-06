//! Numeric contributors and their aggregation semantics.

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{
    EvalConfig, KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue,
    MultiplierTag, PerStatTag,
};

#[test]
fn tabulation_uses_the_child_context_for_parent_modifiers() {
    let mut parent = ModDB::new();
    parent.add_list(&[
        Mod::number("Damage", ModType::Base, 4.0)
            .with_source("Tree:Power")
            .with_flags(ModFlags::ATTACK)
            .with_keyword_flags(KeywordFlags::HIT)
            .with_tag(ModTag::condition("Ready"))
            .with_tag(ModTag::PerStat(PerStatTag {
                stat: "Str".to_owned(),
                div: Some(10.0),
                ..PerStatTag::default()
            })),
        Mod::number("Damage", ModType::Base, 100.0)
            .with_source("Tree:Inactive")
            .with_tag(ModTag::not_condition("Ready")),
    ]);
    let mut child = ModDB::with_parent(&parent);
    child.state.set_stat("Str", 35.0);
    child.state.set_condition("Ready", true);
    child.state.set_multiplier("Stacks", 3.0);
    child.add_mod(
        Mod::number("Damage", ModType::Base, 2.0)
            .with_source("Item:Blade")
            .with_tag(ModTag::Multiplier(MultiplierTag {
                var: "Stacks".to_owned(),
                ..MultiplierTag::default()
            })),
    );
    let names = &["Damage"];
    let mut cfg = EvalConfig::default();
    assert_eq!(child.tabulate_numeric(ModType::Base, names, &cfg).len(), 1);
    cfg.flags = ModFlags::ATTACK;
    assert_eq!(child.tabulate_numeric(ModType::Base, names, &cfg).len(), 1);
    cfg.keyword_flags = KeywordFlags::HIT;
    let rows = child.tabulate_numeric(ModType::Base, names, &cfg);
    let contributors: Vec<_> = rows
        .iter()
        .map(|row| (row.source_mod.source.as_deref(), row.value.as_number()))
        .collect();
    assert_eq!(
        contributors,
        [
            (Some("Item:Blade"), Some(6.0)),
            (Some("Tree:Power"), Some(12.0))
        ]
    );
    assert_eq!(child.sum(ModType::Base, names, &cfg), 18.0);
    cfg.source = Some("Tree".to_owned());
    assert_eq!(child.tabulate_numeric(ModType::Base, names, &cfg).len(), 1);
}

#[test]
fn numeric_types_use_independent_limits_and_override_precedence() -> Result<(), serde_json::Error> {
    let limited = |name, kind, value| {
        Mod::number(name, kind, value).with_tag(ModTag::GlobalLimit {
            key: "shared".to_owned(),
            limit: 20.0,
        })
    };
    let mut parent = ModDB::new();
    parent.add_list(&[
        limited("Life", ModType::Inc, 9.0),
        Mod::number("Life", ModType::Override, 55.0).with_source("Tree:Override"),
        Mod::number("Life", ModType::More, 24.9),
    ]);
    let mut db = ModDB::with_parent(&parent);
    db.add_list(&[
        limited("Life", ModType::Base, 16.0),
        limited("OtherLife", ModType::Base, 12.0),
        limited("Life", ModType::Inc, 18.0),
        limited("OtherLife", ModType::Inc, 10.0),
        limited("OtherLife", ModType::More, 8.0),
        Mod::new("Life", ModType::Override, ModValue::Bool(false)),
        Mod::number("OtherLife", ModType::Override, 0.0).with_source("Config"),
    ]);
    let cfg = EvalConfig::default();
    let names = &["Life", "OtherLife"];
    let mut breakdown = StatBreakdown::new("Life");
    breakdown.add_scaled(&db, names, &cfg);
    breakdown.add_query(&db, ModType::Override, names, &cfg);
    assert_eq!(breakdown.base_total, 20.0);
    assert_eq!(breakdown.inc_total, 29.0);
    assert_eq!(breakdown.more_mult, db.more(names, &cfg));
    assert_eq!(breakdown.more_mult, 1.08 * 1.25);
    assert_eq!(breakdown.override_value, Some(0.0));
    assert_eq!(db.combine(names, &cfg), 0.0);
    let rows: Vec<_> = breakdown
        .entries
        .iter()
        .map(|row| (row.mod_type, row.value))
        .collect();
    assert_eq!(
        rows,
        [
            (ModType::Base, 16.0),
            (ModType::Base, 4.0),
            (ModType::Inc, 18.0),
            (ModType::Inc, 2.0),
            (ModType::Inc, 9.0),
            (ModType::More, 8.0),
            (ModType::More, 24.9),
            (ModType::Override, 0.0)
        ]
    );
    let encoded = serde_json::to_string(&breakdown)?;
    assert_eq!(breakdown, serde_json::from_str::<StatBreakdown>(&encoded)?);
    Ok(())
}

#[test]
fn bounds_report_the_values_used_by_min_and_max() {
    let mut db = ModDB::new();
    db.add_list(&[
        Mod::number("Cap", ModType::Max, 6.0).with_tag(ModTag::GlobalLimit {
            key: "cap".to_owned(),
            limit: 3.0,
        }),
        Mod::number("Cap", ModType::Max, -1.0),
        Mod::number("Cap", ModType::Min, -2.0),
    ]);
    let cfg = EvalConfig::default();
    let mut breakdown = StatBreakdown::new("Cap");
    for kind in [ModType::Min, ModType::Max] {
        breakdown.add_entries(&db, kind, &["Cap"], &cfg);
    }
    let values: Vec<_> = breakdown
        .entries
        .iter()
        .map(|row| (row.mod_type, Some(row.value)))
        .collect();
    assert_eq!(
        values,
        [
            (ModType::Min, db.min_val(&["Cap"], &cfg)),
            (ModType::Max, db.max_val(&["Cap"], &cfg))
        ]
    );
    assert_eq!(
        values,
        [(ModType::Min, Some(-2.0)), (ModType::Max, Some(6.0))]
    );
}

#[test]
fn supporting_rows_do_not_shadow_primary_rows() {
    let mut db = ModDB::new();
    let modifier = Mod::number("Speed", ModType::Inc, 10.0).with_source("Tree:Agility");
    db.add_list(&[modifier.clone(), modifier]);
    let cfg = EvalConfig::default();
    let mut breakdown = StatBreakdown::new("Speed");
    breakdown.add_entries(&db, ModType::Inc, &["Speed"], &cfg);
    breakdown.add_query(&db, ModType::Inc, &["Speed"], &cfg);
    breakdown.add_entries(&db, ModType::Inc, &["Speed"], &cfg);
    let primary: Vec<_> = breakdown
        .entries
        .iter()
        .filter(|entry| entry.primary)
        .collect();
    assert_eq!(primary.len(), 2);
    assert_eq!(
        primary.iter().map(|entry| entry.value).sum::<f64>(),
        breakdown.inc_total
    );
    assert_eq!(
        breakdown
            .entries
            .iter()
            .filter(|entry| !entry.primary)
            .count(),
        2
    );
}
