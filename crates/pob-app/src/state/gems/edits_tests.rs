//! Tests for gem and skill group calculation control edits, evaluation, and undo/redo.

use pob_core::Game;
use serde_json::json;

use super::{GemUpdate, PatchField, SkillGroupUpdate};
use crate::edit_tests::{doc, state_with};
use crate::tests::bundle;
use crate::{AppError, AppState, evaluate_build};

type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(in crate::state) fn spell_skill(
    id: &str,
    damage: f64,
    extra_types: &[&str],
    base_mods: &serde_json::Value,
) -> serde_json::Value {
    let mut types = vec!["Spell", "Damage", "Hit"];
    types.extend_from_slice(extra_types);
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id,
        "name": id,
        "is_support": false,
        "cast_time": 1.0,
        "skill_types": types,
        "require_skill_types": [],
        "add_skill_types": [],
        "exclude_skill_types": [],
        "base_mods": base_mods,
        "levels": [{
            "level": 1,
            "level_requirement": 1,
            "crit_chance": 0.0,
            "damage_effectiveness": 1.0,
            "base_multiplier": null,
            "attack_speed_multiplier": null,
            "cooldown": null,
            "stored_uses": null,
            "stat_interpolation": [],
            "cost": {},
            "reservation": {},
        }],
        "stat_sets": [{
            "stat_map": {},
            "label": null,
            "base_flags": ["spell"],
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "stat_keys": ["spell_minimum_base_fire_damage", "spell_maximum_base_fire_damage"],
            "constant_stats": [],
            "levels": [{"stat_interpolation": [], "level": 1, "values": [damage, damage]}],
        }],
    })
}

/// Support without stats for skills of the type `require`.
pub(in crate::state) fn support_skill(id: &str, require: &str) -> serde_json::Value {
    let mut skill = spell_skill(id, 0.0, &[], &json!([]));
    skill["is_support"] = json!(true);
    skill["skill_types"] = json!([]);
    skill["require_skill_types"] = json!([require]);
    skill
}

pub(in crate::state) fn active_gem(name: &str, skill_id: &str) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [],
        "id": format!("Gems/{name}"),
        "name": name,
        "granted_effect_id": skill_id,
        "tags": ["spell", "fire"],
        "req_str": 0,
        "req_dex": 0,
        "req_int": 0,
        "natural_max_level": 20,
        "is_support": false,
    })
}

pub(super) fn skill_xml(groups: &str, zero_fire_res: bool) -> String {
    let cfg = if zero_fire_res {
        r#"<Config><Input name="enemyFireResist" number="0"/></Config>"#
    } else {
        ""
    };
    format!(
        r#"<PathOfBuilding><Build level="30" className="Marauder" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">{groups}</SkillSet></Skills>{cfg}</PathOfBuilding>"#
    )
}

pub(super) fn eval_stat(state: &AppState, stat: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let build = doc(state)?;
    let bundle = state.bundle(build.game).ok_or("missing bundle")?;
    Ok(evaluate_build(build, bundle)?.stat(stat).unwrap_or(0.0))
}

fn calc_state(groups: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let mut game_bundle = bundle(Game::Poe1)?;
    let empty_mods = json!([]);
    let mine_mods = json!([
        {"name": "Damage", "mod_type": "INC", "value": 20.0, "flags": 0, "keyword_flags": 0,
         "tags": [{"type": "Multiplier", "var": "ActiveMineCount"}]}
    ]);
    let stage_mods = json!([
        {"name": "Multiplier:StageSpellMaxStages", "mod_type": "BASE", "value": 10.0,
         "flags": 0, "keyword_flags": 0, "tags": []},
        {"name": "Damage", "mod_type": "MORE", "value": 100.0, "flags": 0, "keyword_flags": 0,
         "tags": [{"type": "Multiplier", "var": "StageSpellStageAfterFirst"}]}
    ]);
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1",
        "upstream_commit": "test",
        "bases": [],
        "gems": [
            active_gem("Firebolt", "Firebolt"),
            active_gem("BigBolt", "BigBolt"),
            active_gem("MineSpell", "MineSpell"),
            active_gem("StageSpell", "StageSpell"),
        ],
        "skills": [
            spell_skill("Firebolt", 100.0, &[], &empty_mods),
            spell_skill("BigBolt", 250.0, &[], &empty_mods),
            spell_skill("MineSpell", 100.0, &["RemoteMined"], &mine_mods),
            spell_skill("StageSpell", 100.0, &[], &stage_mods),
        ],
    })))?;
    let mut state = state_with(&skill_xml(groups, true))?;
    state.load_bundle(game_bundle);
    Ok(state)
}

