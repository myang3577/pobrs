//! Empowerment of eligible spells by pacts.

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use crate::TestResult;
use crate::calc::fixtures::{
    START_NODE, SkillSpec, assert_close, eval, group, mapping_entry, with_skills,
};

const ZERO_RESIST: &str = r#"<Input name="enemyFireResist" number="0"/>"#;
const MAX_PACT: &str = r#"<Input name="pactMode" string="MAX"/>"#;

/// The spell `target` and the pact `pact_id` with three empowered spells, a 5 second cooldown,
/// and the extra modifiers `mods` (name, type, value).
fn pact_bundle(
    target: SkillSpec<'_>,
    pact_id: &str,
    mods: &[(&str, &str, Value)],
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let key = pact_id.trim_start_matches("PactOf");
    let empowered = format!("{key}EmpoweredSpells");
    let pact = SkillSpec::spell(pact_id, "pact_casts", [3.0, 3.0], &empowered);
    let mut bundle = with_skills(&[target, pact])?;
    let pact = bundle.skills.last_mut().ok_or("missing pact skill")?;
    pact.levels[0].cooldown = Some(5.0);
    pact.levels[0].stored_uses = Some(1);
    let stat = pact.stat_sets[0]
        .stat_map
        .get_mut("pact_casts")
        .ok_or("missing pact stat")?;
    for (name, mod_type, value) in mods {
        stat.mods
            .extend(mapping_entry(name, mod_type, value, 0, &json!([]))?.mods);
    }
    Ok(bundle)
}

/// Outputs of the main skill `id` without the pact, with the average pact effect, and with the
/// maximum pact effect.
fn pact_outputs(
    bundle: &GameDataBundle,
    id: &str,
    pact_id: &str,
) -> Result<[Poe1CalcOutput; 3], Box<dyn std::error::Error>> {
    let plain = group(&[id]);
    let enabled = format!("{plain}{}", group(&[pact_id]));
    Ok([
        eval(bundle, &plain, &[START_NODE], &[ZERO_RESIST])?,
        eval(bundle, &enabled, &[START_NODE], &[ZERO_RESIST])?,
        eval(bundle, &enabled, &[START_NODE], &[ZERO_RESIST, MAX_PACT])?,
    ])
}

#[test]
fn lycia_scales_self_cast_channelling_by_pact_uptime() -> TestResult {
    let mut channel = SkillSpec::spell("Channel", "channel_damage", [100.0, 100.0], "FireMax");
    channel.types = &["Spell", "Damage", "Channel"];
    let damage = json!({"mod": {"name": "Damage", "mod_type": "MORE", "value": 40,
        "flags": 0, "keyword_flags": 0, "tags": []}});
    let bundle = pact_bundle(
        channel,
        "PactOfLycia",
        &[("LyciaPactDamage", "LIST", damage)],
    )?;
    let [normal, average, maximum] = pact_outputs(&bundle, "Channel", "PactOfLycia")?;
    assert!(!normal.stats.contains_key("LyciaEmpoweredCount"));
    assert_eq!(average.stat("LyciaEmpoweredCount"), 3.0);
    let uptime = 3.0 / (average.stat("PactOfLyciaCooldown") + 1.0);
    assert_close(average.stat("LyciaUpTimeRatio"), uptime * 100.0);
    assert_eq!(
        average.stat("FireHitAverage"),
        (100.0 * (1.0 + 0.4 * uptime)).round() / 2.0
    );
    assert_eq!(
        maximum.stat("FireHitAverage"),
        normal.stat("FireHitAverage") * 1.4
    );
    Ok(())
}

/// Pact of Beidat with 2 projectiles, 2 beam chains, and 1 cascade.
fn beidat_bundle(target: SkillSpec<'_>) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    pact_bundle(
        target,
        "PactOfBeidat",
        &[
            ("BeidatAdditionalProjectiles", "BASE", json!(2)),
            ("BeidatAdditionalBeamChains", "BASE", json!(2)),
            ("BeidatAdditionalCascades", "BASE", json!(1)),
        ],
    )
}

