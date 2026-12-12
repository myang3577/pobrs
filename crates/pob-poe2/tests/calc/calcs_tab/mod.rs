//! Calculations of the Calcs tab: the modes, the modifiers of its cells, and the breakdowns.

mod defence_breakdowns;
mod offence_breakdowns;

use pob_core::mod_db::{ModQuery, ModType};
use pob_core::{CalcMode, CalcRequest};
use serde_json::json;

use crate::common::{calculate_request, fire_spell, gem_slot};
use crate::skills::minions::summoned::minion_data;

fn query(name: &str, kind: ModType, cfg: Option<&str>, source: Option<&str>) -> ModQuery {
    ModQuery {
        names: vec![name.to_owned()],
        mod_type: Some(kind),
        cfg: cfg.map(str::to_owned),
        enemy: false,
        actor: None,
        source: source.map(str::to_owned),
    }
}

fn custom_mods(lines: &str) -> String {
    format!(r#"<CustomModifierBlock title="T" enabled="true">{lines}</CustomModifierBlock>"#)
}

#[test]
fn the_modifiers_are_those_of_the_selected_actor() -> Result<(), String> {
    let config = custom_mods("10% increased maximum Life\nMinions have 50% increased maximum Life");
    let queries = [None, Some("Config")].map(|source| query("Life", ModType::Inc, None, source));
    let increased_life = |skill: &str, queries_minion| {
        let request = CalcRequest {
            queries: &queries.each_ref(),
            queries_minion,
            ..CalcRequest::default()
        };
        let group = gem_slot(skill, false);
        let mods = calculate_request(&minion_data(), &group, &config, &request)?.mods;
        Ok::<_, String>([mods[0].total, mods[1].total])
    };
    // A quest reward also gives 5% increased life.
    assert_eq!(increased_life("SummonTest", false)?, [15.0, 10.0]);
    assert_eq!(increased_life("SummonTest", true)?, [50.0, 50.0]);
    // Without a minion, the player is the only actor.
    assert_eq!(increased_life("Bite", true)?, [15.0, 10.0]);
    Ok(())
}

#[test]
fn only_effective_dps_includes_the_condition_of_the_enemy() -> Result<(), String> {
    let config = format!(
        r#"<Input name="conditionEnemyChilled" boolean="true"/>
        <Input name="enemyIsBoss" string="Pinnacle"/>{}"#,
        custom_mods(
            "20% increased Damage against Rare or Unique Enemies\nProjectiles deal 20% more Hit damage to targets in the first 3.5 metres of their movement, scaling down with distance travelled to reach 0% after 7 metres"
        )
    );
    let mut skill = fire_spell("Bolt", 100.0, 100.0);
    skill["stat_sets"][0]["base_flags"] = json!(["spell", "projectile", "hit"]);
    let data = json!({ "skills": [skill] });
    let inc = query("Damage", ModType::Inc, Some("skill"), None);
    let more = query("Damage", ModType::More, Some("skill"), None);
    for (mode, expected) in [
        (CalcMode::Effective, (30.0, 20.0, 1.2)),
        (CalcMode::Combat, (0.0, 0.0, 1.0)),
        (CalcMode::Buffed, (0.0, 0.0, 1.0)),
        (CalcMode::Unbuffed, (0.0, 0.0, 1.0)),
    ] {
        let request = CalcRequest {
            mode,
            queries: &[&inc, &more],
            ..CalcRequest::default()
        };
        let result = calculate_request(&data, &gem_slot("Bolt", false), &config, &request)?;
        let chill = result.output.number("CurrentChill").unwrap_or_default();
        let totals = (chill, result.mods[0].total, result.mods[1].total);
        assert_eq!(totals, expected, "{mode:?}");
    }
    Ok(())
}
