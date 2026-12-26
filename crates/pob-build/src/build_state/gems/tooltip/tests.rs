//! Tests for the lines of the gem tooltips of `PoE` 1 and `PoE` 2 gems.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::edits_tests::spell_skill;
use super::{GemLineStyle, GemTextColor, GemTooltipLine};
use crate::build_state::gems::GemPick;
use crate::tests::game_data;
use crate::{BuildError, BuildState};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) const SCOPE: &str = "skill_stat_descriptions";

pub(super) fn gem(name: &str, skill_id: &str, tags: &str, is_support: bool) -> Value {
    json!({
        "additional_granted_effect_ids": [],
        "id": format!("Gems/{name}"), "name": name, "granted_effect_id": skill_id,
        "tags": tags.to_lowercase().split(", ").collect::<Vec<_>>(), "tag_string": tags,
        "req_str": 0, "req_dex": 0, "req_int": 100, "natural_max_level": 20,
        "is_support": is_support,
    })
}

/// A spell skill with a level 20 row that needs character level 70 and has `row` fields.
pub(super) fn skill(id: &str, row: &Value) -> Value {
    let mut skill = spell_skill(id, 10.0, &[], &json!([]));
    skill["color"] = json!("blue");
    let mut level = skill["levels"][0].clone();
    level["level"] = json!(20);
    level["level_requirement"] = json!(70);
    for (key, value) in row.as_object().into_iter().flatten() {
        level[key] = value.clone();
    }
    skill["levels"] = json!([skill["levels"][0].clone(), level]);
    let set = &mut skill["stat_sets"][0];
    set["stat_description_scope"] = json!(SCOPE);
    let mut set_row = set["levels"][0].clone();
    set_row["level"] = json!(20);
    set_row["values"] = json!([30.0, 40.0]);
    set["levels"] = json!([set["levels"][0].clone(), set_row]);
    skill["quality_stats"] =
        json!([{"stat_set_indexes": [], "stat": "base_cast_speed_+%", "per_quality": 0.5}]);
    skill
}

fn support(id: &str, row: &Value) -> Value {
    let mut support = skill(id, row);
    support["is_support"] = json!(true);
    support["skill_types"] = json!([]);
    support
}

/// The descriptions of the fire damage and the cast speed stats.
pub(super) fn stat_descriptions() -> Value {
    let any = json!([null, null]);
    json!({"value_names": {}, "scopes": {SCOPE: {"parent": null,
        "stat_index": {"spell_minimum_base_fire_damage": 0, "spell_maximum_base_fire_damage": 0,
            "base_cast_speed_+%": 1},
        "descriptions": [
            {"stats": ["spell_minimum_base_fire_damage", "spell_maximum_base_fire_damage"],
                "variants": [{"limits": [any, any], "text": "Deals {0} to {1} Fire Damage",
                    "transforms": [], "gem_quality": false}]},
            {"stats": ["base_cast_speed_+%"], "variants": [{"limits": [[1, null]],
                "text": "{0}% increased Cast Speed", "transforms": [], "gem_quality": false}]}]}}})
}

fn state(
    game: Game,
    gems: &[Value],
    skills: &[Value],
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut data = game_data(game)?;
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": game, "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
        "stat_descriptions": stat_descriptions(),
    })))?;
    let mut state = BuildState::new();
    state.load_game_data(data);
    Ok(state)
}

