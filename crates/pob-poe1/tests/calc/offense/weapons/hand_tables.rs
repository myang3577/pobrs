//! The output table of each hit pass of an attack (upstream `output.MainHand` and
//! `output.OffHand`).

use pob_core::{CalcPurpose, CalcRequest};

use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Gear, Node, Spec, TestResult, item, run_request};

/// An attack with a sword in each slot of `damage`, which always hits and never crits.
fn attack_with(
    damage: &[(&'static str, &'static str)],
    purpose: CalcPurpose,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear: Vec<_> = damage
        .iter()
        .map(|(slot, line)| Gear {
            slot,
            text: item("Rusted Sword", &["Quality: 0", line]),
        })
        .collect();
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    let lines = &["Hits can't be Evaded", "Never deal Critical Strikes"];
    let request = CalcRequest {
        purpose,
        ..CalcRequest::default()
    };
    Ok(run_request(
        &spec,
        &[START_NODE, Node(2, "Hits", "notable", lines)],
        &request,
    )?
    .output)
}

fn attack(
    damage: &[(&'static str, &'static str)],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    attack_with(damage, CalcPurpose::Main)
}

#[test]
fn each_pass_has_the_dps_at_the_hit_rate_of_the_attack() -> TestResult {
    let out = attack(&[
        ("Weapon 1", "Quality: 0"),
        ("Weapon 2", "Adds 100 to 100 Physical Damage"),
    ])?;
    let (main, off) = (
        out.stat("MainHand.AverageDamage"),
        out.stat("OffHand.AverageDamage"),
    );
    assert!(main < off, "{main} {off}");
    // `output.TotalDPS = output.AverageDamage * (globalOutput.HitSpeed or globalOutput.Speed)`
    // in each pass, after both passes combine their speed (`CalcOffence.lua:3850`).
    let speed = out.stat("Speed");
    assert_close(out.stat("MainHand.TotalDPS"), main * speed);
    assert_close(out.stat("OffHand.TotalDPS"), off * speed);
    // `combineStat("TotalDPS", "DPS")`: the attack alternates between the weapons.
    let combined = f64::midpoint(out.stat("MainHand.TotalDPS"), out.stat("OffHand.TotalDPS"));
    assert_close(out.stat("TotalDPS"), combined);
    Ok(())
}

#[test]
fn the_pass_of_one_weapon_has_the_stats_of_its_branches() -> TestResult {
    let out = attack(&[("Weapon 1", "Adds 10 to 10 Cold Damage")])?;
    // The general speed branch sets `Repeats` and `CastRate` of the pass
    // (`CalcOffence.lua:2345, 2439`).
    assert_eq!(out.stat("MainHand.Repeats"), 1.0);
    assert_close(out.stat("MainHand.CastRate"), out.stat("MainHand.Speed"));
    // Every cold hit chills. Upstream does not combine the chill chance of the passes.
    assert_eq!(out.stat("MainHand.ChillChance"), 100.0);
    assert!(!out.stats.contains_key("ChillChance"));
    assert_eq!(out.stat("MainHand.RuthlessBlowHitEffect"), 1.0);
    assert_eq!(out.stat("MainHand.FistOfWarDamageEffect"), 1.0);
    assert!(!out.stats.contains_key("OffHand.Speed"));
    Ok(())
}

#[test]
fn summary_purpose_skips_hand_tables_without_changing_top_level_stats() -> TestResult {
    for gear in [
        &[("Weapon 1", "Adds 10 to 10 Cold Damage")][..],
        &[
            ("Weapon 1", "Quality: 0"),
            ("Weapon 2", "Adds 100 to 100 Physical Damage"),
        ],
    ] {
        let full = attack_with(gear, CalcPurpose::Main)?;
        let summary = attack_with(gear, CalcPurpose::Summary)?;
        assert!(full.stats.contains_key("MainHand.TotalDPS"));
        assert!(!summary.stats.contains_key("MainHand.TotalDPS"));
        assert!(!summary.stats.contains_key("OffHand.TotalDPS"));
        for key in ["TotalDPS", "CombinedDPS", "Speed", "LifeLeechGainRate"] {
            assert_close(summary.stat(key), full.stat(key));
        }
    }
    Ok(())
}
