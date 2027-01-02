use std::collections::HashMap;

use pob_build::{
    AddImplicitRequest, AffixType, CorruptItemRequest, CorruptModOption, CorruptMode,
    CorruptRollRangeEdit, CorruptRollRangeLine, CorruptSourceOptions, EnchantmentSkillGroup,
    EnchantmentSourceEntry, ImplicitGroupOption, ImplicitModOption, ImplicitSourceId,
    ImplicitSourceOptions, ItemAffixPreviews, ItemCorruptOptions, ItemEnchantmentCatalog,
    TaggedModLine, item_craft_state,
};
use pob_core::Game;
use pob_core::build_xml::RawItem;

use super::corrupt::{
    active_source, corrupt_request, roll_label, roll_step, slot_label, slot_options, takes_downside,
};
use super::enchant::{EnchantChoice, EnchantSelection, pick_line, preview_lines};
use super::implicit::{group_key, implicit_request, pick_group, preview_ids, sort_groups};
use super::{ItemDialogButton, ModPreviews, dialog_buttons, sort_by_score};

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

fn source(id: &str, label: &str, lines: &[&str]) -> EnchantmentSourceEntry {
    EnchantmentSourceEntry {
        source_id: id.to_owned(),
        label: label.to_owned(),
        lines: strings(lines),
    }
}

fn helmet_catalog() -> ItemEnchantmentCatalog {
    ItemEnchantmentCatalog {
        skills: vec![
            EnchantmentSkillGroup {
                skill: "Arc".to_owned(),
                used_in_build: false,
                sources: vec![source(
                    "ENDGAME",
                    "Eternal Labyrinth",
                    &["15% increased Arc Damage"],
                )],
            },
            EnchantmentSkillGroup {
                skill: "Fireball".to_owned(),
                used_in_build: true,
                sources: vec![
                    source(
                        "ENDGAME",
                        "Eternal Labyrinth",
                        &["40% increased Fireball Damage"],
                    ),
                    source(
                        "MERCILESS",
                        "Merciless Labyrinth",
                        &["25% increased Fireball Damage"],
                    ),
                ],
            },
        ],
        sources: Vec::new(),
    }
}

fn skill_names(selection: &EnchantSelection<'_>) -> Vec<String> {
    selection
        .skills
        .iter()
        .map(|entry| entry.skill.clone())
        .collect()
}

#[test]
fn helmet_enchantments_list_the_build_skills_until_all_skills_is_on() {
    let catalog = helmet_catalog();
    let mut choice = EnchantChoice::default();
    let selection = EnchantSelection::new(&catalog, &choice);
    assert!(selection.has_skills && selection.has_used_skills && !selection.all_skills);
    assert_eq!(skill_names(&selection), ["Fireball"]);

    choice.all_skills = true;
    let selection = EnchantSelection::new(&catalog, &choice);
    assert_eq!(skill_names(&selection), ["Arc", "Fireball"]);
    assert_eq!(
        selection.skill.map(|entry| entry.skill.as_str()),
        Some("Arc")
    );

    choice.skill = "Fireball".to_owned();
    choice.source = "MERCILESS".to_owned();
    let selection = EnchantSelection::new(&catalog, &choice);
    assert_eq!(selection.lines(), ["25% increased Fireball Damage"]);
}

#[test]
fn other_items_list_their_sources_without_skills() {
    let catalog = ItemEnchantmentCatalog {
        skills: Vec::new(),
        sources: vec![source("HARVEST", "Harvest", &["a", "b"])],
    };
    let selection = EnchantSelection::new(&catalog, &EnchantChoice::default());
    assert!(!selection.has_skills && selection.all_skills);
    assert_eq!(selection.lines(), ["a", "b"]);
    let lines = strings(&["a", "b"]);
    assert_eq!(pick_line(&lines, "b").map(String::as_str), Some("b"));
    assert_eq!(pick_line(&lines, "gone").map(String::as_str), Some("a"));
    assert_eq!(preview_lines(&lines, "b", false), ["b"]);
    assert_eq!(preview_lines(&lines, "b", true), ["a", "b"]);
}

