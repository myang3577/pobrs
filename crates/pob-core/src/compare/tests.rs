//! Tests for structural build and tree spec comparison.

use std::collections::BTreeMap;

use super::*;
use crate::Game;
use crate::build_xml::{
    AttributeOverride, BuildDocument, BuildXmlError, ConfigInput, NodeOverride, TreeSpec,
    Unmodelled,
};

pub(super) const BASE_XML: &str = r#"<PathOfBuilding>
  <Build level="90" className="Marauder" ascendClassName="Juggernaut" bandit="None"
         pantheonMajorGod="TheBrineKing"/>
  <Tree activeSpec="1">
    <Spec classId="1" ascendClassId="1" nodes="10,20,30" masteryEffects="{100,1},{200,2}"/>
  </Tree>
  <Skills activeSkillSet="1">
    <SkillSet id="1">
      <Skill enabled="true" includeInFullDPS="true" label="Main">
        <Gem nameSpec="Cleave" level="20" quality="20" enabled="true"/>
        <Gem nameSpec="Melee Physical Damage" level="20" quality="0" enabled="true"/>
      </Skill>
      <Skill enabled="true"><Gem nameSpec="Blood Rage" level="10" enabled="true"/></Skill>
    </SkillSet>
  </Skills>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Grip
Iron Gauntlets
+30 to maximum Life</Item>
    <Item id="2">Rarity: NORMAL
Iron Ring</Item>
    <ItemSet id="1">
      <Slot name="Gloves" itemId="1"/>
      <Slot name="Ring 1" itemId="2"/>
    </ItemSet>
  </Items>
  <Config activeConfigSet="1">
    <ConfigSet id="1">
      <Input name="usePowerCharges" boolean="true"/>
      <Input name="enemyLevel" number="84"/>
    </ConfigSet>
  </Config>
</PathOfBuilding>"#;

const POE2_XML: &str = r#"<PathOfBuilding2>
  <Build level="80" className="Sorceress"/>
  <Tree activeSpec="1">
    <Spec classId="1" nodes="1,2">
      <WeaponSet1 nodes="5,6"/>
      <WeaponSet2 nodes="7"/>
    </Spec>
  </Tree>
</PathOfBuilding2>"#;

pub(super) fn parse(xml: &str) -> Result<BuildDocument, BuildXmlError> {
    BuildDocument::parse(xml)
}

pub(super) fn spec(nodes: &[u32], masteries: &[(u32, u32)]) -> TreeSpec {
    TreeSpec {
        class_id: Some(1),
        nodes: nodes.to_vec(),
        mastery_effects: masteries.to_vec(),
        ..TreeSpec::default()
    }
}

fn stats<const N: usize>(entries: [(&str, f64); N]) -> BTreeMap<String, f64> {
    entries.map(|(k, v)| (k.to_owned(), v)).into()
}

pub(super) fn config_rows(diff: &BuildDiff) -> Vec<(&str, DiffKind, Option<&str>, Option<&str>)> {
    diff.config
        .iter()
        .map(|row| {
            (
                row.key.as_str(),
                row.kind,
                row.base_value.as_deref(),
                row.target_value.as_deref(),
            )
        })
        .collect()
}

#[test]
fn identical_builds_have_empty_diffs() -> Result<(), BuildXmlError> {
    let doc = parse(BASE_XML)?;
    let values = stats([("Life", 5000.0), ("Mana", -0.0)]);
    let diff = compare_builds(&doc, &doc, Some(&values), Some(&values));
    assert!(diff.same_game);
    assert_eq!((diff.level_base, diff.level_target), (90, 90));
    assert!(!diff.use_second_weapon_set_base && !diff.use_second_weapon_set_target);
    assert!(diff.tree.is_empty());
    assert_eq!(diff.tree.shared_node_count, 3);
    assert_eq!(diff.items, []);
    assert_eq!(diff.skills, []);
    assert_eq!(diff.config, []);
    assert_eq!(diff.stats, []);
    Ok(())
}

#[test]
fn tree_nodes_are_sorted_and_deduplicated() {
    let diff = compare_tree_specs(&spec(&[30, 10, 20, 10], &[]), &spec(&[50, 20, 40, 10], &[]));
    assert_eq!(diff.added_nodes, [40, 50]);
    assert_eq!(diff.removed_nodes, [30]);
    assert_eq!(diff.shared_node_count, 2);
    assert!(!diff.class_changed && !diff.ascendancy_changed);
}

