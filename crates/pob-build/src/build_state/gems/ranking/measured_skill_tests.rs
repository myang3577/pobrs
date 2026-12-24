//! Tests for which skill a support gem is measured against: its own group when that group has
//! damage for the stat, and else the main skill of the build.

use std::path::Path;

use pob_core::Game;
use serde_json::json;

use super::tests::{gem_xml, rank, ranking_data_with, ranking_state};
use crate::build_state::gems::edits_tests::{active_gem, skill_xml, spell_skill, support_skill};
use crate::build_state::gems::group_detail::preview_tests::delta_of;
use crate::{BuildState, CancelToken, GameData, GemRankStat, SkillEditPreview};

type Failure = Box<dyn std::error::Error>;

/// Real `PoE` 1 build with a damage skill (`Arc`) as main skill and an aura (`Wrath`) in a second
/// group.
#[test]
fn real_poe1_aura_group_ranks_supports_against_main_skill() -> Result<(), Failure> {
    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let mut state = BuildState::new();
    state.load_game_data(GameData::load_from_dir(Game::Poe1, &data_dir)?);
    let xml = r#"<PathOfBuilding>
        <Build level="90" className="Witch" mainSocketGroup="1"/>
        <Tree activeSpec="1"><Spec treeVersion="3_30" classId="3" nodes="54447"/></Tree>
        <Skills activeSkillSet="1"><SkillSet id="1">
            <Skill enabled="true" includeInFullDPS="true">
                <Gem nameSpec="Arc" level="20" quality="0" enabled="true" count="1"/>
            </Skill>
            <Skill enabled="true" includeInFullDPS="false">
                <Gem nameSpec="Wrath" level="20" quality="0" enabled="true" count="1"/>
            </Skill>
        </SkillSet></Skills>
    </PathOfBuilding>"#;
    state.import_build(xml)?;

    let result = state
        .gem_ranking_snapshot(1, 1)?
        .compute(GemRankStat::CombinedDps, &CancelToken::new())?;
    let empower = result
        .entries
        .iter()
        .find(|entry| entry.name == "Empower")
        .ok_or("Empower is not ranked for Wrath")?;
    assert!(
        empower.delta.is_some_and(|delta| delta > 0.0),
        "expected positive Empower delta on Wrath group, got {empower:?}"
    );
    Ok(())
}

