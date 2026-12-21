//! Cooldown rounding and multi-use skills.

use serde_json::{Value, json};

use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::game_data::{GameDataBundle, SkillPartDef};
use pob_poe1::calc::{Poe1CalcOutput, Poe1GameData, calculate_request};

use crate::{Gear, Node, Spec, TestResult, build_xml, constants, data, run, tree};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, check_near, eval_bundle, group, rusted_sword, with_skills,
};

fn eval_cooldown_skill(
    id: &str,
    mod_name: &str,
    mod_type: &str,
    mod_val: Value,
    cooldown: f64,
    stored_uses: u32,
    nodes: &[Node],
) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            id,
            is_support: false,
            types: &["Spell", "Cooldown"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "dummy_stat",
            vals: [1.0, 1.0],
            mod_name,
            mod_type,
            mod_val,
            kw_flags: 0,
            tags: json!([]),
        },
    )?;
    let skill = bundle.skills.last_mut().ok_or("missing cooldown skill")?;
    skill.levels[0].cooldown = Some(cooldown);
    skill.levels[0].stored_uses = Some(stored_uses);

    let groups = format!(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#
    );
    let alloc: Vec<u32> = nodes.iter().skip(1).map(|n| n.0).collect();
    let out = eval_bundle(
        &Spec {
            nodes: &alloc,
            groups: &groups,
            ..Spec::default()
        },
        nodes,
        &bundle,
    )?;
    Ok(out.stat("Cooldown"))
}

#[test]
fn speedup_does_not_double_count_recoupable_damage() -> TestResult {
    // Large life pool (over 4000) with small incoming hit (~100) triggers speedup recursion.
    let big_life_and_recoup = Node(
        2,
        "BigRecoup",
        "notable",
        &[
            "+4000 to maximum Life",
            "10% of Damage Taken Recouped as Life",
        ],
    );
    let out = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, big_life_and_recoup],
    )?;
    let pool = out.stat("Life");
    let taken = out.stat("PhysicalRecoupableDamageTaken");
    // Upstream tracks recoup only in the top-level run, so damage taken stays near the pool.
    assert!(taken > 0.0, "expected recoupable damage, got {taken}");
    assert!(
        taken <= pool * 1.5,
        "speedup sub-runs must not double count recoupable damage (<= {}), got {taken}",
        pool * 1.5
    );
    check_near(out.stat("TotalLifeRecoupRecovery"), taken * 0.10);
    Ok(())
}

#[test]
fn cooldown_rounds_overrides_and_skips_rounding_for_multi_use() -> TestResult {
    let tick_05 = (0.5_f64 / 0.033).ceil() * 0.033;

    // Single-use skill with cooldown override 0.5 -> rounded to server tick (0.528).
    let cd_single = eval_cooldown_skill(
        "SingleUseCd",
        "CooldownRecovery",
        "OVERRIDE",
        json!(0.5),
        1.0,
        1,
        &[START_NODE],
    )?;
    check_near(cd_single, tick_05);

    // Multi-use skill (storedUses = 2) with 0.5s cooldown -> NOT rounded (0.5).
    let cd_multi = eval_cooldown_skill(
        "MultiUseCd",
        "Dummy",
        "BASE",
        json!(0.0),
        0.5,
        2,
        &[START_NODE],
    )?;
    check_near(cd_multi, 0.5);

    // AdditionalCooldownUses > 0 also skips rounding.
    let extra_use = Node(2, "ExtraUse", "notable", &["+1 Cooldown Use"]);
    let cd_extra = eval_cooldown_skill(
        "SingleBaseCd",
        "Dummy",
        "BASE",
        json!(0.0),
        0.5,
        1,
        &[START_NODE, extra_use],
    )?;
    check_near(cd_extra, 0.5);
    Ok(())
}