fn poe1_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut vaal = gem("Vaal Fireball", "VaalFireball", "Spell, Vaal", false);
    vaal["secondary_granted_effect_id"] = json!("Fireball");
    let mut cleave = skill(
        "Cleave",
        &json!({"attack_speed_multiplier": -10.0, "base_multiplier": 1.5, "cost": {"Mana": 6.0}}),
    );
    cleave["skill_types"] = json!(["Attack"]);
    cleave["description"] = json!("Swings in an arc.");
    cleave["flavour_text"] = json!(["A first line.", "A second line."]);
    cleave["legacy"] = json!(true);
    state(
        Game::Poe1,
        &[
            vaal,
            gem("Cleave", "Cleave", "Attack", false),
            gem("Added Fire Damage Support", "AddedFire", "Support", true),
        ],
        &[
            skill(
                "VaalFireball",
                &json!({"cost": {"Soul": 30.0}, "vaal_stored_uses": 1,
                "soul_prevention_duration": 5.0}),
            ),
            skill(
                "Fireball",
                &json!({"cost": {"ManaPerMinute": 120.0},
                "reservation": {"manaReservationPercent": 25.0}}),
            ),
            cleave,
            support(
                "AddedFire",
                &json!({"mana_multiplier": 20.0, "cooldown": 0.5,
                "stored_uses": 2}),
            ),
        ],
    )
}

/// The lines as text: `# ` before a title, `_` around italic text, `---` for a separator.
pub(super) fn texts(lines: &[GemTooltipLine]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            let text: String = line.spans.iter().map(|span| span.text.as_str()).collect();
            match line.style {
                GemLineStyle::Title => format!("# {text}"),
                GemLineStyle::Italic => format!("_{text}_"),
                GemLineStyle::Separator => "---".to_owned(),
                GemLineStyle::Body => text,
            }
        })
        .collect()
}

pub(super) fn color_of(lines: &[GemTooltipLine], text: &str) -> Option<GemTextColor> {
    let line = lines
        .iter()
        .find(|line| line.spans.first().is_some_and(|s| s.text == text))?;
    line.spans.first().map(|span| span.color)
}

#[test]
fn poe1_vaal_gem_follows_the_upstream_order() -> TestResult {
    let state = poe1_state()?;
    let tooltip = state.gem_tooltip(Game::Poe1, &GemPick::named("Vaal Fireball"), 20, 10)?;
    assert_eq!(tooltip.gem_id.as_deref(), Some("Gems/Vaal Fireball"));
    assert_eq!(
        (tooltip.color.as_str(), tooltip.skill_id.as_str()),
        ("int", "VaalFireball")
    );
    // `round((20 + 67 * 3) * 0.7) = 155` (`calcLib.getGemStatRequirement`).
    let unsupported = "5% increased Cast Speed (Not supported in PoB yet)";
    let expected = [
        "# VaalFireball",
        "---",
        "Spell, Vaal",
        "Level: 20 (Max)",
        "Cost: 30 Souls Per Use",
        "Can Store 1 Use (30 Souls)",
        "Soul Gain Prevention: 5 sec",
        "Cast Time: 1.00 sec",
        "Critical Strike Chance: 0.00%",
        "Effectiveness of Added Damage: 100%",
        "Quality: +10%",
        "---",
        "Requires Level 70, 155 Int",
        "---",
        "Deals 30 to 40 Fire Damage",
        unsupported,
        "---",
        "# Fireball",
        "---",
        "Reservation: 25% Mana",
        "Cost: 2 Mana per second",
        "Cast Time: 1.00 sec",
        "Critical Strike Chance: 0.00%",
        "Effectiveness of Added Damage: 100%",
        "---",
        "Deals 30 to 40 Fire Damage",
        unsupported,
    ];
    assert_eq!(texts(&tooltip.lines), expected);
    let lines = &tooltip.lines;
    assert_eq!(
        color_of(lines, "Deals 30 to 40 Fire Damage"),
        Some(GemTextColor::Magic)
    );
    assert_eq!(
        color_of(lines, "5% increased Cast Speed"),
        Some(GemTextColor::Unsupported)
    );
    Ok(())
}

#[test]
fn poe1_attack_shows_legacy_description_and_flavor_text() -> TestResult {
    let state = poe1_state()?;
    let tooltip = state.gem_tooltip(Game::Poe1, &GemPick::named("Cleave"), 20, 0)?;
    let expected = [
        "# Cleave",
        "---",
        "# Legacy Gem",
        "Gem only exists in Standard League",
        "---",
        "Attack",
        "Level: 20 (Max)",
        "Cost: 6 Mana",
        "Attack Speed: 90% of base",
        "Attack Damage: 150% of base",
        "Critical Strike Chance: 0.00%",
        "Effectiveness of Added Damage: 100%",
        "---",
        "Requires Level 70, 155 Int",
        "---",
        "Swings in an arc.",
        "---",
        "Deals 30 to 40 Fire Damage",
        "---",
        "_A first line._",
        "_A second line._",
    ];
    assert_eq!(texts(&tooltip.lines), expected);
    Ok(())
}

