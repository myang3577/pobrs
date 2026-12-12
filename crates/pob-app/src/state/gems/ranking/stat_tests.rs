//! Tests for the stats that a gem ranking compares.

use serde_json::{Value, json};

use super::stat::read_resolved;
use super::stat_deltas;
use super::tests::{gem_xml, rank, ranking_bundle, ranking_bundle_with};
use crate::state::gems::edits_tests::{active_gem, eval_stat, skill_xml, spell_skill};
use crate::{AppState, GemPick, GemRankStat, UnifiedCalcOutput};

type Failure = Box<dyn std::error::Error>;

#[test]
fn stats_serialize_in_snake_case() -> Result<(), Failure> {
    let names: Vec<Value> = GemRankStat::ALL
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()?;
    assert_eq!(
        names,
        [
            "combined_dps",
            "hit_dps",
            "full_dps",
            "average_hit",
            "dot",
            "bleed",
            "ignite",
            "poison",
            "ehp",
            "max_hit"
        ]
        .map(Value::from)
    );
    Ok(())
}

#[test]
fn zero_subnormal_and_negative_zero_deltas_stay_finite_and_normalized() -> Result<(), Failure> {
    let (zero_delta, zero_rel) = stat_deltas(0.0, 50.0).ok_or("expected finite delta")?;
    assert_eq!((zero_delta, zero_rel), (50.0, 0.0));
    let (_, neg_rel) = stat_deltas(-10.0, 5.0).ok_or("expected finite delta")?;
    assert_eq!(neg_rel, 0.0);
    let (huge_delta, subnormal_rel) =
        stat_deltas(f64::from_bits(1), 1e300).ok_or("expected finite delta")?;
    assert!(huge_delta.is_finite() && subnormal_rel == 0.0);
    let (norm_delta, norm_rel) = stat_deltas(0.0, -0.0).ok_or("expected finite delta")?;
    assert!(norm_delta == 0.0 && !norm_delta.is_sign_negative());
    assert_eq!(norm_rel.to_bits(), 0.0_f64.to_bits());
    // End-to-end zero baseline on a build where no group is in FullDPS.
    let mut state = AppState::new();
    state.load_bundle(ranking_bundle()?);
    let groups = format!(
        "<Skill enabled=\"true\" includeInFullDPS=\"false\">{}</Skill>",
        gem_xml("Firebolt")
    );
    state.import_build(&skill_xml(&groups, true))?;
    let full = rank(&state, 0, GemRankStat::FullDps)?;
    assert_eq!(full.baseline_value.to_bits(), 0.0_f64.to_bits());
    assert_ne!(full.entries, []);
    assert!(full.entries.iter().all(|e| {
        e.delta.to_bits() == 0.0_f64.to_bits() && e.relative_delta.to_bits() == 0.0_f64.to_bits()
    }));
    Ok(())
}

#[test]
fn fallback_stat_keys_stay_locked_to_the_baseline_key() {
    let output = |pairs: &[(&str, f64)]| {
        let mut out = UnifiedCalcOutput::poe1_stats([]);
        out.stats = pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect();
        out
    };
    // Baseline uses fallback keys (`PhysicalMaximumHitTaken`, `TotalDPS`). Candidates that add
    // primary keys still read the locked fallback keys.
    let base_fallback = output(&[
        ("PhysicalMaximumHitTaken", 1000.0),
        ("TotalDPS", 200.0),
        ("FullDPS", -0.0),
    ]);
    let resolved_fallback = GemRankStat::ALL.map(|s| s.resolve(&base_fallback));
    assert_eq!(
        resolved_fallback[GemRankStat::MaxHit.index()],
        Some(("PhysicalMaximumHitTaken", 1000.0))
    );
    assert_eq!(
        resolved_fallback[GemRankStat::CombinedDps.index()],
        Some(("TotalDPS", 200.0))
    );
    assert_eq!(
        resolved_fallback[GemRankStat::FullDps.index()].map(|(_, v)| v.to_bits()),
        Some(0.0_f64.to_bits())
    );
    let after_with_primary = output(&[
        ("SecondMinimalMaximumHitTaken", 500.0),
        ("PhysicalMaximumHitTaken", 1200.0),
        ("CombinedDPS", 999.0),
        ("TotalDPS", 250.0),
    ]);
    let values = read_resolved(&after_with_primary, &resolved_fallback);
    assert_eq!(values[GemRankStat::MaxHit.index()], Some(1200.0));
    assert_eq!(values[GemRankStat::CombinedDps.index()], Some(250.0));

    // Baseline uses primary keys; candidates that drop them yield `None` instead of mixing keys.
    let base_primary = output(&[
        ("SecondMinimalMaximumHitTaken", 800.0),
        ("PhysicalMaximumHitTaken", 1000.0),
        ("CombinedDPS", 300.0),
        ("TotalDPS", 200.0),
    ]);
    let resolved_primary = GemRankStat::ALL.map(|s| s.resolve(&base_primary));
    let after_dropped = output(&[("PhysicalMaximumHitTaken", 1200.0), ("TotalDPS", 250.0)]);
    let dropped_values = read_resolved(&after_dropped, &resolved_primary);
    assert_eq!(dropped_values[GemRankStat::MaxHit.index()], None);
    assert_eq!(dropped_values[GemRankStat::CombinedDps.index()], None);
}

