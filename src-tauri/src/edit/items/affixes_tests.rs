//! Tests for desktop affix pool, affix application, and `PoE` 1 Cluster Jewel IPC commands.

use pob_app::{AffixQuery, AffixSource, AffixType, ApplyAffixRequest, ClusterJewelCraftSpec};
use pob_core::Game;
use serde_json::{Value, json};

use crate::DesktopState;
use crate::tests::{test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const POE1_BUILD_XML: &str = r#"<PathOfBuilding>
  <Build level="80" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1,2,5,2491"><Sockets><Socket nodeId="5" itemId="3"/></Sockets></Spec></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Bite
Steel Ring
Item Level: 84
Implicits: 0
+15 to Strength</Item>
    <Item id="2">Rarity: NORMAL
Steel Ring
Item Level: 82</Item>
    <Item id="3">Rarity: RARE
Cobalt Spark
Cobalt Jewel
+10 to maximum Life</Item>
    <ItemSet id="1">
      <Slot name="Ring 1" itemId="1"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

const POE2_BUILD_XML: &str = r#"<PathOfBuilding2>
  <Build level="60" className="Sorceress" ascendClassName="Stormweaver" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1,2"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Storm Band
Iron Ring
Item Level: 75
Implicits: 0</Item>
    <ItemSet id="1">
      <Slot name="Ring 1" itemId="1"/>
    </ItemSet>
  </Items>
</PathOfBuilding2>"#;

struct AffixSpec<'a> {
    id: &'a str,
    affix_type: &'a str,
    source: &'a str,
    affix_name: &'a str,
    line: &'a str,
    level: u16,
    group: &'a str,
    mod_tags: &'a [&'a str],
    weight_keys: &'a [&'a str],
    weight_vals: &'a [u32],
}

fn affix_entry(spec: &AffixSpec<'_>) -> Value {
    json!({
        "id": spec.id,
        "affix_type": spec.affix_type,
        "source": spec.source,
        "affix_name": spec.affix_name,
        "lines": [spec.line],
        "level": spec.level,
        "group": spec.group,
        "mod_tags": spec.mod_tags,
        "weight_keys": spec.weight_keys,
        "weight_vals": spec.weight_vals,
    })
}

