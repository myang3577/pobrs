use pob_app::{
    GemLineStyle, GemRankEntry, GemRankStat, GemRankingResult, GemTextColor, GemTextSpan,
    GemTooltip, GemTooltipLine,
};

#[test]
fn gem_ranking_serializes_the_slot_and_stat() -> Result<(), serde_json::Error> {
    let result = GemRankingResult {
        group_index: 0,
        gem_index: 1,
        stat: GemRankStat::CombinedDps,
        entries: vec![GemRankEntry {
            gem_id: "Gems/Controlled".to_owned(),
            name: "Controlled".to_owned(),
            is_support: true,
            delta: Some(50.0),
        }],
    };
    let json = serde_json::to_value(&result)?;
    assert_eq!(json["group_index"], 0);
    assert_eq!(json["gem_index"], 1);
    assert_eq!(json["stat"], "combined_dps");
    let first = &json["entries"][0];
    assert_eq!(first["gem_id"], "Gems/Controlled");
    assert_eq!(first["is_support"], true);
    assert_eq!(first["delta"], 50.0);
    Ok(())
}

#[test]
fn gem_tooltip_serializes_line_style_and_text_color() -> Result<(), serde_json::Error> {
    let tooltip = GemTooltip {
        name: "Fireball".to_owned(),
        gem_id: Some("Gems/Fireball".to_owned()),
        skill_id: "Fireball".to_owned(),
        color: "int".to_owned(),
        lines: vec![GemTooltipLine {
            style: GemLineStyle::Title,
            spans: vec![GemTextSpan {
                color: GemTextColor::Gem,
                text: "Fireball".to_owned(),
            }],
        }],
        quality_lines: Vec::new(),
    };
    let json = serde_json::to_value(&tooltip)?;
    assert_eq!(json["lines"][0]["style"], "title");
    assert_eq!(json["lines"][0]["spans"][0]["color"], "gem");
    assert_eq!(json["lines"][0]["spans"][0]["text"], "Fireball");
    assert!(json["quality_lines"].is_array());
    Ok(())
}
