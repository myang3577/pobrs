//! Detailed comparison rule and edge-case tests for config, tree, items, sockets, and gems.

use super::tests::{BASE_XML, config_rows, parse, spec};
use super::*;
use crate::build_xml::{
    BuildDocument, BuildXmlError, ConfigInput, GemSpec, SkillCount, SkillGroup, SlotAssignment,
    Unmodeled,
};

fn text_input(name: &str, value: &str) -> ConfigInput {
    ConfigInput::Text {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

fn gem(name: &str, level: u32) -> GemSpec {
    GemSpec {
        name_spec: name.to_owned(),
        level: Some(level),
        quality: Some(0),
        enabled: true,
        count: SkillCount::ONE,
        enable_global1: true,
        ..GemSpec::default()
    }
}

fn push_raw_item(doc: &mut BuildDocument, id: u32, text: &str) {
    let mut item = doc.items[0].clone();
    item.id = id;
    item.text = text.to_owned();
    doc.items.push(item);
}

#[test]
fn character_choices_deduplicate_build_and_config_set_inputs() -> Result<(), BuildXmlError> {
    let mut base = parse(BASE_XML)?;
    base.meta.bandit = Some("Alira".to_owned());
    base.meta.pantheon_major_god = Some("Lunaris".to_owned());
    base.meta.pantheon_minor_god = Some("Garukhan".to_owned());
    base.config_sets[0].inputs.extend([
        text_input("bandit", "Alira"),
        text_input("pantheonMajorGod", "Lunaris"),
        text_input("pantheonMinorGod", "Garukhan"),
    ]);

    // Clearing bandit to "None" in ConfigSet and None in <Build> emits a single Removed row.
    let mut cleared = base.clone();
    cleared.meta.bandit = None;
    cleared.meta.pantheon_major_god = Some("Solaris".to_owned());
    cleared.meta.pantheon_minor_god = None;
    cleared.config_sets[0].inputs.extend([
        text_input("bandit", "None"),
        text_input("pantheonMajorGod", "Solaris"),
        text_input("pantheonMinorGod", "None"),
    ]);
    let diff = compare_builds(&base, &cleared, None, None);
    assert_eq!(
        config_rows(&diff),
        [
            ("bandit", DiffKind::Removed, Some("Alira"), None),
            (
                "pantheonMajorGod",
                DiffKind::Changed,
                Some("Lunaris"),
                Some("Solaris")
            ),
            (
                "pantheonMinorGod",
                DiffKind::Removed,
                Some("Garukhan"),
                None
            ),
        ]
    );

    // ConfigSet text takes precedence over <Build>, including overriding a choice to "None".
    let mut overridden = base.clone();
    overridden.config_sets[0]
        .inputs
        .push(text_input("bandit", "None"));
    let diff = compare_builds(&base, &overridden, None, None);
    assert_eq!(diff.config.len(), 1);
    assert_eq!(
        (
            diff.config[0].key.as_str(),
            diff.config[0].kind,
            diff.config[0].base_value.as_deref(),
            diff.config[0].target_value.as_deref(),
        ),
        ("bandit", DiffKind::Removed, Some("Alira"), None)
    );

    // Omitted choice and explicit "None" in either location compare equal.
    let mut none_meta = parse(BASE_XML)?;
    let mut none_config = parse(BASE_XML)?;
    none_meta.meta.bandit = Some("None".to_owned());
    none_config.meta.bandit = None;
    none_config.config_sets[0]
        .inputs
        .push(text_input("bandit", "None"));
    assert_eq!(
        compare_builds(&none_meta, &none_config, None, None).config,
        []
    );
    Ok(())
}

#[test]
fn duplicate_named_gems_pair_exact_matches_first() -> Result<(), BuildXmlError> {
    let gem_level_diffs = |from: &BuildDocument, to: &BuildDocument| {
        let diff = compare_builds(from, to, None, None);
        assert_eq!(diff.skills.len(), 1);
        diff.skills[0]
            .gem_diffs
            .iter()
            .map(|g| (g.kind, g.base_level, g.target_level))
            .collect::<Vec<_>>()
    };
    let mut base = parse(BASE_XML)?;
    base.skill_sets[0].groups[0].gems = vec![gem("Support", 20), gem("Support", 1)];

    // Removing the first of two duplicate-named gems emits one Removed(20).
    let mut removed = base.clone();
    removed.skill_sets[0].groups[0].gems = vec![gem("Support", 1)];
    assert_eq!(
        gem_level_diffs(&base, &removed),
        [(DiffKind::Removed, Some(20), None)]
    );

    // Prepending a duplicate gem at a different level emits one Added(20).
    assert_eq!(
        gem_level_diffs(&removed, &base),
        [(DiffKind::Added, None, Some(20))]
    );

    // Reordering duplicate-named gems at different levels emits no diff.
    let mut reordered = base.clone();
    reordered.skill_sets[0].groups[0].gems.reverse();
    assert_eq!(compare_builds(&base, &reordered, None, None).skills, []);
    Ok(())
}

#[test]
fn skill_group_diff_ignores_label_and_gem_order_but_keeps_settings() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    let mut reordered = base.clone();
    reordered.skill_sets[0].groups[0].gems.reverse();
    assert_eq!(compare_builds(&base, &reordered, None, None).skills, []);

    reordered.skill_sets[0].groups[0].label = Some("Renamed".to_owned());
    assert_eq!(compare_builds(&base, &reordered, None, None).skills, []);

    // Every other group field affects calculations, so it keeps a `Changed` row.
    let edits: [fn(&mut SkillGroup); 6] = [
        |group| group.enabled = false,
        |group| group.imbued_support = Some("Added Fire Damage".to_owned()),
        |group| group.slot = Some("Weapon 1 Swap".to_owned()),
        |group| group.main_active_skill += 1,
        |group| group.group_count = Some(SkillCount::from(3)),
        |group| group.source = Some("Item:10:Skull Call".to_owned()),
    ];
    for edit in edits {
        let mut target = reordered.clone();
        edit(&mut target.skill_sets[0].groups[0]);
        let diff = compare_builds(&base, &target, None, None);
        assert_eq!(diff.skills.len(), 1);
        assert_eq!(diff.skills[0].kind, DiffKind::Changed);
        assert_eq!(diff.skills[0].gem_diffs, []);
    }

    let mut disabled = reordered;
    disabled.skill_sets[0].groups[0].enabled = false;
    let diff = compare_builds(&base, &disabled, None, None);
    assert_eq!(
        (diff.skills[0].base_enabled, diff.skills[0].target_enabled),
        (Some(true), Some(false))
    );
    Ok(())
}

#[test]
fn unascended_none_and_zero_ascend_class_id_are_equal() {
    let mut base = spec(&[10], &[]);
    base.ascend_class_id = None;
    let mut target = base.clone();
    target.ascend_class_id = Some(0);
    let diff = compare_tree_specs(&base, &target);
    assert!(!diff.ascendancy_changed);
    assert!(diff.is_empty());

    target.ascend_class_id = Some(1);
    let diff = compare_tree_specs(&base, &target);
    assert!(diff.ascendancy_changed);
    assert!(!diff.is_empty());
}

#[test]
fn item_identity_skips_separators_headers_and_unidentified_bases() -> Result<(), BuildXmlError> {
    let cases = [
        (
            "Rarity: UNIQUE\n--------\nHeadhunter\nLeather Belt\n--------\nItem Level: 80",
            Some("UNIQUE"),
            Some("Headhunter"),
            Some("Leather Belt"),
        ),
        (
            "Item Class: Rings\nRarity: Rare\nIron Ring\n--------\nItem Level: 80\nUnidentified",
            Some("RARE"),
            Some("Iron Ring"),
            Some("Iron Ring"),
        ),
        (
            "Rarity: RARE\nIron Ring\nItem Level: 80",
            Some("RARE"),
            Some("Iron Ring"),
            Some("Iron Ring"),
        ),
        (
            "Rarity: UNIQUE\nTabula Rasa\n{tags:life}+10 to maximum Life",
            Some("UNIQUE"),
            Some("Tabula Rasa"),
            Some("Tabula Rasa"),
        ),
    ];
    let base = parse(BASE_XML)?;
    for (text, rarity, name, base_name) in cases {
        let mut target = base.clone();
        push_raw_item(&mut target, 99, text);
        target.item_sets[0].slots.push(SlotAssignment {
            name: "Belt".to_owned(),
            item_id: 99,
            active: false,
            unmodeled: Unmodeled::default(),
        });
        let diff = compare_builds(&base, &target, None, None);
        let summary = diff
            .items
            .iter()
            .find(|slot| slot.slot == "Belt")
            .and_then(|slot| slot.target_summary.as_ref());
        assert_eq!(
            summary.map(|s| (
                s.rarity.as_deref(),
                s.name.as_deref(),
                s.base_name.as_deref()
            )),
            Some((rarity, name, base_name)),
            "{text}"
        );
    }
    Ok(())
}

#[test]
fn later_zero_item_id_clears_earlier_slot() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    let mut target = base.clone();
    target.item_sets[0].slots.push(SlotAssignment {
        name: "Gloves".to_owned(),
        item_id: 0,
        active: false,
        unmodeled: Unmodeled::default(),
    });
    let diff = compare_builds(&base, &target, None, None);
    assert_eq!(diff.items.len(), 1);
    assert_eq!(
        (diff.items[0].slot.as_str(), diff.items[0].kind),
        ("Gloves", DiffKind::Removed)
    );
    Ok(())
}