#[test]
fn poe1_support_shows_its_multiplier_and_cooldown_uses() -> TestResult {
    let state = poe1_state()?;
    let pick = GemPick {
        name: "",
        gem_id: None,
        skill_id: Some("AddedFire"),
    };
    let tooltip = state.gem_tooltip(Game::Poe1, &pick, 19, 0)?;
    let lines = texts(&tooltip.lines);
    // Upstream reads the level 19 row, which the support does not have.
    assert_eq!(lines[..4], ["# AddedFire", "---", "Support", "Level: 19"]);
    let tooltip = state.gem_tooltip(Game::Poe1, &pick, 20, 0)?;
    let lines = texts(&tooltip.lines);
    assert_eq!(
        lines[3..7],
        [
            "Level: 20 (Max)",
            "Cost & Reservation Multiplier: 120%",
            "Cooldown Time: 0.50 sec (2 uses)",
            "---"
        ]
    );
    // Support gems use the 0.5 support factor: `round(221 * 0.5) = 111`.
    assert_eq!(lines[7], "Requires Level 70, 111 Int");
    Ok(())
}

#[test]
fn poe1_quality_tooltip_describes_each_skill_at_twenty_quality() -> TestResult {
    let state = poe1_state()?;
    let tooltip = state.gem_tooltip(Game::Poe1, &GemPick::named("Vaal Fireball"), 1, 0)?;
    let unsupported = "10% increased Cast Speed (Not supported in PoB yet)";
    assert_eq!(
        texts(&tooltip.quality_lines),
        [
            "# VaalFireball",
            "At +20% Quality:",
            unsupported,
            "---",
            "# Fireball",
            "At +20% Quality:",
            unsupported
        ]
    );
    Ok(())
}

fn poe2_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut herald = skill(
        "Herald",
        &json!({"reservation": {"spiritReservationFlat": 30.0},
        "crit_chance": 5.0}),
    );
    herald["stat_sets"][0]["label"] = json!("Herald");
    herald["stat_sets"][0]["levels"][1]["base_multiplier"] = json!(1.25);
    let mut second_set = herald["stat_sets"][0].clone();
    second_set["label"] = json!("Explosion");
    herald["stat_sets"] = json!([herald["stat_sets"][0].clone(), second_set]);
    herald["description"] = json!("Explodes enemies.");
    let mut herald_gem = gem("Herald", "Herald", "Buff, Persistent", false);
    for (key, value) in [
        ("gem_type", json!("Buff")),
        ("tier", json!(5)),
        ("weapon_requirements", json!("Bow")),
        ("gem_family", json!("Heralds")),
    ] {
        herald_gem[key] = value;
    }
    let mut spirit = gem("Spirit Support", "SpiritSupport", "Support", true);
    spirit["gem_type"] = json!("Support");
    state(
        Game::Poe2,
        &[herald_gem, spirit],
        &[
            herald,
            support(
                "SpiritSupport",
                &json!({"mana_multiplier": 20.0,
            "reservation": {"spiritReservationFlat": 10.0, "reservationMultiplier": 50.0}}),
            ),
        ],
    )
}

