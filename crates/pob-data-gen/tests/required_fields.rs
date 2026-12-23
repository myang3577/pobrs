//! Every field that the exporters always write is required: a bundle without it does not load.

use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn game_data() -> Value {
    let level = json!({"level": 1, "level_requirement": 1, "stat_interpolation": [], "cost": {},
        "reservation": {}, "vaal_stored_uses": null, "soul_prevention_duration": null,
        "pvp_damage_multiplier": null});
    let stat_set = json!({"base_flags": [], "stat_keys": [], "constant_stats": [], "stat_map": {},
        "levels": [{"level": 1, "stat_interpolation": [], "values": []}]});
    let mut data = json!({
        "game": "poe1", "upstream_commit": "test",
        "bases": [{"name": "Ring", "item_type": "Ring", "tags": [], "implicit_mod_types": [],
            "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false}],
        "gems": [{"id": "gem", "game_id": "gem", "name": "Gem", "granted_effect_id": "skill", "tags": [],
            "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed", "req_str": 0, "req_dex": 0, "req_int": 0,
            "natural_max_level": 20, "is_support": false, "is_lineage": false, "tag_string": ""}],
        "skills": [{"id": "skill", "name": "Skill", "color": null, "is_support": false, "skill_types": [],
            "flavour_text": [], "legacy": false, "hidden": false,
            "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
            "levels": [level], "stat_sets": [stat_set], "alt_quality_stats": [],
            "gem_families": [], "minion_uses": [], "minion_item_source": "player",
            "add_flags": [], "weapon_types": [], "minion_skill_types": [],
            "ignore_minion_types": false, "cannot_be_supported": false, "side_bar": "show",
            "parts": [{"name": "Part", "flags": {}}],
            "add_minion_list": [], "supported_actor": "any", "supported_skills": "any", "origin": "gem",
            "quality_stats": [{"stat": "s", "per_quality": 1, "stat_set_indexes": []}]}],
        "skill_types": ["Attack", "Spell"],
        "minions": {"minion": {"name": "Minion", "life": 1, "damage": 1, "attack_time": 1,
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
            "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false,
            "monster_tags": [], "skill_list": []}},
        "runes": [{"name": "Rune", "base_id": "Metadata/Items/SoulCores/Rune", "slots": [{"slot": "boots", "kind": "Rune", "lines": [],
            "bonded": [], "can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null}]}],
        "jewel_radii": [{"label": "Small", "size": "Small", "inner": 0.0, "outer": 840.0,
            "color": "#bb6600", "increased_percent": null}],
        "character_melee_skills": {"Bow": {"Any": ["MeleeBowPlayer"]}},
        "character_skill_display_mods": {"Shield": {"grants skill: parry": {"skill_id": "ParryPlayer", "off_hand_only": false}}},
        "uniques": [], "rares": [],
        "config_options": [],
        "boss_skills": {},
        "flavour_text": [{"id": "UniqueRing1", "name": "Ring", "text": ["A line."]}],
        "stat_descriptions": {"scopes": {}, "value_names": {}},
        "costs": [{"resource": "Mana", "text": "{0} Mana", "divisor": 1}],
        "item_affixes": [{"id": "affix", "affix_type": "prefix", "source": "explicit",
            "affix_name": "", "lines": [], "level": 1, "group": "", "mod_tags": [],
            "weight_keys": [], "weight_vals": []}],
        "mod_scalability": {},
        "unique_valid_bases": {"dread captain's cutlass": [["sword", "default"]]},
        "crucible": {"mods": [{"id": "mod", "tier": 1, "locations": [1], "lines": [], "tags": [],
            "weights": []}], "caster_uniques": [], "minion_uniques": []},
        "cluster_jewels": [{"base_name": "Small Cluster Jewel", "size": "Small", "min_nodes": 2,
            "max_nodes": 3, "max_notables": 1, "max_sockets": 0,
            "skills": [{"id": "id", "name": "Name", "tag": "tag", "stats": [], "enchant": []}]}],
        "tattoos": [{"name": "Tattoo", "icon": "icon.png", "active_effect_image": "bg.png",
            "stats": [], "target_type": "Keystone", "target_value": "", "min_connected": 0,
            "legacy": false, "override_type": "KeystoneTattoo"}],
        "legion": {"nodes": [{"id": "node", "name": "Node", "stat_lines": [], "sorted_stats": [],
            "stats": []}], "additions": [], "abyss_notable_names": {}},
        "timeless_index": {"size": 0, "size_notable": 0, "nodes": [], "local_to_global": []},
        "weapon_types": {"Bow": {"flag": "Bow", "one_hand": false, "melee": false, "label": null}},
        "item_types": {"Ring": {"class_names": ["Rings"], "can_be_corrupted": true,
            "can_have_influence": true}},
        "catalysts": [{"id": "JewelleryAttackQuality", "name": "Abrasive", "base_id": "abrasive",
            "quality_line": "Quality (Attack Modifiers)"}],
    });
    data["timeless_jewel_types"] = json!([{"id": "Vaal", "row": 1, "keystones": [
        {"conqueror_index": 1, "conqueror_version": 0, "passive": "vaal_keystone_1"}]}]);
    let layout = json!({"size_index": 0, "small_indices": [0, 4, 2], "notable_indices": [4],
        "socket_indices": [4], "total_indices": 6});
    if let (Value::Object(jewel), Value::Object(layout)) = (&mut data["cluster_jewels"][0], layout)
    {
        jewel.extend(layout);
    }
    data
}

fn tree() -> Value {
    json!({
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test", "classes": [],
        "groups": [{"id": 1, "x": 0, "y": 0, "orbits": [], "nodes": [],
            "background": {"image": "image", "is_half_image": false}}],
        "nodes": [{"id": 1, "name": "Node", "kind": "normal", "out_edges": [], "in_edges": [],
            "stats": [], "grant_passive_points": 0, "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false}],
        "mastery_effects": {},
    })
}

/// Checks that `load` fails without each of `fields` in the object at `pointer`.
fn assert_required(
    complete: &Value,
    load: impl Fn(Value) -> Result<(), serde_json::Error>,
    cases: &[(&str, &[&str])],
) -> TestResult {
    load(complete.clone())?;
    for (pointer, fields) in cases {
        for field in *fields {
            let mut partial = complete.clone();
            partial
                .pointer_mut(pointer)
                .and_then(Value::as_object_mut)
                .and_then(|object| object.remove(*field))
                .ok_or_else(|| format!("the fixture has no {pointer}/{field}"))?;
            let message = load(partial).err().map(|err| err.to_string());
            assert!(
                message.as_ref().is_some_and(|m| m.contains(*field)),
                "{pointer}/{field}: {message:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn gem_or_skill_without_an_exported_field_does_not_load() -> TestResult {
    assert_required(
        &game_data(),
        |json| serde_json::from_value::<GameDataBundle>(json).map(drop),
        &[
            (
                "/gems/0",
                &[
                    "game_id",
                    "additional_granted_effect_ids",
                    "granted_effect_display_order",
                    "listing",
                    "is_lineage",
                    "tag_string",
                ],
            ),
            (
                "/skills/0",
                &[
                    "quality_stats",
                    "alt_quality_stats",
                    "add_flags",
                    "weapon_types",
                    "minion_skill_types",
                    "ignore_minion_types",
                    "cannot_be_supported",
                    "parts",
                    "side_bar",
                    "gem_families",
                    "minion_uses",
                    "minion_item_source",
                    "add_minion_list",
                    "supported_actor",
                    "supported_skills",
                    "origin",
                    "flavour_text",
                    "legacy",
                    "hidden",
                ],
            ),
            (
                "/skills/0/levels/0",
                &[
                    "stat_interpolation",
                    "pvp_damage_multiplier",
                    "vaal_stored_uses",
                    "soul_prevention_duration",
                ],
            ),
            ("/skills/0/parts/0", &["name", "flags"]),
            ("/skills/0/quality_stats/0", &["stat_set_indexes"]),
            ("/skills/0/stat_sets/0", &["base_flags", "stat_map"]),
            ("/skills/0/stat_sets/0/levels/0", &["stat_interpolation"]),
        ],
    )
}

#[test]
fn game_data_without_an_exported_field_does_not_load() -> TestResult {
    assert_required(
        &game_data(),
        |json| serde_json::from_value::<GameDataBundle>(json).map(drop),
        &[
            (
                "",
                &[
                    "minions",
                    "uniques",
                    "rares",
                    "item_affixes",
                    "mod_scalability",
                    "legion",
                    "config_options",
                    "boss_skills",
                    "flavour_text",
                    "stat_descriptions",
                    "costs",
                    "crucible",
                    "unique_valid_bases",
                    "weapon_types",
                    "item_types",
                    "catalysts",
                ],
            ),
            ("/weapon_types/Bow", &["flag", "one_hand", "melee"]),
            (
                "/item_types/Ring",
                &["class_names", "can_be_corrupted", "can_have_influence"],
            ),
            ("/catalysts/0", &["id", "name", "base_id", "quality_line"]),
            ("/crucible", &["mods", "caster_uniques", "minion_uniques"]),
            ("/stat_descriptions", &["scopes", "value_names"]),
            ("/costs/0", &["resource", "text", "divisor"]),
            ("/flavour_text/0", &["id", "name", "text"]),
            (
                "/crucible/mods/0",
                &["tier", "locations", "lines", "tags", "weights"],
            ),
            ("/bases/0", &["implicit_mod_types"]),
            (
                "/minions/minion",
                &[
                    "fire_resist",
                    "cold_resist",
                    "lightning_resist",
                    "chaos_resist",
                    "damage_spread",
                    "base_damage_ignores_attack_speed",
                    "hostile",
                    "monster_tags",
                    "skill_list",
                ],
            ),
            (
                "/runes/0/slots/0",
                &[
                    "bonded",
                    "can_socket_in_unique_items",
                    "can_socket_in_jewellery",
                    "can_socket_in_chakra_slots",
                    "req_level",
                    "limit",
                    "limit_id",
                ],
            ),
            (
                "/item_affixes/0",
                &[
                    "affix_name",
                    "group",
                    "mod_tags",
                    "weight_keys",
                    "weight_vals",
                ],
            ),
            (
                "/tattoos/0",
                &[
                    "icon",
                    "active_effect_image",
                    "stats",
                    "target_type",
                    "target_value",
                    "min_connected",
                    "legacy",
                    "override_type",
                ],
            ),
            ("/legion", &["nodes", "additions", "abyss_notable_names"]),
            (
                "/timeless_index",
                &["size", "size_notable", "nodes", "local_to_global"],
            ),
        ],
    )
}

#[test]
fn game_data_without_timeless_jewel_types_does_not_load() -> TestResult {
    assert_required(
        &game_data(),
        |json| serde_json::from_value::<GameDataBundle>(json).map(drop),
        &[
            ("", &["timeless_jewel_types"]),
            ("/timeless_jewel_types/0", &["id", "row", "keystones"]),
            (
                "/timeless_jewel_types/0/keystones/0",
                &["conqueror_index", "conqueror_version", "passive"],
            ),
        ],
    )?;
    let mut empty = game_data();
    empty["timeless_jewel_types"] = json!([]);
    let err = serde_json::from_value::<GameDataBundle>(empty)
        .err()
        .map_or_default(|err| err.to_string());
    assert!(err.contains("no timeless_jewel_types"), "{err}");
    Ok(())
}

#[test]
fn game_data_without_an_exported_jewel_field_does_not_load() -> TestResult {
    assert_required(
        &game_data(),
        |json| serde_json::from_value::<GameDataBundle>(json).map(drop),
        &[
            ("", &["jewel_radii"]),
            (
                "/jewel_radii/0",
                &[
                    "label",
                    "size",
                    "inner",
                    "outer",
                    "color",
                    "increased_percent",
                ],
            ),
            (
                "/cluster_jewels/0",
                &[
                    "skills",
                    "size_index",
                    "small_indices",
                    "notable_indices",
                    "socket_indices",
                    "total_indices",
                ],
            ),
            ("/cluster_jewels/0/skills/0", &["stats", "enchant"]),
        ],
    )
}

#[test]
fn game_data_without_legion_passives_does_not_load() -> TestResult {
    for game in ["poe1", "poe2"] {
        let mut data = if game == "poe2" {
            poe2_game_data()
        } else {
            game_data()
        };
        data["minions"] = json!({});
        serde_json::from_value::<GameDataBundle>(data.clone())?;
        data["legion"]["nodes"] = json!([]);
        let err = serde_json::from_value::<GameDataBundle>(data).err();
        let err = err.map_or_default(|err| err.to_string());
        assert!(err.contains("no Legion passives"), "{game}: {err}");
    }
    Ok(())
}

#[test]
fn poe2_minion_without_specter_or_companion_stats_does_not_load() -> TestResult {
    let load = |data: &Value| serde_json::from_value::<GameDataBundle>(data.clone());
    let mut data = game_data();
    load(&data)?;
    data["game"] = json!("poe2");
    data["catalysts"] = poe2_catalysts();
    data["minions"]["minion"]["spectre_reservation"] = json!(50);
    let companion = json!({"fire_resist": 0, "cold_resist": 0, "lightning_resist": 0,
        "chaos_resist": 0, "reservation": 30});
    data["minions"]["minion"]["companion"] = companion;
    load(&data)?;
    for stat in ["spectre_reservation", "companion"] {
        let mut partial = data.clone();
        partial["minions"]["minion"][stat] = Value::Null;
        let message = load(&partial).err().map_or_default(|err| err.to_string());
        assert!(
            message.contains(&format!("minion minion has no {stat}")),
            "{message}"
        );
    }
    Ok(())
}

#[test]
fn tree_without_an_exported_field_does_not_load() -> TestResult {
    assert_required(
        &tree(),
        |json| serde_json::from_value::<PassiveTreeData>(json).map(drop),
        &[
            ("", &["mastery_effects"]),
            ("/groups/0/background", &["is_half_image"]),
            (
                "/nodes/0",
                &["mastery_effect_ids", "free_allocate", "unlock_nodes"],
            ),
        ],
    )
}

#[test]
fn support_without_its_added_minion_does_not_load() -> TestResult {
    let mut data = game_data();
    let minion = data["minions"]["minion"].take();
    data["minions"] = json!({"SummonedPhantasm": minion});
    data["skills"][0]["id"] = json!("SupportSummonPhantasm");
    data["skills"][0]["is_support"] = json!(true);
    data["skills"][0]["add_minion_list"] = json!(["SummonedPhantasm"]);
    data["gems"][0]["granted_effect_id"] = json!("SupportSummonPhantasm");
    data["gems"][0]["is_support"] = json!(true);
    serde_json::from_value::<GameDataBundle>(data.clone())?;

    data["minions"] = json!({});
    let message = serde_json::from_value::<GameDataBundle>(data)
        .err()
        .map_or_default(|err| err.to_string());
    assert_eq!(
        message,
        "skill SupportSummonPhantasm adds unknown minion SummonedPhantasm"
    );
    Ok(())
}

fn poe2_game_data() -> Value {
    let mut data = game_data();
    data["game"] = json!("poe2");
    data["minions"] = json!({});
    data["catalysts"] = poe2_catalysts();
    data
}

/// A `PoE` 2 catalyst, which has the tags and item classes that the `PoE` 1 catalysts do not have.
fn poe2_catalysts() -> Value {
    json!([{"id": "JewelleryQualityLife", "name": "Flesh", "base_id": "flesh",
        "jewel_base_id": "refined-flesh",
        "quality_line": "Quality (Life Modifiers)", "tags": ["life"],
        "item_classes": ["Amulets", "Jewels", "Rings"]}])
}

fn assert_poe2_table_required(field: &str, empty_value: Value) -> TestResult {
    let load = |data: &Value| serde_json::from_value::<GameDataBundle>(data.clone());
    let data = poe2_game_data();
    load(&data)?;

    let mut missing = data.clone();
    missing
        .as_object_mut()
        .ok_or("not an object")?
        .remove(field);
    let err = load(&missing).err().map_or_default(|err| err.to_string());
    assert!(err.contains(field), "{err}");

    let mut empty = data;
    empty[field] = empty_value;
    let err = load(&empty).err().map_or_default(|err| err.to_string());
    assert!(err.contains(field), "{err}");
    Ok(())
}

#[test]
fn a_bundle_without_jewel_radii_does_not_load() -> TestResult {
    assert_poe2_table_required("jewel_radii", json!([]))?;
    let mut poe1 = game_data();
    poe1["jewel_radii"] = json!([]);
    let err = serde_json::from_value::<GameDataBundle>(poe1)
        .err()
        .map_or_default(|err| err.to_string());
    assert!(err.contains("poe1 data has no jewel_radii"), "{err}");

    let mut inverted = poe2_game_data();
    inverted["jewel_radii"] = json!([{"label": "Bad", "size": "Bad", "inner": 900.0,
        "outer": 800.0, "color": "#bb6600", "increased_percent": null}]);
    let err = serde_json::from_value::<GameDataBundle>(inverted)
        .err()
        .map_or_default(|err| err.to_string());
    assert!(err.contains("jewel_radii[0]"), "{err}");

    let mut uncolored = poe2_game_data();
    uncolored["jewel_radii"] = json!([{"label": "Small", "size": "Small", "inner": 0.0,
        "outer": 840.0, "color": "^xBB6600", "increased_percent": null}]);
    let err = serde_json::from_value::<GameDataBundle>(uncolored)
        .err()
        .map_or_default(|err| err.to_string());
    assert!(err.contains("jewel_radii[0]"), "{err}");
    Ok(())
}

#[test]
fn a_weapon_type_with_a_flag_of_the_other_game_does_not_load() {
    let mut data = game_data();
    data["weapon_types"]["Bow"]["flag"] = json!("Warstaff");
    let err = serde_json::from_value::<GameDataBundle>(data)
        .err()
        .map_or_default(|err| err.to_string());
    assert!(
        err.contains("weapon type Bow has the unknown flag Warstaff"),
        "{err}"
    );
}

#[test]
fn poe2_bundle_without_character_melee_skills_does_not_load() -> TestResult {
    assert_poe2_table_required("character_melee_skills", json!({}))
}

#[test]
fn poe2_bundle_without_character_skill_display_mods_does_not_load() -> TestResult {
    assert_poe2_table_required("character_skill_display_mods", json!({}))
}

#[test]
fn poe2_bundle_with_an_incomplete_catalyst_does_not_load() -> TestResult {
    assert_poe2_table_required("catalysts", json!([]))?;
    for (field, value) in [
        ("tags", json!([])),
        ("item_classes", json!([])),
        ("jewel_base_id", json!(null)),
        ("quality_line", json!("Life")),
    ] {
        let mut data = poe2_game_data();
        data["catalysts"][0][field] = value;
        let message = serde_json::from_value::<GameDataBundle>(data)
            .err()
            .map_or_default(|err| err.to_string());
        assert!(
            message.contains("catalyst JewelleryQualityLife"),
            "{field}: {message}"
        );
    }
    Ok(())
}
