//! UI tests for the gem level numbers table at 1440 px and 1000 px.

use gpui::{TestAppContext, px, size};
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_fixtures::{complete_game_data, desktop_tree};
use serde_json::json;

use super::{AppTest, click, settle};
use crate::tabs::test_support::open_shell;

fn skill_level(level: u32, req: u32, mana: f64) -> serde_json::Value {
    json!({
        "level": level,
        "level_requirement": req,
        "cost": {"Mana": mana},
        "reservation": {},
        "stat_interpolation": []
    })
}

fn spark_skill() -> serde_json::Value {
    json!({
        "id": "SparkPlayer",
        "name": "Spark",
        "is_support": false,
        "color": "blue",
        "skill_types": ["Spell"],
        "levels": [skill_level(1, 0, 5.0), skill_level(2, 3, 7.0), skill_level(3, 6, 9.0)],
        "stat_sets": [
            {
                "label": "Base",
                "stat_description_scope": "spark",
                "base_flags": [],
                "stat_keys": ["min_dmg", "max_dmg", "projectiles"],
                "constant_stats": [],
                "levels": [
                    {"level": 1, "values": [1.0, 10.0, 4.0], "stat_interpolation": [1, 1, 1]},
                    {"level": 2, "values": [2.0, 20.0, 5.0], "stat_interpolation": [1, 1, 1]},
                    {"level": 3, "values": [3.0, 30.0, 6.0], "stat_interpolation": [1, 1, 1]}
                ],
                "stat_map": {}
            },
            {
                "label": "Cold-Infused",
                "stat_description_scope": "spark",
                "base_flags": [],
                "stat_keys": ["min_dmg", "max_dmg", "projectiles"],
                "constant_stats": [],
                "levels": [
                    {"level": 1, "values": [7.0, 11.0, 12.0], "stat_interpolation": [1, 1, 1]},
                    {"level": 2, "values": [12.0, 18.0, 13.0], "stat_interpolation": [1, 1, 1]},
                    {"level": 3, "values": [18.0, 26.0, 14.0], "stat_interpolation": [1, 1, 1]}
                ],
                "stat_map": {}
            }
        ]
    })
}

fn wolf_pack_skill() -> serde_json::Value {
    json!({
        "id": "WolfPackPlayer",
        "name": "Wolf Pack",
        "minion_list": ["Wolf"],
        "is_support": false,
        "color": "green",
        "skill_types": ["Minion"],
        "levels": [skill_level(1, 0, 10.0), skill_level(2, 3, 12.0)],
        "stat_sets": [{
            "label": "Minion Info",
            "stat_description_scope": "spark",
            "base_flags": [],
            "stat_keys": ["projectiles"],
            "constant_stats": [],
            "levels": [
                {"level": 1, "values": [3.0], "stat_interpolation": [1]},
                {"level": 2, "values": [4.0], "stat_interpolation": [1]}
            ],
            "stat_map": {}
        }]
    })
}