#[test]
fn masteries_are_added_removed_and_changed() {
    let base = spec(&[], &[(300, 1), (100, 1), (200, 2)]);
    let target = spec(&[], &[(200, 3), (400, 4), (100, 1)]);
    let diff = compare_tree_specs(&base, &target);
    assert_eq!(diff.added_masteries, [(400, 4)]);
    assert_eq!(diff.removed_masteries, [(300, 1)]);
    assert_eq!(
        diff.changed_masteries,
        [MasteryChange {
            node_id: 200,
            from_effect: 2,
            to_effect: 3,
        }]
    );
}

#[test]
fn attributes_and_tattoos_that_differ_are_listed() {
    let tattoo = |node_id, name: &str| NodeOverride {
        node_id,
        name: Some(name.to_owned()),
        icon: None,
        active_effect_image: None,
        lines: Vec::new(),
        unmodelled: Unmodelled::default(),
    };
    let mut base = spec(&[1, 2, 3, 4, 5], &[]);
    base.attribute_overrides = vec![AttributeOverride {
        str_nodes: vec![1, 2],
        int_nodes: vec![9],
        ..AttributeOverride::default()
    }];
    base.overrides = vec![tattoo(3, "A"), tattoo(4, "A")];
    let mut target = spec(&[1, 2, 3, 4, 5, 9], &[]);
    target.attribute_overrides = vec![AttributeOverride {
        str_nodes: vec![2],
        dex_nodes: vec![1, 9],
        ..AttributeOverride::default()
    }];
    target.overrides = vec![tattoo(3, "B"), tattoo(4, "A"), tattoo(5, "A")];
    let diff = compare_tree_specs(&base, &target);
    // Node 9 is not allocated in both specs.
    assert_eq!(diff.changed_overrides, [1, 3, 5]);
    assert!(!diff.is_empty());
    let same = compare_tree_specs(&base, &base);
    assert!(same.is_empty(), "{same:?}");
}

#[test]
fn class_and_ascendancy_changes_are_flagged() {
    let base = spec(&[1], &[]);
    let mut target = base.clone();
    target.secondary_ascend_class_id = 2;
    let diff = compare_tree_specs(&base, &target);
    assert!(!diff.class_changed && diff.ascendancy_changed);
    target.class_id = Some(2);
    assert!(compare_tree_specs(&base, &target).class_changed);
}

#[test]
fn poe2_weapon_sets_list_only_changed_sets() -> Result<(), BuildXmlError> {
    let base = parse(POE2_XML)?;
    let edited = POE2_XML
        .replace(
            r#"<WeaponSet1 nodes="5,6"/>"#,
            r#"<WeaponSet1 nodes="6,8"/>"#,
        )
        .replace("<WeaponSet2", "<WeaponSet3");
    let target = parse(&edited)?;
    let diff = compare_builds(&base, &target, None, None);
    assert_eq!(base.game, Game::Poe2);
    assert!(diff.tree.added_nodes.is_empty() && diff.tree.removed_nodes.is_empty());
    let sets: Vec<_> = diff
        .tree
        .weapon_set_diffs
        .iter()
        .map(|set| {
            (
                set.set_number,
                set.added_nodes.clone(),
                set.removed_nodes.clone(),
            )
        })
        .collect();
    assert_eq!(
        sets,
        [
            (1, vec![8], vec![5]),
            (2, vec![], vec![7]),
            (3, vec![7], vec![]),
        ]
    );
    Ok(())
}