/// Synthetic build with `Firebolt` as main skill and a buff group `Zeal` with no damage of its own.
#[test]
fn buff_group_without_own_damage_ranks_supports_against_main_skill() -> Result<(), Failure> {
    let aura_mod = json!([{"name": "Damage", "mod_type": "MORE", "value": 20, "flags": 0,
        "keyword_flags": 0, "tags": [{"type": "GlobalEffect", "effectType": "Aura"}]}]);
    let game_data = ranking_data_with(|gems, skills| {
        gems.push(active_gem("Zeal", "Zeal"));
        let mut zeal = spell_skill("Zeal", 0.0, &["Aura", "Buff"], &aura_mod);
        zeal["skill_types"] = json!(["Spell", "Aura", "Buff"]);
        zeal["stat_sets"][0]["stat_keys"] = json!([]);
        zeal["stat_sets"][0]["levels"] =
            json!([{"stat_interpolation": [], "level": 1, "values": []}]);
        skills.push(zeal);

        let mut boost = active_gem("Aura Boost", "AuraBoost");
        boost["is_support"] = json!(true);
        boost["natural_max_level"] = json!(5);
        gems.push(boost);
        let mut boost_skill = support_skill("AuraBoost", "Aura");
        let effect_mod = json!({"name": "AuraEffect", "mod_type": "INC", "value": null, "flags": 0,
            "keyword_flags": 0, "tags": []});
        let stat_set = &mut boost_skill["stat_sets"][0];
        stat_set["stat_keys"] = json!(["support_aura_effect"]);
        stat_set["levels"] = json!([{"stat_interpolation": [], "level": 1, "values": [50.0]}]);
        stat_set["stat_map"] = json!({"support_aura_effect": {"groups": [], "mods": [effect_mod]}});
        skills.push(boost_skill);
    })?;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    let groups = format!(
        "<Skill enabled=\"true\" includeInFullDPS=\"true\">{}</Skill>\
         <Skill enabled=\"true\" includeInFullDPS=\"false\">{}</Skill>",
        gem_xml("Firebolt"),
        gem_xml("Zeal"),
    );
    state.import_build(&skill_xml(&groups, true))?;

    let result = rank(&state, 1, GemRankStat::CombinedDps)?;
    let boost = result
        .entries
        .iter()
        .find(|entry| entry.name == "Aura Boost")
        .ok_or("Aura Boost is not ranked for Zeal")?;
    // Firebolt = 100. With Zeal (+20% more) = 120. With 50% inc aura effect, Zeal gives +30% more
    // = 130 (+10).
    let delta = boost.delta.ok_or("Aura Boost has no delta")?;
    assert!((delta - 10.0).abs() < 1e-6, "got {boost:?}");

    // The choice preview measures the same skill and reports the same damage change.
    let preview = state.preview_skill_edit(SkillEditPreview::ChooseGem {
        group_index: 1,
        gem_index: 1,
        gem_id: "Gems/Aura Boost".to_owned(),
    })?;
    let preview_dps = delta_of(&preview, "TotalDPS")?;
    assert!((preview_dps - delta).abs() < 1e-6, "{preview:?}");
    Ok(())
}

#[test]
fn support_choice_preview_matches_ranking_for_a_non_main_damage_group() -> Result<(), Failure> {
    // Group 0 (main skill): Firebolt (100 DPS). Group 1: BigBolt (250 DPS).
    let state = ranking_state(&[])?;
    let ranked = rank(&state, 1, GemRankStat::CombinedDps)?;
    let added_fire = ranked
        .entries
        .iter()
        .find(|entry| entry.name == "Added Fire")
        .ok_or("Added Fire is not ranked")?;
    let ranked_delta = added_fire.delta.ok_or("Added Fire has no delta")?;
    assert!((ranked_delta - 50.0).abs() < 1e-6, "{added_fire:?}");

    let preview = state.preview_skill_edit(SkillEditPreview::ChooseGem {
        group_index: 1,
        gem_index: 1,
        gem_id: added_fire.gem_id.clone(),
    })?;
    let preview_dps = delta_of(&preview, "TotalDPS")?;
    assert!((preview_dps - ranked_delta).abs() < 1e-6, "{preview:?}");
    Ok(())
}

#[test]
fn non_main_group_batch_caches_only_stats_that_measure_the_same_skill() -> Result<(), Failure> {
    // Group 0 (main skill): Firebolt (100 DPS, in FullDPS).
    // Group 1: BigBolt (250 DPS, disabled and not in FullDPS).
    let mut state = ranking_state(&[])?;
    let combined = state.rank_gems(1, 1, GemRankStat::CombinedDps, &CancelToken::new())?;
    let added = combined
        .entries
        .iter()
        .find(|entry| entry.name == "Added Fire")
        .ok_or("Added Fire is not ranked")?;
    assert!((added.delta.ok_or("no delta")? - 50.0).abs() < 1e-6);

    // HitDps also measures BigBolt (> 0), so the batch cached it.
    assert!(
        state
            .cached_gem_ranking(1, 1, GemRankStat::HitDps)?
            .is_some()
    );
    // FullDps and Ehp measure the build's main skill, not BigBolt, so they were not cached from
    // the BigBolt batch.
    assert_eq!(state.cached_gem_ranking(1, 1, GemRankStat::FullDps)?, None);
    assert_eq!(state.cached_gem_ranking(1, 1, GemRankStat::Ehp)?, None);
    Ok(())
}