fn beidat_spell<'a>(id: &'a str, types: &'a [&'a str]) -> SkillSpec<'a> {
    SkillSpec {
        types,
        ..SkillSpec::spell(id, "spell_damage", [100.0, 100.0], "FireMax")
    }
}

#[test]
fn beidat_adds_projectiles_after_the_projectile_count() -> TestResult {
    let bundle = beidat_bundle(beidat_spell("Bolt", &["Spell", "Damage", "Projectile"]))?;
    let [normal, average, maximum] = pact_outputs(&bundle, "Bolt", "PactOfBeidat")?;
    let uptime = average.stat("BeidatUpTimeRatio") / 100.0;
    assert!(uptime > 0.0 && uptime < 1.0);
    assert_close(
        average.stat("ProjectileCount"),
        normal.stat("ProjectileCount") + 2.0 * uptime,
    );
    assert_eq!(maximum.stat("BeidatAdditionalProjectiles"), 2.0);
    assert_eq!(
        maximum.stat("ProjectileCount"),
        normal.stat("ProjectileCount") + 2.0
    );
    // Projectile chains are not beam chains, and the spell does not cascade.
    assert_eq!(maximum.stat("ChainMax"), normal.stat("ChainMax"));
    assert!(!maximum.stats.contains_key("BeidatAdditionalBeamChains"));
    assert!(!maximum.stats.contains_key("BeidatAdditionalCascades"));
    Ok(())
}

#[test]
fn beidat_adds_beam_chains_to_non_projectile_chaining_spells() -> TestResult {
    let bundle = beidat_bundle(beidat_spell("Beam", &["Spell", "Damage", "Chains"]))?;
    let [normal, average, maximum] = pact_outputs(&bundle, "Beam", "PactOfBeidat")?;
    let uptime = average.stat("BeidatUpTimeRatio") / 100.0;
    assert_close(
        average.stat("ChainMax"),
        normal.stat("ChainMax") + 2.0 * uptime,
    );
    assert_eq!(maximum.stat("ChainMax"), normal.stat("ChainMax") + 2.0);
    assert_eq!(
        maximum.stat("ChainRemaining"),
        normal.stat("ChainRemaining") + 2.0
    );
    assert_eq!(
        maximum.stat("ProjectileCount"),
        normal.stat("ProjectileCount")
    );
    Ok(())
}

#[test]
fn arc_uses_beidat_beam_chains_to_scale_hit_damage() -> TestResult {
    let mut bundle = beidat_bundle(beidat_spell("Arc", &["Spell", "Damage", "Chains"]))?;
    let stat = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Arc")
        .and_then(|s| s.stat_sets[0].stat_map.get_mut("spell_damage"))
        .ok_or("missing Arc damage stat")?;
    for (name, kind, value, tags) in [
        ("FireMin", "BASE", json!(100), json!([])),
        ("ChainCountMax", "BASE", json!(3), json!([])),
        ("ChainCount", "BASE", json!(1), json!([])),
        (
            "Damage",
            "MORE",
            json!(15),
            json!([{"type": "PerStat", "stat": "ChainRemaining"}]),
        ),
    ] {
        stat.mods
            .extend(mapping_entry(name, kind, &value, 0, &tags)?.mods);
    }
    let [normal, _, maximum] = pact_outputs(&bundle, "Arc", "PactOfBeidat")?;
    assert_eq!(normal.stat("ChainRemaining"), 2.0);
    assert_eq!(maximum.stat("Chain"), 1.0);
    assert_eq!(maximum.stat("ChainRemaining"), 4.0);
    assert_close(
        maximum.stat("AverageHit") / normal.stat("AverageHit"),
        1.6 / 1.3,
    );
    Ok(())
}