fn poe1_bases() -> Value {
    json!([
        {"implicit_mod_types": [], "name": "Steel Ring", "base_id": null, "item_type": "Ring", "sub_type": null,
         "socket_limit": null, "tags": ["ring", "default"],
         "influence_tags": {"shaper": "ring_shaper"},
         "implicit": "Adds (3-4) to (10-14) Physical Damage to Attacks",
         "granted_skills_have_no_reservation": false, "req_level": 80, "req_str": 0, "req_dex": 0,
         "req_int": 0, "hidden": false,
         "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null}
    ])
}

fn poe1_affixes() -> Value {
    let mut notable = affix_entry(&AffixSpec {
        id: "AfflictionNotableForceMultiplier",
        affix_type: "prefix",
        source: "cluster_jewel",
        affix_name: "Notable",
        line: "1 Added Passive Skill is Force Multiplier",
        level: 50,
        group: "AfflictionNotableForceMultiplier",
        mod_tags: &["physical"],
        weight_keys: &["affliction_physical_damage", "default"],
        weight_vals: &[250, 0],
    });
    notable["weight_multiplier_keys"] = json!(["expansion_jewel_large", "default"]);
    notable["weight_multiplier_vals"] = json!([100, 0]);
    let mut master_life = affix_entry(&AffixSpec {
        id: "MasterLifeRing",
        affix_type: "prefix",
        source: "master",
        affix_name: "Upgraded",
        line: "+(45-55) to maximum Life",
        level: 50,
        group: "IncreasedLife",
        mod_tags: &["resource", "life"],
        weight_keys: &[],
        weight_vals: &[],
    });
    master_life["allowed_types"] = json!(["Ring"]);

    json!([
        affix_entry(&AffixSpec {
            id: "IncreasedLife1",
            affix_type: "prefix",
            source: "explicit",
            affix_name: "Hale",
            line: "+(10-19) to maximum Life",
            level: 1,
            group: "IncreasedLife",
            mod_tags: &["resource", "life"],
            weight_keys: &["ring", "default"],
            weight_vals: &[1000, 0],
        }),
        affix_entry(&AffixSpec {
            id: "IncreasedLife8",
            affix_type: "prefix",
            source: "explicit",
            affix_name: "Virile",
            line: "+(70-79) to maximum Life",
            level: 54,
            group: "IncreasedLife",
            mod_tags: &["resource", "life"],
            weight_keys: &["ring", "default"],
            weight_vals: &[1000, 0],
        }),
        affix_entry(&AffixSpec {
            id: "Strength2",
            affix_type: "suffix",
            source: "explicit",
            affix_name: "of the Wrestler",
            line: "+(13-17) to Strength",
            level: 11,
            group: "Strength",
            mod_tags: &["attribute"],
            weight_keys: &["ring", "default"],
            weight_vals: &[1000, 0],
        }),
        master_life,
        notable,
        affix_entry(&AffixSpec {
            id: "AfflictionJewelSmallPassivesEffect2",
            affix_type: "prefix",
            source: "cluster_jewel",
            affix_name: "Potent",
            line: "Added Small Passive Skills have 25% increased effect",
            level: 68,
            group: "AfflictionJewelSmallPassivesEffect",
            mod_tags: &[],
            weight_keys: &["expansion_jewel_large", "default"],
            weight_vals: &[300, 0],
        }),
        affix_entry(&AffixSpec {
            id: "AfflictionJewelSmallPassivesLife1",
            affix_type: "suffix",
            source: "cluster_jewel",
            affix_name: "of Vigour",
            line: "Added Small Passive Skills also grant: +8 to Maximum Life",
            level: 84,
            group: "AfflictionJewelSmallPassivesLife",
            mod_tags: &["life"],
            weight_keys: &["expansion_jewel_large", "default"],
            weight_vals: &[300, 0],
        }),
    ])
}

fn poe1_clusters() -> Value {
    json!([
        {
            "base_name": "Small Cluster Jewel", "max_nodes": 3, "max_notables": 1,
            "max_sockets": 0, "min_nodes": 2, "size": "Small",
            "skills": [{
                "enchant": ["Added Small Passive Skills grant: 15% increased Armour"],
                "id": "affliction_armour", "name": "Armour",
                "stats": ["15% increased Armour"], "tag": "affliction_armour",
            }],
        },
        {
            "base_name": "Large Cluster Jewel", "max_nodes": 12, "max_notables": 3,
            "max_sockets": 2, "min_nodes": 8, "size": "Large",
            "skills": [{
                "enchant": ["Added Small Passive Skills grant: 12% increased Physical Damage"],
                "id": "affliction_physical_damage", "name": "Physical Damage",
                "stats": ["12% increased Physical Damage"],
                "tag": "affliction_physical_damage",
            }],
        },
    ])
}

fn poe1_affix_data() -> (Value, Value, Value) {
    (poe1_bases(), poe1_affixes(), poe1_clusters())
}

fn poe1_bundle_with_affixes() -> Result<pob_app::GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let (bases, affixes, clusters) = poe1_affix_data();
    let mut raw = serde_json::to_value(&bundle.data)?;
    raw["bases"] = bases;
    raw["item_affixes"] = affixes;
    raw["cluster_jewels"] = clusters;
    bundle.data = serde_json::from_value(raw)?;

    let mut raw_tree = serde_json::to_value(&bundle.tree)?;
    raw_tree["groups"][0]["nodes"]
        .as_array_mut()
        .ok_or("group nodes")?
        .push(json!(28650));
    let nodes = raw_tree["nodes"].as_array_mut().ok_or("tree nodes")?;
    nodes.push(json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 2491, "name": "Large Jewel Socket", "kind": "jewel_socket",
        "ascendancy_name": null, "class_start_index": null, "group_id": 7,
        "orbit": 1, "orbit_index": 1, "out_edges": [], "in_edges": [],
        "stats": [], "grant_passive_points": 0
    }));
    nodes.push(json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 28650, "name": "Position Proxy", "kind": "normal",
        "ascendancy_name": null, "class_start_index": null, "group_id": 7,
        "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
        "stats": [], "grant_passive_points": 0
    }));
    bundle.tree = serde_json::from_value(raw_tree)?;
    bundle
        .trees
        .insert(bundle.tree.tree_version.clone(), bundle.tree.clone());
    Ok(bundle)
}

fn state_with_poe1_affixes() -> Result<DesktopState, Box<dyn std::error::Error>> {
    let state = test_state();
    state.lock()?.load_bundle(poe1_bundle_with_affixes()?);
    state.import_build(POE1_BUILD_XML)?;
    Ok(state)
}