#[test]
fn equipped_item_slots_are_added_removed_and_changed() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    let mut target = base.clone();
    target.items[0].text = target.items[0].text.replace("+30", "+40");
    let set = &mut target.item_sets[0];
    set.slots.retain(|slot| slot.name != "Ring 1");
    set.slots[0].item_id = 1;
    let mut amulet = set.slots[0].clone();
    amulet.name = "Amulet".to_owned();
    amulet.item_id = 2;
    set.slots.push(amulet);
    let diff = compare_builds(&base, &target, None, None);
    let slots: Vec<_> = diff
        .items
        .iter()
        .map(|slot| (slot.slot.as_str(), slot.kind))
        .collect();
    assert_eq!(
        slots,
        [
            ("Amulet", DiffKind::Added),
            ("Gloves", DiffKind::Changed),
            ("Ring 1", DiffKind::Removed),
        ]
    );
    let gloves = diff.items[1].target_summary.as_ref();
    assert_eq!(gloves.and_then(|s| s.name.as_deref()), Some("Doom Grip"));
    assert_eq!(
        gloves.and_then(|s| s.base_name.as_deref()),
        Some("Iron Gauntlets")
    );
    assert_eq!(gloves.and_then(|s| s.rarity.as_deref()), Some("RARE"));
    assert!(gloves.is_some_and(|s| s.raw_text_changed));
    let ring = diff.items[2].base_summary.as_ref();
    assert_eq!(ring.and_then(|s| s.base_name.as_deref()), Some("Iron Ring"));
    assert!(diff.items[2].target_summary.is_none());
    Ok(())
}

#[test]
fn same_item_under_another_id_is_unchanged() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    let mut target = base.clone();
    target.items[0].id = 9;
    target.item_sets[0].slots[0].item_id = 9;
    assert_eq!(compare_builds(&base, &target, None, None).items, []);
    target.items[0].variant = Some(2);
    let diff = compare_builds(&base, &target, None, None);
    assert_eq!(diff.items.len(), 1);
    assert!(
        !diff.items[0]
            .base_summary
            .as_ref()
            .is_some_and(|s| s.raw_text_changed)
    );
    Ok(())
}

#[test]
fn skill_groups_and_gem_edits_are_listed() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    let mut target = base.clone();
    let groups = &mut target.skill_sets[0].groups;
    groups[0].include_in_full_dps = false;
    groups[0].gems[0].level = Some(21);
    groups[0].gems[0].quality = Some(23);
    groups[0].gems[1].enabled = false;
    let mut extra = groups[0].gems[1].clone();
    extra.name_spec = "Fortify".to_owned();
    groups[0].gems.push(extra);
    groups.remove(1);
    let diff = compare_builds(&base, &target, None, None);
    assert_eq!(diff.skills.len(), 2);
    let main = &diff.skills[0];
    assert_eq!(
        (main.index, main.label.as_str(), main.kind),
        (1, "Main", DiffKind::Changed)
    );
    assert_eq!(
        (main.base_full_dps, main.target_full_dps),
        (Some(true), Some(false))
    );
    let gems: Vec<_> = main
        .gem_diffs
        .iter()
        .map(|gem| (gem.name.as_str(), gem.kind))
        .collect();
    assert_eq!(
        gems,
        [
            ("Cleave", DiffKind::Changed),
            ("Melee Physical Damage", DiffKind::Changed),
            ("Fortify", DiffKind::Added),
        ]
    );
    let cleave = &main.gem_diffs[0];
    assert_eq!(
        (cleave.base_level, cleave.target_level),
        (Some(20), Some(21))
    );
    assert_eq!(
        (cleave.base_quality, cleave.target_quality),
        (Some(20), Some(23))
    );
    let support = &main.gem_diffs[1];
    assert_eq!(
        (support.base_enabled, support.target_enabled),
        (Some(true), Some(false))
    );
    let removed = &diff.skills[1];
    assert_eq!((removed.index, removed.label.as_str()), (2, "Blood Rage"));
    assert_eq!(
        (removed.kind, removed.target_enabled),
        (DiffKind::Removed, None)
    );
    assert_eq!(removed.gem_diffs[0].kind, DiffKind::Removed);
    Ok(())
}

