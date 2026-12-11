//! The Thorns skill, which deals the thorns damage of the player.

use super::spell;
use crate::common::{eval_build, map_entry, skill_def};
use serde_json::json;

const THORNS: u64 = 32;

#[test]
fn thorns_deal_thorns_damage_once_per_second() -> Result<(), String> {
    // The skill has no cast time, so one use takes one second.
    let mut thorns = skill_def("ThornsPlayer", None, &["Damage"], &["thorns"], &json!([]));
    thorns["name"] = json!("Thorns");
    let mut buff = skill_def("Plating", Some(1.0), &["Buff"], &[], &json!([]));
    let tag = json!([{ "type": "GlobalEffect", "effectType": "Buff", "effectName": "Plating" }]);
    let set = &mut buff["stat_sets"][0];
    for (stat, name, kind, value) in [
        ("min", "PhysicalMin", "BASE", 10.0),
        ("max", "PhysicalMax", "BASE", 20.0),
        ("increased", "Damage", "INC", 100.0),
    ] {
        let mut entry = map_entry(name, kind, None, THORNS);
        entry["mods"][0]["tags"] = tag.clone();
        set["stat_map"][stat] = entry;
        set["constant_stats"]
            .as_array_mut()
            .ok_or("no stats")?
            .push(json!({ "key": stat, "value": value }));
    }
    let groups = r#"<Skill enabled="true"><Gem nameSpec="SpellTest" skillId="SpellTest" level="1" enabled="true"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Plating" skillId="Plating" level="1" enabled="true" enableGlobal1="true"/></Skill>
        <Skill enabled="true" source="Thorns" includeInFullDPS="true"><Gem nameSpec="Thorns" skillId="ThornsPlayer" level="1" enabled="true"/></Skill>"#;
    let out = eval_build(
        &json!([spell("SpellTest", &[], &[]), buff, thorns]),
        &json!([]),
        "",
        groups,
        r#"<Input name="enemyArmour" number="0"/>"#,
    )?;
    let rows: Vec<(&str, f64)> = out
        .full_dps_skills
        .iter()
        .map(|row| (row.skill_name.as_str(), row.hit_dps))
        .collect();
    // 15 average damage and 100% increased thorns damage.
    assert_eq!(rows, [("Thorns", 30.0)]);
    // The damage of the spell does not change.
    assert_eq!(out.number("PhysicalMinBase"), Some(0.0));
    Ok(())
}