fn state_with_poe2_affixes() -> Result<DesktopState, Box<dyn std::error::Error>> {
    let state = test_state();
    // Load PoE 1 bundle too so PoE 2 cluster rejections prove the game check, not missing data.
    state.lock()?.load_bundle(poe1_bundle_with_affixes()?);
    let mut bundle = test_bundle_internal(Game::Poe2)?;
    let mut raw = serde_json::to_value(&bundle.data)?;
    raw["bases"] = json!([
        {"implicit_mod_types": [], "name": "Iron Ring", "base_id": null, "item_type": "Ring", "sub_type": null,
         "socket_limit": null, "tags": ["ring", "default"], "influence_tags": {},
         "implicit": "Adds 1 to 4 Physical Damage to Attacks",
         "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
         "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null}
    ]);
    raw["item_affixes"] = json!([
        {"id": "Poe2Life3", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Stout", "lines": ["+(40-49) to maximum Life"], "level": 36,
         "group": "IncreasedLife", "mod_tags": ["resource", "life"],
         "weight_keys": ["ring", "default"], "weight_vals": [1000, 0]},
        {"id": "Poe2FireRes2", "affix_type": "suffix", "source": "explicit",
         "affix_name": "of the Furnace", "lines": ["+(20-25)% to Fire Resistance"], "level": 40,
         "group": "FireResistance", "mod_tags": ["elemental", "fire", "resistance"],
         "weight_keys": ["ring", "default"], "weight_vals": [1000, 0]}
    ]);
    bundle.data = serde_json::from_value(raw)?;
    state.lock()?.load_bundle(bundle);
    state.import_build(POE2_BUILD_XML)?;
    Ok(state)
}

#[test]
fn desktop_poe1_affix_pool_and_apply_support_filters_promotion_bench_and_undo() -> TestResult {
    let state = state_with_poe1_affixes()?;
    let pool = state.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.item_id, 1);
    assert_eq!(pool.base_name, "Steel Ring");
    assert_eq!(pool.item_level, Some(84));
    assert_eq!((pool.prefix_count, pool.suffix_count), (0, 1));
    assert_eq!((pool.max_prefixes, pool.max_suffixes), (3, 3));
    assert_eq!(pool.active_groups, vec!["Strength".to_owned()]);

    let bench_only = state.available_item_affixes(
        1,
        &AffixQuery {
            source: Some(AffixSource::Master),
            ..AffixQuery::default()
        },
    )?;
    assert_eq!(bench_only.groups.len(), 1);
    assert_eq!(bench_only.groups[0].tiers[0].id, "MasterLifeRing");

    let crafted = state.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: "MasterLifeRing".to_owned(),
            ..ApplyAffixRequest::default()
        },
    )?;
    assert!(
        crafted.items[0]
            .craft_state
            .mods
            .iter()
            .any(|m| { m.tag == "crafted" && m.text == "+(45-55) to maximum Life" })
    );
    let updated_pool = state.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(
        (updated_pool.prefix_count, updated_pool.suffix_count),
        (1, 1)
    );

    let promoted = state.apply_item_affix(
        2,
        &ApplyAffixRequest {
            affix_id: "IncreasedLife8".to_owned(),
            tag: Some("fractured".to_owned()),
        },
    )?;
    let pool_ring = promoted
        .all_items
        .iter()
        .find(|item| item.id == 2)
        .ok_or("missing item 2")?;
    assert_eq!(pool_ring.craft_state.rarity, "RARE");
    assert!(
        pool_ring
            .craft_state
            .mods
            .iter()
            .any(|m| { m.tag == "fractured" && m.text == "+(70-79) to maximum Life" })
    );

    let undone = state.undo_build()?;
    let reverted = undone
        .all_items
        .iter()
        .find(|item| item.id == 2)
        .ok_or("missing reverted item 2")?;
    assert_eq!(reverted.craft_state.rarity, "NORMAL");
    assert_eq!(reverted.craft_state.mods, [] as [pob_app::TaggedModLine; 0]);

    assert!(
        state
            .available_item_affixes(999, &AffixQuery::default())
            .is_err()
    );
    assert!(
        state
            .apply_item_affix(
                1,
                &ApplyAffixRequest {
                    affix_id: "NoSuchAffix".to_owned(),
                    ..ApplyAffixRequest::default()
                },
            )
            .is_err()
    );
    assert!(
        state
            .apply_item_affix(
                1,
                &ApplyAffixRequest {
                    affix_id: "IncreasedLife8".to_owned(),
                    tag: Some("invalid_tag".to_owned()),
                },
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn desktop_poe2_affix_pool_and_apply_work_and_reject_cluster_jewel_commands() -> TestResult {
    let state = state_with_poe2_affixes()?;
    let pool = state.available_item_affixes(
        1,
        &AffixQuery {
            affix_type: Some(AffixType::Prefix),
            search: Some("life".to_owned()),
            ..AffixQuery::default()
        },
    )?;
    assert_eq!(pool.base_name, "Iron Ring");
    assert_eq!(pool.groups.len(), 1);
    assert_eq!(pool.groups[0].tiers[0].id, "Poe2Life3");

    let updated = state.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: "Poe2Life3".to_owned(),
            ..ApplyAffixRequest::default()
        },
    )?;
    assert!(updated.items[0].raw.contains("+(40-49) to maximum Life"));

    for rejected in [
        state.cluster_jewel_catalog().map(|_| ()),
        state
            .cluster_jewel_affixes("Large Cluster Jewel", "affliction_physical_damage")
            .map(|_| ()),
        state
            .craft_cluster_jewel(&ClusterJewelCraftSpec {
                base_name: "Large Cluster Jewel".to_owned(),
                passive_count: 8,
                skill_id: "affliction_physical_damage".to_owned(),
                notables: vec![],
                extra_affix_ids: vec![],
                sockets: 2,
                item_level: 84,
                name: None,
                equip_socket_node_id: None,
            })
            .map(|_| ()),
    ] {
        assert!(rejected.is_err_and(|err| err.contains("Path of Exile 1")));
    }
    Ok(())
}

