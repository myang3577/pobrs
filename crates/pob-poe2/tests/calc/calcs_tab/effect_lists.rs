//! The modifiers of the buffs and the debuffs that the Calcs tab lists (`Calcs.lua:781-879`).

use serde_json::{Value, json};

use pob_core::{CalcLists, CalcPurpose, CalcRequest};

use crate::common::{calculate_request, fire_spell, gem_slot, stat_mods_skill};
use crate::skills::minions::summoned::minion_data;

#[test]
fn a_debuff_reads_the_multipliers_of_the_player() -> Result<(), String> {
    // Predator's Mark: 3% increased damage taken for each minion in the presence of the player
    // (`act_str.lua`, `actor = "player"`). Upstream evaluates it on the enemy, whose `player`
    // actor is the player (`CalcSetup.lua:905`), and shows 24 with 8 minions.
    let tags = json!([
        { "type": "Multiplier", "var": "MinionPresenceCount", "actor": "player" },
        { "type": "GlobalEffect", "effectType": "Curse", "effectName": "Mark" }
    ]);
    let mark = stat_mods_skill(
        "MarkA",
        &["Spell", "AppliesCurse", "Mark"],
        ("mark_taken", 1.0),
        &json!([{ "name": "DamageTaken", "mod_type": "INC", "value": 3.0,
            "flags": 0, "keyword_flags": 0, "tags": tags }]),
    );
    let data = json!({ "skills": [fire_spell("Bolt", 1.0, 1.0), mark] });
    let groups = ["Bolt", "MarkA"].map(|id| gem_slot(id, true)).concat();
    let config = r#"<Input name="multiplierMinionsInPresence" number="8"/>
        <Input name="enemyIsBoss" string="None"/>"#;
    let [_, debuffs] = super::effect_rows(&data, &groups, config)?;
    assert_eq!(debuffs, ["DamageTaken Inc 24 Skill:MarkA"]);
    Ok(())
}

/// A skill whose stat `stat` gives the flag `name` of a `GlobalEffect` of `effect`.
fn flag_skill(
    id: &str,
    types: &[&str],
    (stat, value): (&str, f64),
    name: &str,
    effect: &Value,
) -> Value {
    stat_mods_skill(
        id,
        types,
        (stat, value),
        &json!([{ "name": name, "mod_type": "FLAG", "value": null,
            "flags": 0, "keyword_flags": 0, "tags": [effect] }]),
    )
}

fn linked(gems: &[&str]) -> String {
    let gems = gems
        .iter()
        .map(|id| format!(r#"<Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/>"#));
    format!(
        r#"<Skill mainActiveSkill="1" enabled="true">{}</Skill>"#,
        gems.collect::<String>()
    )
}

#[test]
fn a_buff_flag_has_its_stat_value_and_the_first_greater_one_stays() -> Result<(), String> {
    // Upstream gives a flag the value of its stat (`mergeLevelMod`), merges the supports before
    // the skill (`CalcActiveSkill.lua:747`, `820`), and keeps the first modifier of a buff unless
    // a later one is greater (`mergeBuff`), as the Rage of Rage III and of Maul.
    let rage = json!({ "type": "GlobalEffect", "effectType": "Buff", "effectName": "Rage" });
    let rows = |active: f64, support: f64| {
        let spell = flag_skill(
            "RageSpell",
            &["Spell"],
            ("rage", active),
            "Condition:CanGainRage",
            &rage,
        );
        let mut sup = flag_skill(
            "RageSupport",
            &[],
            ("rage", support),
            "Condition:CanGainRage",
            &rage,
        );
        sup["is_support"] = json!(true);
        let data = json!({ "skills": [spell, sup] });
        super::effect_rows(&data, &linked(&["RageSpell", "RageSupport"]), "")
    };
    let [buffs, _] = rows(5.0, 5.0)?;
    assert_eq!(buffs, ["Condition:CanGainRage Flag 5 Skill:RageSupport"]);
    let [buffs, _] = rows(20.0, 5.0)?;
    assert_eq!(buffs, ["Condition:CanGainRage Flag 20 Skill:RageSpell"]);
    Ok(())
}

#[test]
fn a_warcry_flag_scales_with_the_uptime_of_the_warcry() -> Result<(), String> {
    // Upstream scales the Warcry effects by the uptime of the warcry (`CalcPerform.lua:2289-2305`).
    // Infernal Cry has no duration, so its flag is 0 and the list does not show it.
    let warcry = json!({ "type": "GlobalEffect", "effectType": "Warcry" });
    let rows = |duration: Option<f64>| {
        let mut cry = flag_skill(
            "Cry",
            &["Warcry"],
            ("power", 1.0),
            "UsesWarcryPower",
            &warcry,
        );
        cry["levels"][0]["cooldown"] = json!(4.0);
        if let Some(duration) = duration {
            cry["stat_sets"][0]["base_mods"] = json!([{ "name": "SkillData", "mod_type": "LIST",
                "value": { "key": "duration", "value": duration },
                "flags": 0, "keyword_flags": 0, "tags": [] }]);
        }
        let data = json!({ "skills": [fire_spell("Bolt", 1.0, 1.0), cry] });
        let groups = [gem_slot("Bolt", false), gem_slot("Cry", true)].concat();
        super::effect_rows(&data, &groups, "")
    };
    let [buffs, _] = rows(Some(8.0))?;
    assert_eq!(buffs, ["UsesWarcryPower Flag 1 Skill:Cry"]);
    let [buffs, _] = rows(None)?;
    assert!(buffs.is_empty(), "{buffs:?}");
    Ok(())
}

#[test]
fn the_skills_of_a_minion_inflict_the_debuffs_of_its_supports() -> Result<(), String> {
    // Blind II supports the Zap of Living Lightning, and upstream lists the debuff of Zap
    // (`CalcPerform.lua:2836-2881`). The minion `Weak` has the skills Bite and Slam, and each
    // inflicts the 20% increased Blind effect.
    let debuff = json!({ "type": "GlobalEffect", "effectType": "Debuff" });
    let mut blind = stat_mods_skill(
        "BlindSupport",
        &[],
        ("blind", 20.0),
        &json!([{ "name": "BlindEffect", "mod_type": "INC", "value": null,
            "flags": 0, "keyword_flags": 0, "tags": [debuff] }]),
    );
    blind["is_support"] = json!(true);
    blind["require_skill_types"] = json!(["Attack"]);
    let mut data = minion_data();
    let skills = data["skills"].as_array_mut().ok_or("no skills")?;
    // A support of the summoner supports the skills of the minion of these types.
    skills[0]["minion_skill_types"] = json!(["Attack"]);
    skills.extend([fire_spell("Bolt", 1.0, 1.0), blind]);
    let groups = [
        gem_slot("Bolt", false),
        r#"<Skill enabled="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/>
            <Gem nameSpec="BlindSupport" skillId="BlindSupport" level="1" enabled="true"/></Skill>"#
            .to_owned(),
    ]
    .concat();
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        lists: CalcLists {
            effects: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    let out = calculate_request(&data, &groups, "", &request)?.output;
    // The summoner has the debuff of its support as well, as Living Lightning in upstream.
    let curses = out.strings.get("CurseList").map(String::as_str);
    assert_eq!(curses, Some("Bite, Slam, SummonTest"));
    let debuffs = out.breakdowns.as_ref().and_then(|b| b.get("SkillDebuffs"));
    let rows = debuffs.map_or(0, |b| b.mods.len());
    assert_eq!(rows, 3);
    Ok(())
}
