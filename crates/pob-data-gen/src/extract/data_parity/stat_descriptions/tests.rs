use std::collections::BTreeMap;

use serde_json::json;

use super::*;
use crate::extract::data_parity::FieldDiffs;
use crate::stat_descriptions::{
    ReminderText, StatDescription, StatDescriptionScope, StatDescriptionVariant, StatLimit,
};

fn description(stats: &[&str], text: &str) -> StatDescription {
    StatDescription {
        stats: stats.iter().map(|stat| (*stat).to_owned()).collect(),
        variants: vec![StatDescriptionVariant {
            limits: vec![StatLimit::Range(Some(1.0), None)],
            text: text.to_owned(),
            transforms: Vec::new(),
            gem_quality: false,
            reminder_ids: Vec::new(),
        }],
    }
}

fn table(descriptions: Vec<StatDescription>) -> StatDescriptions {
    let stat_index = descriptions
        .iter()
        .enumerate()
        .flat_map(|(index, description)| {
            description
                .stats
                .iter()
                .map(move |stat| (stat.clone(), index))
        })
        .collect();
    StatDescriptions {
        scopes: BTreeMap::from([(
            "skill_stat_descriptions".to_owned(),
            StatDescriptionScope {
                parent: Some("stat_descriptions".to_owned()),
                descriptions,
                stat_index,
            },
        )]),
        value_names: BTreeMap::from([("fishing_hook_type".to_owned(), vec!["Hook".to_owned()])]),
        reminder_texts: BTreeMap::new(),
    }
}

#[test]
fn compares_descriptions_by_stats_and_order() -> Result<(), String> {
    let game = Game::Poe1;
    let upstream = table(vec![
        description(&["a"], "A {0}"),
        description(&["b", "c"], "B {0} {1}"),
        description(&["a"], "A again"),
    ]);
    let extracted = table(vec![
        description(&["new"], "New"),
        description(&["a"], "A {0}"),
        description(&["b", "c"], "B changed"),
        description(&["a"], "A again"),
    ]);
    let diffs = compare_json_rows(&rows(game, &extracted)?, &rows(game, &upstream)?);
    let id = |key: &str| format!("poe1/stat_descriptions/skill_stat_descriptions/{key}");
    let kinds: Vec<_> = diffs
        .iter()
        .map(|(id, diff)| (id.as_str(), diff.kind.as_str()))
        .collect();
    let (a, bc, new) = (id("a"), id("b,c"), id("new"));
    assert_eq!(
        kinds,
        [
            (a.as_str(), "field_mismatch"),
            (bc.as_str(), "field_mismatch"),
            (new.as_str(), "extra_in_extracted"),
        ]
    );
    // A description after a new one changes its order. The second `a` description keeps its
    // place and its stat.
    assert_eq!(
        diffs[&a].fields,
        FieldDiffs::from([("after".to_owned(), [json!("new"), Value::Null])])
    );
    assert_eq!(diffs[&bc].fields.keys().collect::<Vec<_>>(), ["variants"]);
    Ok(())
}

#[test]
fn ignores_reminder_ids_and_texts() -> Result<(), String> {
    let game = Game::Poe1;
    let upstream = table(vec![description(&["a"], "A {0}")]);
    let mut extracted = upstream.clone();
    for scope in extracted.scopes.values_mut() {
        for description in &mut scope.descriptions {
            for variant in &mut description.variants {
                variant.reminder_ids = vec!["ReminderTextArea".to_owned()];
            }
        }
    }
    extracted.reminder_texts = BTreeMap::from([(
        "ReminderTextArea".to_owned(),
        ReminderText {
            text: "(Area)".to_owned(),
            ruthless_text: None,
        },
    )]);
    let diffs = compare_json_rows(&rows(game, &extracted)?, &rows(game, &upstream)?);
    assert!(diffs.is_empty(), "{diffs:?}");
    Ok(())
}