#[test]
fn desktop_poe1_cluster_jewel_catalog_affixes_and_craft_work_with_socket_and_undo() -> TestResult {
    let state = state_with_poe1_affixes()?;
    let catalog = state.cluster_jewel_catalog()?;
    assert_eq!(catalog.jewels.len(), 2);
    assert_eq!(catalog.jewels[1].base_name, "Large Cluster Jewel");

    let affixes =
        state.cluster_jewel_affixes("Large Cluster Jewel", "affliction_physical_damage")?;
    assert_eq!(affixes.notables.len(), 1);
    assert_eq!(affixes.notables[0].name, "Force Multiplier");
    assert_eq!(affixes.prefixes.len(), 1);
    assert_eq!(affixes.suffixes.len(), 1);

    let spec = ClusterJewelCraftSpec {
        base_name: "Large Cluster Jewel".to_owned(),
        passive_count: 8,
        skill_id: "affliction_physical_damage".to_owned(),
        notables: vec!["Force Multiplier".to_owned()],
        extra_affix_ids: vec!["AfflictionJewelSmallPassivesLife1".to_owned()],
        sockets: 2,
        item_level: 84,
        name: Some("Dusk Shard".to_owned()),
        equip_socket_node_id: Some(5),
    };
    // Regular socket 5 is rejected and leaves its existing Cobalt Jewel and undo history intact.
    assert!(
        state
            .craft_cluster_jewel(&spec)
            .is_err_and(|err| err.contains("expansion socket"))
    );
    let unchanged = state.build_view()?.ok_or("missing build view")?;
    assert!(!unchanged.session.can_undo);
    assert!(
        unchanged
            .jewel_sockets
            .iter()
            .any(|s| s.node_id == 5 && s.item_id == Some(3))
    );

    let crafted = state.craft_cluster_jewel(&ClusterJewelCraftSpec {
        equip_socket_node_id: Some(2491),
        ..spec
    })?;
    let jewel = crafted
        .all_items
        .iter()
        .find(|item| item.title.contains("Dusk Shard"))
        .ok_or("missing crafted cluster jewel")?;
    assert!(jewel.is_jewel);
    assert!(jewel.raw.contains("Adds 8 Passive Skills"));
    assert!(
        jewel
            .raw
            .contains("2 Added Passive Skills are Jewel Sockets")
    );
    assert!(
        jewel
            .raw
            .contains("1 Added Passive Skill is Force Multiplier")
    );
    assert!(
        crafted
            .jewel_sockets
            .iter()
            .any(|socket| socket.node_id == 2491 && socket.item_id == Some(jewel.id))
    );
    assert_eq!(crafted.cluster_graph.nodes.len(), 8);

    let undone = state.undo_build()?;
    assert!(!undone.all_items.iter().any(|item| item.id == jewel.id));
    assert!(
        undone
            .jewel_sockets
            .iter()
            .any(|socket| socket.node_id == 2491 && socket.item_id.is_none())
    );
    assert_eq!(undone.cluster_graph.nodes.len(), 0);

    assert!(
        state
            .cluster_jewel_affixes("Unknown Jewel", "affliction_physical_damage")
            .is_err()
    );
    assert!(
        state
            .craft_cluster_jewel(&ClusterJewelCraftSpec {
                base_name: "Large Cluster Jewel".to_owned(),
                passive_count: 3,
                skill_id: "affliction_physical_damage".to_owned(),
                notables: vec![],
                extra_affix_ids: vec![],
                sockets: 0,
                item_level: 84,
                name: None,
                equip_socket_node_id: None,
            })
            .is_err()
    );
    Ok(())
}
