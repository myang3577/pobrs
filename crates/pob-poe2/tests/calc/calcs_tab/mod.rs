//! Calculations of the Calcs tab: the modes, the modifiers of its cells, and the breakdowns.

mod defence_breakdowns;
mod effect_lists;
mod offence_breakdowns;
mod pvp;

use pob_core::mod_db::{ModQuery, ModType};
use pob_core::{CalcLists, CalcMode, CalcPurpose, CalcRequest};
use serde_json::{Value, json};

use crate::common::{calcs_output, calculate_request, fire_spell, gem_slot, global_mod_skill};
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
    let queries = [None, Some("Custom")].map(|source| query("Life", ModType::Inc, None, source));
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

#[test]
fn the_lists_name_the_buffs_combat_effects_and_curses() -> Result<(), String> {
    let buff = global_mod_skill(
        "BuffA",
        &["Spell", "Buff"],
        ("buff_life", 1.0),
        ("Life", "INC", Some(10.0)),
        ("Buff", "Buff A"),
    );
    let hex = global_mod_skill(
        "HexA",
        &["Spell", "AppliesCurse"],
        ("hex_taken", 1.0),
        ("DamageTaken", "INC", Some(10.0)),
        ("Curse", "Hex A"),
    );
    let data = json!({ "skills": [fire_spell("Bolt", 1.0, 1.0), buff, hex] });
    let groups = ["Bolt", "BuffA", "HexA"]
        .map(|id| gem_slot(id, true))
        .concat();
    let config = custom_mods("You have Onslaught");
    let lists = |effects| {
        let request = CalcRequest {
            lists: CalcLists {
                effects,
                ..CalcLists::default()
            },
            ..CalcRequest::default()
        };
        let out = calculate_request(&data, &groups, &config, &request)?.output;
        let text = |name: &str| out.strings.get(name).cloned();
        Ok::<_, String>([text("BuffList"), text("CombatList"), text("CurseList")])
    };
    assert_eq!(
        lists(true)?,
        [
            Some("Buff A".to_owned()),
            Some("Onslaught".to_owned()),
            Some("Hex A".to_owned())
        ]
    );
    assert_eq!(lists(false)?, [None, None, None]);
    // `Calcs.lua:781-825`: the modifiers of each buff on the player and of each curse on the
    // enemy, with their values.
    let [buffs, debuffs] = effect_rows(&data, &groups, &config)?;
    assert_eq!(buffs, ["Life Inc 10 Skill:BuffA"]);
    // The default enemy, a Pinnacle Boss, has 50% less curse effect (`ConfigOptions.lua:2021`).
    assert_eq!(debuffs, ["DamageTaken Inc 5 Skill:HexA"]);
    Ok(())
}

/// The rows of `SkillBuffs` and `SkillDebuffs` of the Calcs tab: each modifier with its value.
fn effect_rows(
    data: &serde_json::Value,
    groups: &str,
    config: &str,
) -> Result<[Vec<String>; 2], String> {
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        lists: CalcLists {
            effects: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    let out = calculate_request(data, groups, config, &request)?.output;
    Ok(["SkillBuffs", "SkillDebuffs"].map(|name| {
        let breakdown = out.breakdowns.as_ref().and_then(|b| b.get(name));
        breakdown.map_or_default(|b| {
            let rows = b.mods.iter();
            rows.map(|m| format!("{} {:?} {} {}", m.mod_name, m.mod_type, m.value, m.source))
                .collect()
        })
    }))
}

#[test]
fn the_minion_has_its_own_breakdowns() -> Result<(), String> {
    let config = custom_mods("Minions have 50% increased maximum Life");
    let group = gem_slot("SummonTest", false);
    let out = calcs_output(&minion_data(), "", &group, &config)?;
    let lines = |name: &str| {
        let breakdown = out.breakdowns.as_ref().and_then(|b| b.get(name));
        breakdown.map_or_default(|b| b.lines.clone())
    };
    // `doActorLifeManaSpirit` of the minion (`CalcDefence.lua:97-119`), which the Calcs tab
    // shows as `Minion.Life`.
    assert_eq!(
        lines("Minion.Life"),
        ["200 ^8(base)", "x 1.50 ^8(increased/reduced)", "= 300"]
    );
    Ok(())
}

#[test]
fn the_hit_chance_of_a_minion_is_at_the_enemy_distance_of_the_player() -> Result<(), String> {
    let group = gem_slot("SummonTest", false);
    let config = r#"<Input name="enemyDistance" number="70"/>"#;
    let out = calcs_output(&minion_data(), "", &group, config)?;
    let breakdown = out
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("Minion.HitChance"));
    // Upstream reads the distance of the player's configuration for each actor
    // (`CalcOffence.lua:2864`, `2929-2959`).
    assert_eq!(
        breakdown.map_or_default(|b| b.lines.clone()),
        [
            "Enemy level: 82 ^8(can be overridden in the Configuration tab)",
            "Enemy evasion: 0",
            "",
            "Approximate hit chance at:",
            "     2m: 100%",
            "     5m: 100%",
            "     7m: 100% ^8(current config)",
            "     9m: 100%",
        ]
    );
    Ok(())
}

