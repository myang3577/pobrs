use serde_json::json;

use super::*;

fn template(value: &serde_json::Value, tags: &serde_json::Value) -> StatModTemplate {
    serde_json::from_value(json!({
        "name": "MinionModifier", "mod_type": "LIST", "value": value,
        "flags": 0, "keyword_flags": 0, "tags": tags,
    }))
    .unwrap_or_else(|e| unreachable!("{e}"))
}

#[test]
fn nested_mod_list_entry_is_decoded_with_the_scaled_value() {
    let inner = json!({
        "name": "Damage", "mod_type": "MORE", "value": null,
        "flags": 0, "keyword_flags": 0, "tags": [],
    });
    let t = template(&json!({ "mod": inner }), &json!([]));
    let Some((m, _)) = template_mod(&t, 25.0) else {
        unreachable!("nested mod entry must convert");
    };
    let ModValue::ListEntry(entry) = m.value else {
        unreachable!("list entry expected");
    };
    assert_eq!(entry.get("value"), Some(&ModValue::Number(25.0)));
    let Some(ModValue::Text(text)) = entry.get("mod") else {
        unreachable!("nested mod JSON expected");
    };
    let decoded: Mod = serde_json::from_str(text).unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(decoded.name, "Damage");
    assert_eq!(decoded.mod_type, ModType::More);
    assert_eq!(decoded.value, ModValue::Number(25.0));
}

#[test]
fn skill_tag_does_not_drop_the_modifier() {
    let tags = json!([{ "type": "Skill", "skillPartList": [1, 2] }]);
    let t = StatModTemplate {
        name: "SkillData".to_owned(),
        ..template(&json!({ "key": "hitTimeMultiplier", "value": 2 }), &tags)
    };
    let Some((m, _)) = template_mod(&t, 0.0) else {
        unreachable!("Skill tag must not drop the modifier");
    };
    // Upstream `EvalMod` ignores the unknown `Skill` tag, so no tag remains.
    assert_eq!(m.tags, [] as [ModTag; 0]);
}

#[test]
fn skill_part_tag_gates_on_the_selected_part() {
    use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

    let sum = |tags: &serde_json::Value, part: Option<u32>| {
        let t = StatModTemplate {
            name: "Damage".to_owned(),
            mod_type: "BASE".to_owned(),
            ..template(&json!(10), tags)
        };
        let Some((m, _)) = template_mod(&t, 0.0) else {
            unreachable!("SkillPart tag must convert");
        };
        let mut db = ModDB::new();
        db.add_mod(m);
        let cfg = EvalConfig {
            skill_part: part,
            ..EvalConfig::default()
        };
        db.sum(ModType::Base, &["Damage"], &cfg)
    };
    let single = json!([{ "type": "SkillPart", "skillPart": 2 }]);
    let list = json!([{ "type": "SkillPart", "skillPartList": [1, 3] }]);
    let negated = json!([{ "type": "SkillPart", "skillPart": 1, "neg": true }]);
    assert_eq!(sum(&single, Some(1)), 0.0);
    assert_eq!(sum(&single, Some(2)), 10.0);
    assert_eq!(sum(&list, Some(1)), 10.0);
    assert_eq!(sum(&list, Some(2)), 0.0);
    assert_eq!(sum(&negated, Some(1)), 0.0);
    assert_eq!(sum(&negated, Some(2)), 10.0);
    // Skills without parts have no `skillPart`: a positive tag never matches.
    assert_eq!(sum(&single, None), 0.0);
}