#[test]
fn config_and_character_choices_are_listed_in_order() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    let mut target = base.clone();
    target.meta.bandit = Some("Alira".to_owned());
    target.meta.pantheon_major_god = None;
    target.meta.pantheon_minor_god = Some("Gruthkul".to_owned());
    let inputs = &mut target.config_sets[0].inputs;
    inputs.retain(|input| input.name() != "usePowerCharges");
    inputs[0] = ConfigInput::Number {
        name: "enemyLevel".to_owned(),
        value: 83.5,
    };
    inputs.push(ConfigInput::Text {
        name: "customMods".to_owned(),
        value: "+10 to Strength".to_owned(),
    });
    let diff = compare_builds(&base, &target, None, None);
    assert_eq!(
        config_rows(&diff),
        [
            ("bandit", DiffKind::Added, None, Some("Alira")),
            (
                "pantheonMajorGod",
                DiffKind::Removed,
                Some("TheBrineKing"),
                None
            ),
            ("pantheonMinorGod", DiffKind::Added, None, Some("Gruthkul")),
            ("customMods", DiffKind::Added, None, Some("+10 to Strength")),
            ("enemyLevel", DiffKind::Changed, Some("84"), Some("83.5")),
            ("usePowerCharges", DiffKind::Removed, Some("true"), None),
        ]
    );
    Ok(())
}

#[test]
fn stat_deltas_skip_equal_and_non_finite_values() -> Result<(), BuildXmlError> {
    let doc = parse(BASE_XML)?;
    let base = stats([
        ("Life", 4000.0),
        ("Armour", 0.0),
        ("Chaos", -10.0),
        ("Same", 7.0),
        ("Inf", f64::INFINITY),
        ("Gone", 5.0),
    ]);
    let target = stats([
        ("Life", 5000.0),
        ("Armour", 100.0),
        ("Chaos", -5.0),
        ("Same", 7.0),
        ("Inf", 1.0),
        ("NaN", f64::NAN),
    ]);
    let diff = compare_builds(&doc, &doc, Some(&base), Some(&target));
    let rows: Vec<_> = diff
        .stats
        .iter()
        .map(|row| (row.key.as_str(), row.delta, row.relative_delta))
        .collect();
    assert_eq!(
        rows,
        [
            ("Armour", 100.0, None),
            ("Chaos", 5.0, None),
            ("Gone", -5.0, Some(-1.0)),
            ("Life", 1000.0, Some(0.25)),
        ]
    );
    assert_eq!(compare_builds(&doc, &doc, Some(&base), None).stats, []);
    Ok(())
}

#[test]
fn stat_delta_normalizes_negative_zero() {
    let row = stat_delta("Mana", -0.0, 3.0);
    assert!(
        row.as_ref()
            .is_some_and(|row| row.base_value.is_sign_positive())
    );
    assert_eq!(row.and_then(|row| row.relative_delta), None);
    let row = stat_delta("Mana", 3.0, -0.0);
    assert!(
        row.as_ref()
            .is_some_and(|row| row.target_value.is_sign_positive())
    );
    assert_eq!(row.and_then(|row| row.relative_delta), Some(-1.0));
    assert_eq!(stat_delta("Mana", -0.0, 0.0), None);
    let overflow = stat_delta("Mana", f64::MIN_POSITIVE, f64::MAX);
    assert!(overflow.as_ref().is_some_and(|row| row.delta.is_finite()));
    assert_eq!(overflow.and_then(|row| row.relative_delta), None);
    assert_eq!(stat_delta("Mana", f64::MAX, -f64::MAX), None);
    assert_eq!(stat_delta("Mana", 1.0, f64::NAN), None);
}

#[test]
fn builds_of_different_games_still_compare() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    let target = parse(POE2_XML)?;
    let diff = compare_builds(&base, &target, None, None);
    assert!(!diff.same_game);
    assert_eq!((diff.level_base, diff.level_target), (90, 80));
    assert_eq!(diff.tree.added_nodes, [1, 2]);
    assert_eq!(diff.tree.removed_nodes, [10, 20, 30]);
    assert_eq!(diff.tree.weapon_set_diffs.len(), 2);
    assert_eq!(diff.items.len(), 2);
    assert_eq!(diff.skills.len(), 2);
    assert!(diff.config.iter().any(|row| row.key == "className"));
    Ok(())
}

#[test]
fn diff_round_trips_through_json() -> Result<(), Box<dyn std::error::Error>> {
    let base = parse(BASE_XML)?;
    let target = parse(POE2_XML)?;
    let diff = compare_builds(&base, &target, None, None);
    let json = serde_json::to_string(&diff)?;
    assert!(json.contains(r#""kind":"removed""#));
    assert_eq!(serde_json::from_str::<BuildDiff>(&json)?, diff);
    Ok(())
}