#[test]
fn slot_active_toggle_and_weapon_swap_are_diffed() -> Result<(), BuildXmlError> {
    let mut base = parse(BASE_XML)?;
    push_raw_item(&mut base, 3, "Rarity: MAGIC\nQuicksilver Flask");
    base.item_sets[0].slots.push(SlotAssignment {
        name: "Flask 1".to_owned(),
        item_id: 3,
        active: true,
        unmodeled: Unmodeled::default(),
    });

    let mut target = base.clone();
    target.item_sets[0].weapon_set = 2;
    for slot in &mut target.item_sets[0].slots {
        if slot.name == "Flask 1" {
            slot.active = false;
        }
    }

    let diff = compare_builds(&base, &target, None, None);
    assert_eq!((diff.weapon_set_base, diff.weapon_set_target), (1, 2));
    assert_eq!(diff.items.len(), 1);
    let flask = &diff.items[0];
    assert_eq!(
        (
            flask.slot.as_str(),
            flask.kind,
            flask.base_active,
            flask.target_active
        ),
        ("Flask 1", DiffKind::Changed, Some(true), Some(false))
    );
    assert!(
        !flask
            .target_summary
            .as_ref()
            .is_some_and(|s| s.raw_text_changed)
    );
    Ok(())
}

#[test]
fn tree_jewel_sockets_are_diffed_by_content() -> Result<(), BuildXmlError> {
    let jewel_a = "Rarity: UNIQUE\nWatcher's Eye\nPrismatic Jewel\n+10 to maximum Life";
    let jewel_b = "Rarity: UNIQUE\nWatcher's Eye\nPrismatic Jewel\n+20 to maximum Life";
    let mut base = parse(BASE_XML)?;
    push_raw_item(&mut base, 10, jewel_a);
    base.specs[0].sockets.insert(26725, 10);
    base.specs[0].sockets.insert(41263, 0);

    // Same jewel under a different item ID and empty socket 0 produce no diff.
    let mut same = base.clone();
    same.items.retain(|item| item.id != 10);
    push_raw_item(&mut same, 42, jewel_a);
    same.specs[0].sockets.insert(26725, 42);
    same.specs[0].sockets.remove(&41263);
    assert_eq!(compare_builds(&base, &same, None, None).items, []);

    // Edited jewel text and newly added socket jewel are both surfaced.
    let mut edited = base.clone();
    edited.items.retain(|item| item.id != 10);
    push_raw_item(&mut edited, 10, jewel_b);
    push_raw_item(&mut edited, 11, "Rarity: RARE\nDoom Eye\nCrimson Jewel");
    edited.specs[0].sockets.insert(41263, 11);
    let diff = compare_builds(&base, &edited, None, None);
    let slots: Vec<_> = diff
        .items
        .iter()
        .map(|slot| {
            (
                slot.slot.as_str(),
                slot.kind,
                slot.base_active,
                slot.target_active,
            )
        })
        .collect();
    assert_eq!(
        slots,
        [
            ("Jewel Socket 26725", DiffKind::Changed, None, None),
            ("Jewel Socket 41263", DiffKind::Added, None, None),
        ]
    );
    assert!(
        diff.items[0]
            .target_summary
            .as_ref()
            .is_some_and(|s| s.raw_text_changed && s.name.as_deref() == Some("Watcher's Eye"))
    );
    Ok(())
}