fn corrupt_mod(id: &str, group: &str) -> CorruptModOption {
    CorruptModOption {
        id: id.to_owned(),
        group: group.to_owned(),
        families: Vec::new(),
        affix_type: AffixType::Corrupted,
        label: id.to_owned(),
        lines: vec![id.to_owned()],
        level: 1,
    }
}

fn corrupt_options() -> ItemCorruptOptions {
    ItemCorruptOptions {
        can_roll_ranges: true,
        default_source: "Corrupted".to_owned(),
        sources: vec![
            CorruptSourceOptions {
                source: "Corrupted".to_owned(),
                slot_count: 2,
                mods: vec![
                    corrupt_mod("Life1", "Life"),
                    corrupt_mod("Life2", "Life"),
                    corrupt_mod("Res1", "Res"),
                ],
                downside_mods: Vec::new(),
                implicits_locked: false,
            },
            CorruptSourceOptions {
                source: "Scourge".to_owned(),
                slot_count: 4,
                mods: vec![corrupt_mod("Up1", "Str")],
                downside_mods: vec![corrupt_mod("Down1", "NegFire")],
                implicits_locked: false,
            },
        ],
        roll_ranges: vec![CorruptRollRangeLine {
            explicit_index: 0,
            current: 1.0,
            labels: (0..45).map(|step| format!("step {step}")).collect(),
        }],
    }
}

fn ids(options: &[&CorruptModOption]) -> Vec<String> {
    options.iter().map(|entry| entry.id.clone()).collect()
}

#[test]
fn a_chosen_corrupted_implicit_excludes_its_group_from_the_other_slot() {
    let options = corrupt_options();
    let corrupted = active_source(&options, "");
    assert_eq!(
        corrupted.map(|entry| entry.source.as_str()),
        Some("Corrupted")
    );
    let Some(corrupted) = corrupted else {
        return;
    };
    let selections = strings(&["Life1"]);
    assert_eq!(
        ids(&slot_options(corrupted, 1, &corrupted.mods, &selections)),
        ["Res1"]
    );
    assert_eq!(
        ids(&slot_options(corrupted, 0, &corrupted.mods, &selections)),
        ["Life1", "Life2", "Res1"]
    );
    let selections = strings(&["Life1", "Res1"]);
    let request = corrupt_request(
        &options,
        Some(corrupted),
        CorruptMode::Implicits,
        &HashMap::new(),
        &selections,
    );
    assert_eq!(
        request,
        CorruptItemRequest {
            mode: CorruptMode::Implicits,
            source: Some("Corrupted".to_owned()),
            affix_ids: selections,
            roll_ranges: Vec::new(),
        }
    );
}

#[test]
fn only_corrupted_modifiers_exclude_their_families_from_the_other_slot() {
    let with_family = |id: &str| CorruptModOption {
        families: strings(&["Resistance"]),
        ..corrupt_mod(id, id)
    };
    for (source, offered) in [
        ("Corrupted", vec!["Life1"]),
        ("Glimpse of Chaos", vec!["Cold1", "Life1"]),
    ] {
        let source = CorruptSourceOptions {
            source: source.to_owned(),
            slot_count: 2,
            mods: vec![
                with_family("Fire1"),
                with_family("Cold1"),
                corrupt_mod("Life1", "Life"),
            ],
            downside_mods: Vec::new(),
            implicits_locked: false,
        };
        assert_eq!(
            ids(&slot_options(
                &source,
                1,
                &source.mods,
                &strings(&["Fire1"])
            )),
            offered
        );
        // The selected modifier stays, also when the other slot has its family.
        assert!(
            ids(&slot_options(
                &source,
                1,
                &source.mods,
                &strings(&["Fire1", "Cold1"])
            ))
            .contains(&"Cold1".to_owned())
        );
    }
}

