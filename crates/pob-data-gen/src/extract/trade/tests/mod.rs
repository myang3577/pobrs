//! Offline unit tests for the trade query-mod generators, API parser, and JSON compare tool.
//! Tests use committed in-memory fixtures and never contact the live GGG API.

mod poe1;
mod poe2;

use std::collections::BTreeMap;

use serde_json::json;

use super::api::{TradeSiteCategory, TradeSiteStat, parse_trade_stats};
use super::json_compare::{compare_json_values, json_values_equal};
use super::{find_number_token, strip_mod_text};
use crate::extract::data_parity::test_ring_base;
use crate::extract::mods::ExportedMod;
use crate::game_data::BaseItemDef;

pub(super) fn exported_mod(
    kind: Option<&str>,
    lines: &[&str],
    stat_order: &[f64],
    group: &str,
    weights: &[(&str, i32)],
) -> ExportedMod {
    ExportedMod {
        kind: kind.map(str::to_owned),
        affix: String::new(),
        lines: lines.iter().map(|s| (*s).to_owned()).collect(),
        stat_order: stat_order.to_vec(),
        level: 1,
        group: group.to_owned(),
        weight_key: weights.iter().map(|(k, _)| (*k).to_owned()).collect(),
        weight_val: weights.iter().map(|(_, v)| *v).collect(),
        weight_multiplier_key: Vec::new(),
        weight_multiplier_val: Vec::new(),
        tags: Vec::new(),
        mod_tags: Vec::new(),
        unscalable: false,
        node_type: None,
        trade_hashes: BTreeMap::new(),
    }
}

pub(super) fn test_base(
    base_id: &str,
    name: &str,
    item_type: &str,
    sub_type: Option<&str>,
    tags: &[&str],
    implicit: Option<&str>,
) -> Result<BaseItemDef, String> {
    let mut base = test_ring_base(base_id, name, 1, implicit)?;
    base.item_type = item_type.to_owned();
    base.sub_type = sub_type.map(str::to_owned);
    base.tags = tags.iter().map(|t| (*t).to_owned()).collect();
    Ok(base)
}

pub(super) fn stat(id: &str, text: &str) -> TradeSiteStat {
    TradeSiteStat {
        id: id.to_owned(),
        text: text.to_owned(),
    }
}

#[test]
fn parses_normalizes_newlines_and_sorts_trade_stats() -> Result<(), String> {
    let raw = r#"{
        "result": [
            {
                "id": "pseudo",
                "entries": [
                    {"id": "pseudo.b", "text": "+# to\nStrength"},
                    {"id": "pseudo.a", "text": "+# to Life"},
                    {"id": "pseudo.a0", "text": "+# to Life"}
                ]
            }
        ]
    }"#;
    let parsed = parse_trade_stats(raw)?;
    assert_eq!(parsed.len(), 1);
    let ids: Vec<&str> = parsed[0].entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, vec!["pseudo.a", "pseudo.a0", "pseudo.b"]);
    assert_eq!(parsed[0].entries[2].text, "+# to Strength");
    Ok(())
}

#[test]
fn rejects_trade_stats_api_error() {
    let raw = r#"{"error": {"message": "Rate limit exceeded"}}"#;
    assert!(parse_trade_stats(raw).is_err_and(|e| e.contains("Rate limit exceeded")));
}

#[test]
fn finds_numeric_range_and_scalar_tokens_like_lua() {
    let tok = find_number_token("+(10-20) to maximum Life", 0);
    assert_eq!(
        tok.as_ref()
            .map(|t| (t.start, t.end, t.sign.as_str(), t.min, t.max)),
        Some((0, 8, "+", 10.0, 20.0))
    );
    let tok2 = find_number_token("+(10-20) to maximum Life", 1);
    assert_eq!(
        tok2.as_ref()
            .map(|t| (t.start, t.end, t.sign.as_str(), t.min, t.max)),
        Some((1, 8, "", 10.0, 20.0))
    );
    let decimal = find_number_token("Adds 1.5 to 3.25 Fire Damage", 5);
    assert_eq!(decimal.as_ref().map(|t| (t.min, t.max)), Some((1.5, 1.5)));
}

#[test]
fn swaps_inverse_mods_for_poe1_and_poe2() {
    assert_eq!(
        super::poe1::test_swap_inverse("10% reduced Attribute Requirements"),
        (
            "-10% increased Attribute Requirements".to_owned(),
            Some("reduced")
        )
    );
    assert_eq!(
        super::poe1::test_swap_inverse("Debuffs on you expire 20% faster"),
        ("Debuffs on you expire 20% faster".to_owned(), None)
    );
    assert_eq!(
        super::poe1::test_swap_inverse("Poison expires 20% faster"),
        ("Poison expires -20% slower".to_owned(), Some("faster"))
    );
    assert_eq!(
        super::poe2::test_swap_inverse("(10-20)% reduced Attribute Requirements"),
        "(10-20)% increased Attribute Requirements".to_owned()
    );
    assert_eq!(
        strip_mod_text("+#% (Local) to (10-20) Life"),
        "% Local to  Life"
    );
}

#[test]
fn extracts_poe2_stat_hashes_from_trade_ids() {
    assert_eq!(
        super::poe2::extract_stat_hashes("explicit.stat_3299347043"),
        vec![3_299_347_043]
    );
    assert_eq!(
        super::poe2::extract_stat_hashes("enchant.stat_2954116742|12345"),
        vec![2_954_116_742, 12345]
    );
}

#[test]
fn compares_json_numbers_by_value() {
    let a = json!({"ranges": {"Ring": [1, 1.500_000_000_000_1]}, "name": "ok"});
    let b = json!({"ranges": {"Ring": [1.0, 1.5]}, "name": "ok"});
    assert!(json_values_equal(&a, &b));
    assert!(compare_json_values(&a, &b).equal);

    let c = json!({"ranges": {"Ring": [1, 2]}, "name": "ok"});
    let report = compare_json_values(&a, &c);
    assert!(!report.equal);
    assert_eq!(report.diff_count, 1);
    assert_eq!(report.sample_diffs[0].path, "/ranges/Ring/1");
}

#[test]
fn extracts_pseudo_stats_from_categories() -> Result<(), String> {
    let cats = vec![
        TradeSiteCategory {
            id: "explicit".to_owned(),
            entries: vec![stat("explicit.stat_1", "+# Life")],
        },
        TradeSiteCategory {
            id: "pseudo".to_owned(),
            entries: vec![stat("pseudo.pseudo_total_life", "+# total maximum Life")],
        },
    ];
    let pseudo = super::extract_pseudo_stats(&cats)?;
    assert_eq!(pseudo.len(), 1);
    assert_eq!(pseudo[0].id, "pseudo.pseudo_total_life");
    Ok(())
}