/// The list `list` of the Calcs tab in the mode `mode`, of a build with the skills of `data` in the
/// groups `groups`.
fn effect_list(data: &Value, groups: &str, mode: CalcMode, list: &str) -> Result<String, String> {
    let request = CalcRequest {
        mode,
        lists: CalcLists {
            effects: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    let out = calculate_request(data, groups, "", &request)?.output;
    Ok(out.strings.get(list).cloned().unwrap_or_default())
}

#[test]
fn only_effective_dps_includes_the_curses_of_the_player() -> Result<(), String> {
    let curse = |id: &str, types: &[&str], name: &str| {
        global_mod_skill(
            id,
            types,
            ("hex_taken", 1.0),
            ("DamageTaken", "INC", Some(10.0)),
            ("Curse", name),
        )
    };
    let hex = curse("HexA", &["Spell", "AppliesCurse"], "Hex A");
    let mark = curse("MarkA", &["Spell", "Mark"], "Mark A");
    let data = json!({ "skills": [fire_spell("Bolt", 1.0, 1.0), hex, mark] });
    let groups = ["Bolt", "HexA", "MarkA"]
        .map(|id| gem_slot(id, true))
        .concat();
    // Upstream applies a curse in the effective mode only, and a mark in each mode
    // (`CalcPerform.lua:2558`).
    for (mode, expected) in [
        (CalcMode::Effective, "Hex A, Mark A"),
        (CalcMode::Combat, "Mark A"),
        (CalcMode::Buffed, "Mark A"),
    ] {
        let curses = effect_list(&data, &groups, mode, "CurseList")?;
        assert_eq!(curses, expected, "{mode:?}");
    }
    Ok(())
}

#[test]
fn a_warcry_is_a_buff_of_the_player() -> Result<(), String> {
    // `warcry_count_power_from_enemies` gives the `Warcry` effect `UsesWarcryPower`.
    let cry = global_mod_skill(
        "CryA",
        &["Warcry"],
        ("warcry_count_power_from_enemies", 1.0),
        ("UsesWarcryPower", "FLAG", None),
        ("Warcry", "Test Cry"),
    );
    let data = json!({ "skills": [fire_spell("Bolt", 1.0, 1.0), cry] });
    let groups = ["Bolt", "CryA"].map(|id| gem_slot(id, true)).concat();
    // Upstream merges the warcry into the buffs in the modes with buffs
    // (`CalcPerform.lua:2261-2310`).
    for (mode, expected) in [
        (CalcMode::Effective, "Test Cry"),
        (CalcMode::Buffed, "Test Cry"),
        (CalcMode::Unbuffed, ""),
    ] {
        let buffs = effect_list(&data, &groups, mode, "BuffList")?;
        assert_eq!(buffs, expected, "{mode:?}");
    }
    Ok(())
}