#[test]
fn scourge_slots_after_the_second_take_downsides() {
    let options = corrupt_options();
    let Some(scourge) = active_source(&options, "Scourge") else {
        return;
    };
    assert_eq!(
        (0..4)
            .map(|index| takes_downside(scourge, index))
            .collect::<Vec<_>>(),
        [false, false, true, true]
    );
    let selections = strings(&["", "", "Down1"]);
    assert_eq!(
        ids(&slot_options(
            scourge,
            3,
            &scourge.downside_mods,
            &selections
        )),
        Vec::<String>::new()
    );
    assert_eq!(
        ids(&slot_options(scourge, 1, &scourge.mods, &selections)),
        ["Up1"]
    );
    let request = corrupt_request(
        &options,
        Some(scourge),
        CorruptMode::Implicits,
        &HashMap::new(),
        &selections,
    );
    assert_eq!(request.affix_ids, strings(&["", "", "Down1", ""]));
}

#[test]
fn roll_ranges_send_the_chosen_multiplier_of_each_line() {
    let options = corrupt_options();
    let line = &options.roll_ranges[0];
    let request = corrupt_request(
        &options,
        None,
        CorruptMode::RollRanges,
        &HashMap::from([(0, 1.22)]),
        &[],
    );
    assert_eq!(
        request.roll_ranges,
        [CorruptRollRangeEdit {
            explicit_index: 0,
            value: 1.22
        }]
    );
    assert_eq!(request.source, None);
    assert_eq!(
        [
            roll_step(0.5),
            roll_step(1.0),
            roll_step(1.22),
            roll_step(f64::NAN)
        ],
        [78, 100, 122, 78]
    );
    assert_eq!(roll_label(line, 1.22), "step 44");
    assert_eq!(roll_label(line, 0.78), "step 0");
}

#[test]
fn corrupt_slot_labels_follow_the_game() {
    assert_eq!(slot_label(Game::Poe1, 0, 1), "Implicit:");
    assert_eq!(slot_label(Game::Poe1, 1, 2), "Implicit #2:");
    assert_eq!(slot_label(Game::Poe2, 0, 1), "Enchant #1:");
}

fn implicit_mod(id: &str, title: Option<&str>) -> ImplicitModOption {
    ImplicitModOption {
        id: id.to_owned(),
        label: id.to_owned(),
        lines: vec![id.to_owned()],
        unique_title: title.map(str::to_owned),
    }
}

fn exarch() -> ImplicitSourceOptions {
    ImplicitSourceOptions {
        id: ImplicitSourceId::Exarch,
        label: "Searing Exarch".to_owned(),
        groups: vec![
            ImplicitGroupOption {
                label: "+#% to Fire Resistance".to_owned(),
                mods: vec![
                    implicit_mod("ExarchFire1", None),
                    implicit_mod("ExarchFire2", None),
                ],
            },
            ImplicitGroupOption {
                label: "+# to Strength".to_owned(),
                mods: vec![implicit_mod("ExarchStr1", None)],
            },
        ],
    }
}

#[test]
fn add_implicit_requests_name_their_source() {
    let modifier = implicit_mod("ExarchFire2", None);
    assert_eq!(
        implicit_request(ImplicitSourceId::Exarch, Some(&modifier), ""),
        Some(AddImplicitRequest::Exarch {
            mod_id: "ExarchFire2".to_owned()
        })
    );
    assert_eq!(
        implicit_request(ImplicitSourceId::Custom, None, "  +10 to all Attributes "),
        Some(AddImplicitRequest::Custom {
            text: "+10 to all Attributes".to_owned()
        })
    );
    assert_eq!(implicit_request(ImplicitSourceId::Custom, None, "  "), None);
    assert_eq!(implicit_request(ImplicitSourceId::Eater, None, ""), None);
}