#[test]
fn beidat_adds_cascades_to_cascadable_spells() -> TestResult {
    let bundle = beidat_bundle(beidat_spell(
        "Tremor",
        &["Spell", "Damage", "Area", "Cascadable"],
    ))?;
    let [normal, average, maximum] = pact_outputs(&bundle, "Tremor", "PactOfBeidat")?;
    assert!(!normal.stats.contains_key("BeidatAdditionalCascades"));
    assert_close(
        average.stat("BeidatAdditionalCascades"),
        average.stat("BeidatUpTimeRatio") / 100.0,
    );
    assert_eq!(maximum.stat("BeidatAdditionalCascades"), 1.0);
    Ok(())
}

#[test]
fn ktash_refunds_souls_and_shortens_the_soul_gain_prevention() -> TestResult {
    let spell = SkillSpec {
        types: &["Spell", "Damage", "Vaal"],
        ..SkillSpec::spell("VaalSpell", "spell_damage", [100.0, 100.0], "FireMax")
    };
    let mut bundle = pact_bundle(
        spell,
        "PactOfKtash",
        &[
            ("KtashPactSoulRefundChance", "BASE", json!(100)),
            ("KtashPactSoulGainPrevention", "BASE", json!(-50)),
        ],
    )?;
    let skills = bundle.skills.iter_mut();
    for skill in skills.filter(|skill| skill.id == "VaalSpell") {
        skill.levels[0].soul_prevention_duration = Some(6.0);
    }
    let [normal, average, maximum] = pact_outputs(&bundle, "VaalSpell", "PactOfKtash")?;
    let uptime = average.stat("KtashUpTimeRatio");
    assert_close(average.stat("KtashSoulRefundChance"), uptime);
    assert_close(maximum.stat("KtashSoulRefundChance"), 100.0);
    assert_close(normal.stat("SoulGainPreventionDuration"), 6.006);
    assert_close(maximum.stat("SoulGainPreventionDuration"), 3.003);
    Ok(())
}

/// Outputs of the spell `id` with `types`, without and with Pact of K'Tash.
fn ktash_outputs(
    id: &str,
    types: &'static [&'static str],
) -> Result<[Poe1CalcOutput; 2], Box<dyn std::error::Error>> {
    let spell = SkillSpec {
        types,
        ..SkillSpec::spell(id, "spell_damage", [100.0, 100.0], "FireMax")
    };
    let damage = json!({"mod": {"name": "Damage", "mod_type": "MORE", "value": 40,
        "flags": 0, "keyword_flags": 0, "tags": []}});
    let bundle = pact_bundle(spell, "PactOfKtash", &[("KtashPactDamage", "LIST", damage)])?;
    let [normal, average, _] = pact_outputs(&bundle, id, "PactOfKtash")?;
    Ok([normal, average])
}

#[test]
fn ktash_empowers_only_vaal_spells() -> TestResult {
    // Upstream scales the damage of Vaal damaging spells by the uptime (`CalcOffence.lua:2933`).
    // With Vaal Fireball, it gives 6,626.76 in place of 6,496.224 at 8.47% uptime, and the
    // Fireball part keeps 9,585.576. `pobrs` gives the same.
    let [normal, average] = ktash_outputs("VaalSpell", &["Spell", "Damage", "Vaal"])?;
    let uptime = average.stat("KtashUpTimeRatio") / 100.0;
    assert!(uptime > 0.0, "{uptime}");
    assert_eq!(normal.stat("FireHitAverage"), 50.0);
    assert_eq!(
        average.stat("FireHitAverage"),
        (100.0 * (1.0 + 0.4 * uptime)).round() / 2.0
    );
    let [normal, average] = ktash_outputs("PlainSpell", &["Spell", "Damage"])?;
    assert!(!average.stats.contains_key("KtashUpTimeRatio"));
    assert_eq!(
        average.stat("FireHitAverage"),
        normal.stat("FireHitAverage")
    );
    Ok(())
}