#[test]
fn damage_counts_the_minion_of_the_skill() {
    let baseline = UnifiedCalcOutput::poe1_stats([
        ("CombinedDPS", 2.0),
        ("TotalEHP", 100.0),
        ("Minion.CombinedDPS", 20.0),
        ("Minion.TotalEHP", 500.0),
    ]);
    let resolved = GemRankStat::ALL.map(|stat| stat.resolve(&baseline));
    let value = |stat: GemRankStat| resolved[stat.index()].map(|(_, value)| value);
    assert_eq!(value(GemRankStat::CombinedDps), Some(22.0));
    assert_eq!(value(GemRankStat::Ehp), Some(100.0));
    assert_eq!(value(GemRankStat::HitDps), None);

    let candidate = UnifiedCalcOutput::poe1_stats([
        ("CombinedDPS", 3.0),
        ("IgniteDPS", 7.0),
        ("Minion.CombinedDPS", 30.0),
        ("Minion.BleedDPS", 4.0),
    ]);
    let after = read_resolved(&candidate, &resolved);
    assert_eq!(after[GemRankStat::CombinedDps.index()], Some(33.0));
    // A gem can add an ailment that the skill did not have.
    assert_eq!(value(GemRankStat::Ignite), Some(0.0));
    assert_eq!(after[GemRankStat::Ignite.index()], Some(7.0));
    assert_eq!(after[GemRankStat::Bleed.index()], Some(4.0));
    assert_eq!(after[GemRankStat::Poison.index()], Some(0.0));
}

/// A `PoE` 1 build whose main skill summons a minion that deals all the damage.
fn minion_state() -> Result<AppState, Failure> {
    let mut game_bundle = ranking_bundle_with(|gems, skills| {
        let empty = json!([]);
        let mut strike = spell_skill("MinionBolt", 100.0, &[], &empty);
        strike["id"] = json!("MinionBolt");
        let mut summon = spell_skill("Summon", 0.0, &[], &empty);
        summon["skill_types"] = json!(["Spell", "Minion", "CreatesMinion"]);
        summon["minion_list"] = json!(["Imp"]);
        summon["stat_sets"][0]["base_flags"] = json!([]);
        skills.extend([strike, summon]);
        gems.push(active_gem("Summon", "Summon"));
    })?;
    game_bundle.data.minions = serde_json::from_value(json!({"Imp": {
        "name": "Imp", "life": 1, "damage": 1, "damage_spread": 0, "attack_time": 1,
        "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
        "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [],
        "skill_list": ["MinionBolt"], "mod_list": [],
    }}))?;
    let mut state = AppState::new();
    state.load_bundle(game_bundle);
    let groups = format!("<Skill enabled=\"true\">{}</Skill>", gem_xml("Summon"));
    state.import_build(&skill_xml(&groups, true))?;
    Ok(state)
}

#[test]
fn a_support_of_a_poe1_minion_skill_ranks_by_the_damage_of_the_minion() -> Result<(), Failure> {
    let state = minion_state()?;
    assert_eq!(eval_stat(&state, "CombinedDPS")?, 0.0);
    let before = eval_stat(&state, "Minion.CombinedDPS")?;
    assert!(before > 0.0);
    for stat in [GemRankStat::CombinedDps, GemRankStat::HitDps] {
        let result = rank(&state, 0, stat)?;
        assert!((result.baseline_value - before).abs() < 1e-9);
        let top = result.entries.first().ok_or("no entries")?;
        let mut added = minion_state()?;
        let pick = GemPick {
            name: &top.name,
            gem_id: Some(&top.gem_id),
            skill_id: Some(&top.skill_id),
        };
        added.add_gem(0, &pick, Some(top.level), Some(top.quality))?;
        let after = eval_stat(&added, "Minion.CombinedDPS")?;
        assert!(after > before, "{}", top.name);
        assert!((top.delta - (after - before)).abs() < 1e-9, "{}", top.name);
    }
    Ok(())
}