/// Frozen Sweep (part 2) and Frozen Legion in socket groups of `slot`, with a sword in that slot.
/// `legion_flag` is a flag that the Frozen Legion gem grants itself.
fn frozen_sweep(
    slot: &'static str,
    second_weapon_set: bool,
    legion_flag: &str,
    purpose: CalcPurpose,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut sweep = SkillSpec::spell("FrozenSweep", "sweep_stat", [1.0, 1.0], "ColdMax");
    sweep.types = &["Attack", "Melee", "Cold", "NonRepeatable"];
    let mut legion = SkillSpec::spell("FrozenLegion", "legion_stat", [1.0, 1.0], legion_flag);
    legion.types = &["Spell", "Cooldown"];
    legion.mod_type = "FLAG";
    legion.mod_val = json!(true);
    let mut bundle = with_skills(&[sweep, legion])?;
    let sweep = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "FrozenSweep")
        .ok_or("missing sweep")?;
    sweep.parts = vec![SkillPartDef::default(); 2];
    let legion = bundle.skills.last_mut().ok_or("missing legion")?;
    legion.levels[0].cooldown = Some(0.6);
    legion.levels[0].stored_uses = Some(6);
    let base = bundle
        .bases
        .iter_mut()
        .find(|base| base.name == "Rusted Sword")
        .ok_or("missing weapon")?;
    "One Handed Axe".clone_into(&mut base.item_type);

    let in_slot = |id: &str| group(&[id]).replace("slot=\"\"", &format!("slot=\"{slot}\""));
    let sweep = in_slot("FrozenSweep").replace("count=\"1\"", "count=\"1\" skillPart=\"2\"");
    let groups = format!("{sweep}{}", in_slot("FrozenLegion"));
    let warcry = Node(
        2,
        "Infinite Power",
        "notable",
        &["Warcries have infinite Power"],
    );
    let [sword] = rusted_sword();
    let spec = Spec {
        gear: &[Gear { slot, ..sword }],
        nodes: &[2],
        groups: &groups,
        second_weapon_set,
        ..Spec::default()
    };
    let indexed: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    let game = Poe1GameData {
        tree: &tree(&[START_NODE, warcry])?,
        data: &indexed,
        constants: &constants()?,
        parser: crate::parser(),
    };
    let request = CalcRequest {
        purpose,
        ..CalcRequest::default()
    };
    Ok(calculate_request(&build_xml(&spec)?, &game, &request)?.output)
}

#[test]
fn frozen_sweep_uses_legion_cooldown_and_stored_uses() -> TestResult {
    let cooldown = (0.6_f64 / 0.033).ceil() * 0.033;
    for (slot, second_weapon_set) in [("Weapon 1", false), ("Weapon 1 Swap", true)] {
        let out = frozen_sweep(slot, second_weapon_set, "Dummy", CalcPurpose::Main)?;
        check_near(out.stat("HitTime"), cooldown);
        check_near(out.stat("HitSpeed"), 1.0 / cooldown);
        assert_eq!(out.stat("AverageBurstHits"), 6.0, "{slot}");
        assert_eq!(out.stat("WarcryPower"), 999_999.0);
    }
    Ok(())
}

#[test]
fn frozen_sweep_shows_the_legion_cooldown_as_its_hit_time_override() -> TestResult {
    let out = frozen_sweep("Weapon 1", false, "Dummy", CalcPurpose::Calcs)?;
    let lines = out
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("HitSpeed"))
        .map(|b| b.lines.clone());
    // `CalcOffence.lua:2602-2604` with the cooldown of 0.6 seconds rounded to server ticks.
    assert_eq!(
        lines,
        Some(vec![
            "1 / 0.63 ^8(hit time override)".to_owned(),
            "= 1.59".to_owned(),
        ])
    );
    Ok(())
}

#[test]
fn frozen_sweep_ignores_a_disabled_legion() -> TestResult {
    let out = frozen_sweep("Weapon 1", false, "DisableSkill", CalcPurpose::Main)?;
    assert_ne!(out.stat("AverageBurstHits"), 6.0);
    assert!(!out.stats.contains_key("HitTime"));
    Ok(())
}

#[test]
fn frozen_sweep_clears_show_average_so_combined_uses_total_dps() -> TestResult {
    let mut sweep = SkillSpec::spell("FrozenSweep", "sweep_stat", [1.0, 1.0], "ColdMax");
    sweep.types = &["Attack", "Melee", "Cold", "NonRepeatable"];
    let mut legion = SkillSpec::spell("FrozenLegion", "legion_stat", [1.0, 1.0], "Dummy");
    legion.types = &["Spell", "Cooldown"];
    let mut bundle = with_skills(&[sweep, legion])?;
    let sweep_def = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "FrozenSweep")
        .ok_or("missing sweep")?;
    sweep_def.parts = vec![SkillPartDef::default(); 2];
    sweep_def.base_mods = serde_json::from_value(json!([{
        "name": "SkillData", "mod_type": "LIST",
        "value": {"key": "showAverage", "value": true},
        "flags": 0, "keyword_flags": 0, "tags": []
    }]))?;
    let legion_def = bundle.skills.last_mut().ok_or("missing legion")?;
    legion_def.levels[0].cooldown = Some(0.6);
    legion_def.levels[0].stored_uses = Some(6);
    let base = bundle
        .bases
        .iter_mut()
        .find(|b| b.name == "Rusted Sword")
        .ok_or("missing weapon")?;
    "One Handed Axe".clone_into(&mut base.item_type);
    let in_slot = |id: &str| group(&[id]).replace("slot=\"\"", "slot=\"Weapon 1\"");
    let sweep_grp = in_slot("FrozenSweep").replace("count=\"1\"", "count=\"1\" skillPart=\"2\"");
    let groups = format!("{sweep_grp}{}", in_slot("FrozenLegion"));
    let out = eval_bundle(
        &Spec {
            gear: &rusted_sword(),
            groups: &groups,
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?;
    check_near(out.stat("CombinedDPS"), out.stat("TotalDPS"));
    check_near(out.stat("CombinedAvg"), out.stat("TotalDPS"));
    Ok(())
}