#[test]
fn config_input_normalizes_negative_zero() -> Result<(), BuildXmlError> {
    let neg_zero = ConfigInput::Number {
        name: "resistancePenalty".to_owned(),
        value: -0.0,
    };
    assert_eq!(neg_zero.value_text(), "0");

    let mut base = parse(BASE_XML)?;
    let mut target = base.clone();
    base.config_sets[0].inputs.push(neg_zero);
    target.config_sets[0].inputs.push(ConfigInput::Number {
        name: "resistancePenalty".to_owned(),
        value: 0.0,
    });
    assert_eq!(compare_builds(&base, &target, None, None).config, []);
    Ok(())
}

#[test]
fn out_of_range_and_empty_active_sets_fall_back_safely() -> Result<(), BuildXmlError> {
    let base = parse(BASE_XML)?;
    for active_spec in [0, 99] {
        let mut fallback = base.clone();
        fallback.active_spec = active_spec;
        fallback.active_item_set = 99;
        fallback.active_skill_set = 99;
        fallback.active_config_set = 99;
        let diff = compare_builds(&base, &fallback, None, None);
        assert!(diff.tree.is_empty());
        assert_eq!(diff.items, []);
        assert_eq!(diff.skills, []);
        assert_eq!(diff.config, []);
    }

    let mut empty = base.clone();
    empty.specs.clear();
    empty.item_sets.clear();
    empty.skill_sets.clear();
    empty.config_sets.clear();
    let diff = compare_builds(&base, &empty, None, None);
    assert_eq!(diff.tree.removed_nodes, [10, 20, 30]);
    assert_eq!(diff.items.len(), 2);
    assert_eq!(diff.skills.len(), 2);
    assert!(diff.config.iter().any(|row| row.key == "enemyLevel"));
    Ok(())
}
