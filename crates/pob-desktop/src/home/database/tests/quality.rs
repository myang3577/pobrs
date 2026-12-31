//! Tests for the quality effects of a gem and for the list of the additional effects.

use gpui::{Focusable, TestAppContext, point, px};
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_fixtures::{complete_game_data, level_one_spell_skill};
use pob_session::database::{
    DatabaseCategory, DetailSection, EffectGroup, EntryEffect, EntryId, EntryLink, SectionBody,
};
use serde_json::json;

use super::super::details::MAX_OPEN_LINKS;
use super::{click, open_page};
use crate::widgets::keywords::test_support::{bounds, hold_alt, hover_with_alt, release_alt};

/// Game data with a blue gem that has an additional quality effect.
pub(super) fn poe2_data() -> Result<GameDataBundle, serde_json::Error> {
    let mut spark = level_one_spell_skill("Spark", false, &json!([]), &json!([]), &json!({}));
    spark["color"] = json!("blue");
    spark["stat_sets"][0]["stat_description_scope"] = json!("spark");
    spark["alt_quality_stats"] =
        json!([{"stat": "projectiles", "per_quality": 0.15, "stat_set_indexes": []}]);
    serde_json::from_value(complete_game_data(json!({
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [],
            "nodes": [{"id": 1, "index": 0, "size": 0}]},
        "game": "poe2", "upstream_commit": "test", "skills": [spark],
        "gems": [{"additional_granted_effect_ids": [], "id": "Gems/Spark", "name": "Spark",
            "granted_effect_id": "Spark", "tags": ["spell"], "tag_string": "Spell",
            "req_str": 0, "req_dex": 0, "req_int": 100, "natural_max_level": 20,
            "is_support": false}],
        "stat_descriptions": {"value_names": {}, "scopes": {"spark": {"parent": null,
            "stat_index": {"projectiles": 0},
            "descriptions": [{"stats": ["projectiles"], "variants": [{"limits": [[1, null]],
                "text": "{0}% chance to Ignite", "transforms": [], "gem_quality": false}]}]}}},
    })))
}

#[gpui::test]
fn the_list_of_quality_effects_opens_a_gem_and_the_gem_opens_the_passive(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_quality", cx) else {
        return;
    };
    test.switch_game(Game::Poe2);
    click(test.cx, "rail-item-database");
    click(test.cx, "database-all-Passives");
    let gem = "database-listed-0-0";
    assert!(
        test.cx.debug_bounds(gem).is_none(),
        "the first passive has no list"
    );
    click(test.cx, "database-row-1");
    let passive = test.selected();
    assert!(test.cx.debug_bounds(gem).is_some());

    let title = "database-effects-0";
    click(test.cx, title);
    assert!(test.cx.debug_bounds(gem).is_none(), "the group is closed");
    click(test.cx, title);
    click(test.cx, gem);
    assert_eq!(
        test.selected(),
        Some((DatabaseCategory::Gems, "Gems/Spark".to_owned()))
    );
    click(test.cx, "database-quality-passive");
    assert_eq!(test.selected(), passive);
}

#[gpui::test]
fn a_keyword_in_the_list_opens_its_popup_while_the_search_has_the_focus(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_effect_keywords", cx) else {
        return;
    };
    test.switch_game(Game::Poe2);
    click(test.cx, "rail-item-database");
    click(test.cx, "database-all-Passives");
    click(test.cx, "database-row-1");
    let search = test.page.read_with(test.cx, Focusable::focus_handle);
    test.cx.update(|window, cx| window.focus(&search, cx));

    hold_alt(test.cx);
    let row = bounds("database-listed-0-0", test.cx);
    let popup = "keyword-popup-0";
    let mut at = point(row.left(), row.center().y);
    while at.x < row.right() && test.cx.debug_bounds(popup).is_none() {
        at.x += px(8.);
        hover_with_alt(at, test.cx);
    }
    assert!(test.cx.debug_bounds(popup).is_some());
    release_alt(test.cx);
    assert!(test.cx.debug_bounds(popup).is_none());
}

#[gpui::test]
fn a_long_list_of_quality_effects_starts_with_its_last_groups_closed(cx: &mut TestAppContext) {
    let Some(test) = open_page("database_effect_groups", cx) else {
        return;
    };
    let effect = EntryEffect {
        entry: EntryLink {
            id: EntryId {
                category: DatabaseCategory::Gems,
                key: "Gems/Spark".to_owned(),
            },
            name: "Spark".to_owned(),
        },
        effects: Vec::new(),
    };
    let group = |count| EffectGroup {
        title: String::new(),
        rows: vec![effect.clone(); count],
    };
    let sections = [DetailSection {
        title: String::new(),
        body: SectionBody::Effects {
            note: None,
            groups: vec![group(MAX_OPEN_LINKS), group(1), group(1)],
        },
    }];
    let mut closed: Vec<usize> = test.page.read_with(test.cx, |page, _| {
        page.effect_list(&sections).closed.into_iter().collect()
    });
    closed.sort_unstable();
    assert_eq!(closed, [1, 2]);
}