#[test]
fn vestigial_groups_of_the_same_label_have_their_own_keys() {
    let groups = vec![
        ImplicitGroupOption {
            label: "Rampage".to_owned(),
            mods: vec![implicit_mod("RampageShadows", Some("Shadows and Dust"))],
        },
        ImplicitGroupOption {
            label: "Rampage".to_owned(),
            mods: vec![implicit_mod("RampageFlesh", Some("Flesh and Spirit"))],
        },
    ];
    assert_eq!(
        groups.iter().map(group_key).collect::<Vec<_>>(),
        ["RampageShadows", "RampageFlesh"]
    );
    let picked = pick_group(&groups, "RampageFlesh").and_then(|g| g.mods[0].unique_title.clone());
    assert_eq!(picked.as_deref(), Some("Flesh and Spirit"));
}

#[test]
fn sorting_ranks_implicit_groups_by_their_best_modifier() {
    let source = exarch();
    assert_eq!(
        preview_ids(&source, "ExarchFire1", "ExarchFire2", false),
        ["ExarchFire2"]
    );
    assert_eq!(
        preview_ids(&source, "", "", true),
        ["ExarchFire1", "ExarchFire2", "ExarchStr1"]
    );
    let scores = HashMap::from([("ExarchFire2", 5.0), ("ExarchStr1", 9.0)]);
    let sorted = sort_groups(&source.groups, |id| {
        scores.get(id).copied().unwrap_or(f64::NEG_INFINITY)
    });
    let order: Vec<Vec<&str>> = sorted
        .iter()
        .map(|group| group.mods.iter().map(|entry| entry.id.as_str()).collect())
        .collect();
    assert_eq!(
        order,
        [vec!["ExarchStr1"], vec!["ExarchFire2", "ExarchFire1"]]
    );
}

#[test]
fn previews_score_each_candidate_by_the_change_of_its_text() {
    let keys = strings(&["a", "b", "c"]);
    let previews = ModPreviews::new(
        &keys,
        ItemAffixPreviews {
            slot: Some("Helmet".to_owned()),
            base: "A".to_owned(),
            texts: vec![Some("A".to_owned()), None, Some("A".to_owned())],
        },
    );
    assert_eq!(previews.text("a"), Some("A"));
    assert_eq!(previews.text("b"), None);
    assert_eq!(previews.texts_of(&keys), ["A"]);
    let changes = HashMap::from([("A".to_owned(), Some(3.0))]);
    let mut sorted = strings(&["b", "a", "c"]);
    sort_by_score(&mut sorted, |key| previews.score(key, &changes));
    assert_eq!(sorted, ["a", "c", "b"]);
}

#[test]
fn the_dialog_row_follows_the_item_capabilities() {
    let raw = RawItem {
        text: "Rarity: RARE\nDoom Crown\nHubris Circlet".to_owned(),
        ..RawItem::default()
    };
    let mut state = item_craft_state(Game::Poe1, &raw);
    state.enchant_slots = 2;
    state.can_corrupt = true;
    state.can_add_implicit = false;
    state.mods.clear();
    assert_eq!(
        dialog_buttons(&state),
        [ItemDialogButton::Enchant(0), ItemDialogButton::Corrupt]
    );
    state.mods.push(TaggedModLine {
        tag: "enchant".to_owned(),
        text: "40% increased Fireball Damage".to_owned(),
    });
    state.can_corrupt = false;
    state.can_add_implicit = true;
    let buttons = dialog_buttons(&state);
    assert_eq!(
        buttons.iter().map(|b| b.label()).collect::<Vec<_>>(),
        [
            "Change enchantment...",
            "Change enchantment 2...",
            "Add implicit..."
        ]
    );
    state.enchant_slots = 0;
    state.can_add_implicit = false;
    assert_eq!(dialog_buttons(&state), Vec::<ItemDialogButton>::new());
    state.anoint_slots = 2;
    state.can_corrupt = true;
    assert_eq!(
        dialog_buttons(&state),
        [ItemDialogButton::Anoint(0), ItemDialogButton::Corrupt]
    );
    state.anoints.push("Heart of Ice".to_owned());
    let labels: Vec<String> = dialog_buttons(&state).iter().map(|b| b.label()).collect();
    assert_eq!(labels, ["Anoint...", "Anoint 2...", "Corrupt..."]);
}