#[test]
fn gem_count_and_group_count_scale_full_dps_and_undo_redo() -> TestResult {
    let mut state = calc_state(
        r#"<Skill enabled="true" includeInFullDPS="true" mainActiveSkill="1">
          <Gem nameSpec="Firebolt" skillId="Firebolt" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
    )?;
    assert!((eval_stat(&state, "FullDPS")? - 100.0).abs() < 1e-6);

    state.update_gem(
        0,
        0,
        GemUpdate {
            count: Some(3),
            ..GemUpdate::default()
        },
    )?;
    assert!((eval_stat(&state, "FullDPS")? - 300.0).abs() < 1e-6);

    state.update_skill_group(
        0,
        SkillGroupUpdate {
            group_count: PatchField::Set(5),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert!((eval_stat(&state, "FullDPS")? - 500.0).abs() < 1e-6);

    // Clearing group_count restores per-gem count (3).
    state.update_skill_group(
        0,
        SkillGroupUpdate {
            group_count: PatchField::Clear,
            ..SkillGroupUpdate::default()
        },
    )?;
    assert!((eval_stat(&state, "FullDPS")? - 300.0).abs() < 1e-6);

    // Zero gem count contributes zero Full DPS.
    state.update_gem(
        0,
        0,
        GemUpdate {
            count: Some(0),
            ..GemUpdate::default()
        },
    )?;
    assert!(eval_stat(&state, "FullDPS")?.abs() < 1e-6);

    state.undo()?;
    assert!((eval_stat(&state, "FullDPS")? - 300.0).abs() < 1e-6);
    state.undo()?;
    assert!((eval_stat(&state, "FullDPS")? - 500.0).abs() < 1e-6);
    state.redo()?;
    assert!((eval_stat(&state, "FullDPS")? - 300.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn mine_and_stage_counts_change_calculated_damage_and_undo() -> TestResult {
    let mut state = calc_state(
        r#"<Skill enabled="true" mainActiveSkill="1">
          <Gem nameSpec="MineSpell" skillId="MineSpell" level="1" quality="0" enabled="true" count="1"/>
          <Gem nameSpec="StageSpell" skillId="StageSpell" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
    )?;
    assert!((eval_stat(&state, "AverageHit")? - 100.0).abs() < 1e-6);

    state.update_gem(
        0,
        0,
        GemUpdate {
            skill_mine_count: PatchField::Set(5),
            ..GemUpdate::default()
        },
    )?;
    // 5 active mines * 20% increased = 100% increased -> 200.
    assert!((eval_stat(&state, "AverageHit")? - 200.0).abs() < 1e-6);

    state.update_gem(
        0,
        0,
        GemUpdate {
            skill_mine_count: PatchField::Clear,
            ..GemUpdate::default()
        },
    )?;
    assert!((eval_stat(&state, "AverageHit")? - 100.0).abs() < 1e-6);
    state.undo()?;
    assert_eq!(
        doc(&state)?.skill_sets[0].groups[0].gems[0].skill_mine_count,
        Some(5)
    );

    // Switch main active skill to StageSpell (2nd active gem).
    state.update_skill_group(
        0,
        SkillGroupUpdate {
            main_active_skill: Some(2),
            ..SkillGroupUpdate::default()
        },
    )?;
    // Default unset stage count uses max stages (10 => 9 after first => +900% more => 1000).
    assert!((eval_stat(&state, "AverageHit")? - 1000.0).abs() < 1e-6);

    state.update_gem(
        0,
        1,
        GemUpdate {
            skill_stage_count: PatchField::Set(3),
            ..GemUpdate::default()
        },
    )?;
    // 3 stages => 2 after first => +200% more => 300.
    assert!((eval_stat(&state, "AverageHit")? - 300.0).abs() < 1e-6);

    state.update_gem(
        0,
        1,
        GemUpdate {
            skill_stage_count: PatchField::Clear,
            ..GemUpdate::default()
        },
    )?;
    assert!((eval_stat(&state, "AverageHit")? - 1000.0).abs() < 1e-6);
    state.undo()?;
    assert_eq!(
        doc(&state)?.skill_sets[0].groups[0].gems[1].skill_stage_count,
        Some(3)
    );
    Ok(())
}

#[test]
fn main_active_skill_and_slot_update_calculations_and_export_xml() -> TestResult {
    let mut state = calc_state(
        r#"<Skill enabled="true" includeInFullDPS="true" mainActiveSkill="1" slot="Weapon 1" label="Old">
          <Gem nameSpec="Firebolt" skillId="Firebolt" level="1" quality="0" enabled="true" count="1"/>
          <Gem nameSpec="BigBolt" skillId="BigBolt" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
    )?;
    assert!((eval_stat(&state, "TotalDPS")? - 100.0).abs() < 1e-6);

    state.update_skill_group(
        0,
        SkillGroupUpdate {
            label: PatchField::Set("  Bossing  ".to_owned()),
            main_active_skill: Some(2),
            group_count: PatchField::Set(2),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert!((eval_stat(&state, "TotalDPS")? - 250.0).abs() < 1e-6);
    assert_eq!(
        doc(&state)?.skill_sets[0].groups[0].label.as_deref(),
        Some("Bossing")
    );

    let exported = state.export_build_xml()?;
    assert!(exported.contains(r#"label="Bossing""#), "{exported}");
    assert!(exported.contains(r#"mainActiveSkill="2""#), "{exported}");
    assert!(exported.contains(r#"groupCount="2""#), "{exported}");

    // The main group counts in Full DPS in either weapon set (`CalcSetup.lua:1825`).
    let full_dps = eval_stat(&state, "FullDPS")?;
    assert!(full_dps > 0.0);
    state.update_skill_group(
        0,
        SkillGroupUpdate {
            slot: PatchField::Set("Weapon 1 Swap".to_owned()),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert_eq!(
        doc(&state)?.skill_sets[0].groups[0].slot.as_deref(),
        Some("Weapon 1 Swap")
    );
    assert!((eval_stat(&state, "FullDPS")? - full_dps).abs() < 1e-6);

    state.undo()?;
    assert_eq!(
        doc(&state)?.skill_sets[0].groups[0].slot.as_deref(),
        Some("Weapon 1")
    );
    assert!(eval_stat(&state, "FullDPS")? > 0.0);
    Ok(())
}

#[test]
fn slot_change_manages_imbued_support_and_rejects_item_group_slot_changes() -> TestResult {
    let groups = r#"
        <Skill enabled="true" slot="Helmet" imbuedSupport="Arrogance Support"/>
        <Skill enabled="true" slot="Boots" imbuedSupport="Enlighten Support"/>
        <Skill enabled="true" slot="Body Armour" source="Item:3:Chest"/>"#;
    let mut state = state_with(&skill_xml(groups, false))?;

    // Moving to an unoccupied slot keeps imbued_support.
    state.update_skill_group(
        0,
        SkillGroupUpdate {
            slot: PatchField::Set("Gloves".to_owned()),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert_eq!(
        doc(&state)?.skill_sets[0].groups[0]
            .imbued_support
            .as_deref(),
        Some("Arrogance Support")
    );

    // Moving to a slot already holding an imbued support clears it.
    state.update_skill_group(
        0,
        SkillGroupUpdate {
            slot: PatchField::Set("Boots".to_owned()),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert_eq!(doc(&state)?.skill_sets[0].groups[0].imbued_support, None);

    // Clearing slot clears imbued support on the second group too.
    state.update_skill_group(
        1,
        SkillGroupUpdate {
            slot: PatchField::Clear,
            ..SkillGroupUpdate::default()
        },
    )?;
    assert_eq!(doc(&state)?.skill_sets[0].groups[1].slot, None);
    assert_eq!(doc(&state)?.skill_sets[0].groups[1].imbued_support, None);

    // Item-generated group cannot change its slot, but can change its label and group_count.
    assert!(matches!(
        state.update_skill_group(
            2,
            SkillGroupUpdate {
                slot: PatchField::Set("Helmet".to_owned()),
                ..SkillGroupUpdate::default()
            }
        ),
        Err(AppError::InvalidInput(_))
    ));
    state.update_skill_group(
        2,
        SkillGroupUpdate {
            label: PatchField::Set("Chest Skill".to_owned()),
            group_count: PatchField::Set(2),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert_eq!(
        doc(&state)?.skill_sets[0].groups[2].label.as_deref(),
        Some("Chest Skill")
    );
    Ok(())
}

#[test]
fn updates_validate_bounds_and_deserialize_patch_fields() -> TestResult {
    let mut state = state_with(&skill_xml(
        r#"<Skill enabled="true"><Gem nameSpec="Cleave" enabled="true"/></Skill>"#,
        false,
    ))?;

    for bad_gem in [
        GemUpdate::default(),
        GemUpdate {
            count: Some(1000),
            ..GemUpdate::default()
        },
        GemUpdate {
            skill_mine_count: PatchField::Set(1000),
            ..GemUpdate::default()
        },
        GemUpdate {
            skill_stage_count: PatchField::Set(1000),
            ..GemUpdate::default()
        },
    ] {
        assert!(matches!(
            state.update_gem(0, 0, bad_gem),
            Err(AppError::InvalidInput(_))
        ));
    }

    for bad_group in [
        SkillGroupUpdate::default(),
        SkillGroupUpdate {
            group_count: PatchField::Set(1000),
            ..SkillGroupUpdate::default()
        },
        SkillGroupUpdate {
            main_active_skill: Some(0),
            ..SkillGroupUpdate::default()
        },
    ] {
        assert!(matches!(
            state.update_skill_group(0, bad_group),
            Err(AppError::InvalidInput(_))
        ));
    }
    assert!(matches!(
        state.update_skill_group(
            9,
            SkillGroupUpdate {
                label: PatchField::Set("X".to_owned()),
                ..SkillGroupUpdate::default()
            }
        ),
        Err(AppError::NotFound(_))
    ));

    let gem_patch: GemUpdate = serde_json::from_value(json!({
        "count": 4,
        "skillMineCount": null,
        "skillStageCount": 6
    }))?;
    assert_eq!(gem_patch.level, None);
    assert_eq!(gem_patch.count, Some(4));
    assert_eq!(gem_patch.skill_mine_count, PatchField::Clear);
    assert_eq!(gem_patch.skill_stage_count, PatchField::Set(6));

    let group_patch: SkillGroupUpdate = serde_json::from_value(json!({
        "label": null,
        "groupCount": 3,
        "mainActiveSkill": 2
    }))?;
    assert_eq!(group_patch.label, PatchField::Clear);
    assert_eq!(group_patch.slot, PatchField::Keep);
    assert_eq!(group_patch.group_count, PatchField::Set(3));
    assert_eq!(group_patch.main_active_skill, Some(2));
    Ok(())
}