#[test]
fn poe2_gem_shows_type_category_tier_weapons_and_stat_sets() -> TestResult {
    let state = poe2_state()?;
    let tooltip = state.gem_tooltip(Game::Poe2, &GemPick::named("Herald"), 20, 0)?;
    // `round((5 + 67 * 1.7) * 1) + 4 = 123` (`PoE` 2 `calcLib.getGemStatRequirement`).
    let unsupported = "Deals 30 to 40 Fire Damage (Not supported in PoB yet)";
    let expected = [
        "# Herald",
        "Buff",
        "---",
        "Buff, Persistent",
        "Category: Heralds",
        "Tier: 5",
        "Level: 20 (Max)",
        "Reservation: 30 Spirit",
        "Cast Time: 1.00 sec",
        "Critical Hit Chance: 5.00%",
        "Requires: Level 70, 123 Int",
        "Requires: Bow",
        "---",
        "_Explodes enemies._",
        "Attack Damage: 125%",
        "---",
        unsupported,
        "---",
        "# Explosion",
        "---",
        "Attack Damage: 125%",
        "---",
        unsupported,
    ];
    assert_eq!(texts(&tooltip.lines), expected);
    let description = tooltip
        .lines
        .iter()
        .find(|line| line.style == GemLineStyle::Italic);
    let color = description
        .and_then(|line| line.spans.first())
        .map(|span| span.color);
    assert_eq!(color, Some(GemTextColor::Description));
    Ok(())
}

#[test]
fn poe2_support_shows_separate_multipliers_and_its_spirit() -> TestResult {
    let state = poe2_state()?;
    let tooltip = state.gem_tooltip(Game::Poe2, &GemPick::named("Spirit Support"), 20, 0)?;
    let lines = texts(&tooltip.lines);
    assert_eq!(
        lines[..6],
        [
            "# Spirit Support",
            "Support",
            "---",
            "Support",
            "Reservation Multiplier: 150%",
            "Additional Reservation: 10 Spirit"
        ]
    );
    // `PoE` 2 supports have no attribute requirement.
    assert!(
        lines.contains(&"Requires: Level 70".to_owned()),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn skill_without_a_gem_and_lookup_errors() -> TestResult {
    let state = poe1_state()?;
    assert!(matches!(
        state.gem_tooltip(Game::Poe1, &GemPick::named("Unknown"), 20, 0),
        Err(BuildError::NotFound(_))
    ));
    // No gem grants `Fireball` as its main skill, so the tooltip shows the skill alone.
    let pick = GemPick {
        name: "Item Fireball",
        gem_id: None,
        skill_id: Some("Fireball"),
    };
    let tooltip = state.gem_tooltip(Game::Poe1, &pick, 20, 0)?;
    assert_eq!((tooltip.gem_id, tooltip.color.as_str()), (None, "none"));
    assert_eq!(
        texts(&tooltip.lines)[..3],
        ["# Fireball", "---", "Level: 20"]
    );
    assert!(matches!(
        state.gem_tooltip(Game::Poe2, &pick, 20, 0),
        Err(BuildError::GameDataNotLoaded(Game::Poe2))
    ));
    Ok(())
}

#[test]
fn poe2_support_shows_the_level_of_its_uncut_gem() -> TestResult {
    let cut = |name: &str, tier: u32, is_lineage: bool| {
        let mut gem = gem(name, name, "Support", true);
        gem["tier"] = json!(tier);
        gem["is_lineage"] = json!(is_lineage);
        gem
    };
    let gems = [
        cut("Cut", 3, false),
        cut("Uncuttable", 0, false),
        cut("Lineage", 3, true),
    ];
    let skills = ["Cut", "Uncuttable", "Lineage"].map(|id| support(id, &json!({})));
    let state = state(Game::Poe2, &gems, &skills)?;
    for (name, level) in [("Cut", Some(3)), ("Uncuttable", None), ("Lineage", None)] {
        let options = state.list_gems(Game::Poe2);
        let option = options.iter().find(|gem| gem.name == name);
        assert_eq!(option.map(|gem| gem.uncut_support_level), Some(level));
        let tooltip = state.gem_tooltip(Game::Poe2, &GemPick::named(name), 1, 0)?;
        let lines = texts(&tooltip.lines);
        let line = lines.iter().find(|line| line.starts_with("Uncut"));
        let expected = level.map(|level| format!("Uncut Support Gem: Level {level}"));
        assert_eq!(line, expected.as_ref(), "{lines:?}");
        assert!(!lines.iter().any(|line| line.starts_with("Tier")));
    }
    Ok(())
}