fn gem_data() -> Result<GameDataBundle, serde_json::Error> {
    serde_json::from_value(complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "costs": [{"resource": "Mana", "text": "{0} Mana", "divisor": 1.0}],
        "skills": [spark_skill(), wolf_pack_skill()],
        "minions": {"Wolf": {"name": "Wolf", "life": 1.0, "damage": 1.0, "attack_time": 1.0,
            "damage_spread": 0.2, "fire_resist": 0.0, "cold_resist": 0.0, "lightning_resist": 0.0,
            "chaos_resist": 0.0, "base_damage_ignores_attack_speed": false, "hostile": false,
            "monster_tags": [], "skill_list": ["SparkPlayer"], "spectre_reservation": 0,
            "companion": {"reservation": 0, "fire_resist": 0, "cold_resist": 0,
                "lightning_resist": 0, "chaos_resist": 0}}},
        "gems": [
            {
                "id": "Gems/Spark", "name": "Spark", "game_id": "Gems/Spark",
                "granted_effect_id": "SparkPlayer", "additional_granted_effect_ids": [],
                "tags": ["spell"], "tag_string": "Spell",
                "req_str": 0, "req_dex": 0, "req_int": 100, "natural_max_level": 3,
                "is_support": false
            },
            {
                "id": "Gems/WolfPack", "name": "Wolf Pack", "game_id": "Gems/WolfPack",
                "granted_effect_id": "WolfPackPlayer", "additional_granted_effect_ids": [],
                "tags": ["minion"], "tag_string": "Minion",
                "req_str": 0, "req_dex": 100, "req_int": 0, "natural_max_level": 2,
                "is_support": false
            }
        ],
        "stat_descriptions": {
            "value_names": {},
            "scopes": {
                "spark": {
                    "parent": null,
                    "stat_index": {"min_dmg": 0, "max_dmg": 0, "projectiles": 1},
                    "descriptions": [
                        {
                            "stats": ["min_dmg", "max_dmg"],
                            "variants": [{
                                "limits": [[1, null], [1, null]],
                                "text": "Deals {0} to {1} Lightning Damage",
                                "transforms": [],
                                "gem_quality": false
                            }]
                        },
                        {
                            "stats": ["projectiles"],
                            "variants": [{
                                "limits": [[1, null]],
                                "text": "Fires {0} Projectiles",
                                "transforms": [],
                                "gem_quality": false
                            }]
                        }
                    ]
                }
            }
        }
    })))
}

pub(super) fn open_gem_app<'a>(
    label: &str,
    cx: &'a mut TestAppContext,
) -> Result<AppTest<'a>, Box<dyn std::error::Error>> {
    let fixture = pob_fixtures::DesktopFixture::new(label)?;
    let tree = desktop_tree(Game::Poe2)?;
    let dir = fixture.write_game_data_with_tree("data", &tree, &gem_data()?)?;
    let (app, session, cx) = open_shell(&fixture, dir, cx);
    cx.simulate_resize(size(px(1440.), px(900.)));
    session.update(cx, |session, cx| session.new_build(Game::Poe2, cx));
    settle(cx);
    Ok(AppTest {
        fixture,
        app,
        session,
        cx,
    })
}

#[gpui::test]
fn wide_and_narrow_gem_level_tables_fit_at_1440_and_1000_px(cx: &mut TestAppContext) {
    let test = open_gem_app("database_gem_levels", cx);
    assert!(test.is_ok(), "open app: {:?}", test.err());
    let Ok(AppTest {
        fixture: _fixture,
        app: _app,
        session: _session,
        cx,
    }) = test
    else {
        return;
    };
    click(cx, "rail-item-database");
    click(cx, "database-all-Gems");

    // Spark (row 0) has two stat sets (wide table), so it drops below the card at 1440 px.
    let card = cx.debug_bounds("database-card");
    let table = cx.debug_bounds("database-level-table-0");
    assert!(
        card.zip(table)
            .is_some_and(|(card, table)| card.bottom() < table.top()),
        "wide table should render below the card at 1440 px"
    );

    // The first group has the level, the required level, and the cost.
    let group = cx.debug_bounds("database-level-group-1");
    let column = cx.debug_bounds("database-level-column-3");
    assert!(
        group
            .zip(column)
            .is_some_and(|(group, column)| (group.left() - column.left()).abs() < px(1.)),
        "the heading of a stat set should start at its first column"
    );

    // At 1000 px, the horizontal scroll viewport stays inside the window width.
    cx.simulate_resize(size(px(1000.), px(900.)));
    settle(cx);
    let narrow_view = cx.debug_bounds("database-level-table-0");
    assert!(
        narrow_view.is_some_and(|bounds| bounds.right() <= px(1000.)),
        "wide table should scroll inside the 1000 px window"
    );

    // At 1440 px, Wolf Pack (row 1) has a narrow table that fits beside the card.
    cx.simulate_resize(size(px(1440.), px(900.)));
    settle(cx);
    click(cx, "database-row-1");
    let card = cx.debug_bounds("database-card");
    let table = cx.debug_bounds("database-level-table-0");
    assert!(
        card.zip(table)
            .is_some_and(|(card, table)| card.right() < table.left()),
        "narrow table should sit beside the card at 1440 px"
    );
}
