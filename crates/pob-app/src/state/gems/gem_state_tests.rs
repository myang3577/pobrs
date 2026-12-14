//! Tests for the level and quality bonuses of gems, and for the reasons that gems do nothing.

use pob_core::Game;
use serde_json::json;

use super::edits_tests::{active_gem, spell_skill, support_skill};
use crate::tests::bundle;
use crate::{AppState, GemBonus, GemBonusSource, GemState, InactiveGem};

type Failure = Box<dyn std::error::Error>;

/// A bow, which the skill `BowShot` needs.
fn bow_base() -> serde_json::Value {
    json!({"name": "Test Bow", "item_type": "Bow", "sub_type": null, "implicit_mod_types": [],
        "tags": ["bow", "weapon"], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
        "hidden": false, "granted_skills_have_no_reservation": false,
        "weapon": {"phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0, "cold_min": 0,
            "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0,
            "chaos_max": 0, "crit_chance_base": 5, "attack_rate_base": 1.2, "range": 120,
            "reload_time_base": null}})
}

/// A loaded build of `game` whose skill set has `groups`.
fn state(game: Game, groups: &str) -> Result<AppState, Failure> {
    let mut skills = vec![spell_skill("Firebolt", 100.0, &[], &json!([]))];
    let mut gems = vec![active_gem("Firebolt", "Firebolt")];
    gems[0]["tags"] = json!(["fire", "grants_active_skill", "spell"]);
    for (id, require, plus, family) in [
        ("AddedFire", "Spell", None, "Fire"),
        ("AwakenedAddedFire", "Spell", Some("AddedFire"), "Fire"),
        ("Melee", "Attack", None, "Melee"),
    ] {
        let mut skill = support_skill(id, require);
        match game {
            Game::Poe1 => skill["plus_version_of"] = json!(plus),
            Game::Poe2 => skill["gem_families"] = json!([family]),
        }
        skills.push(skill);
        let mut gem = active_gem(id, id);
        gem["is_support"] = json!(true);
        gems.push(gem);
    }
    let mut bow_shot = spell_skill("BowShot", 100.0, &[], &json!([]));
    bow_shot["skill_types"] = json!(["Attack", "Damage", "Hit"]);
    bow_shot["weapon_types"] = json!(["Bow"]);
    let level = skills[0]["levels"][0].clone();
    let levels = (1..=30).map(|number| {
        let mut level = level.clone();
        level["level"] = json!(number);
        level
    });
    skills[0]["levels"] = levels.collect();
    skills.push(bow_shot);
    gems.push(active_gem("BowShot", "BowShot"));
    let mut game_bundle = bundle(game)?;
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": game, "upstream_commit": "test", "gems": gems, "skills": skills,
        "bases": [bow_base()],
    })))?;
    let (root, class, skills) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder", "Skill Gems"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress", "Skills"),
    };
    let mut state = AppState::new();
    state.load_bundle(game_bundle);
    state.import_build(&format!(
        "<{root}><Build level=\"80\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Bow</Item>\
         <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">{groups}</SkillSet></Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"><Input name=\"customMods\" \
         string=\"+2 to Level of all Fire Spell {skills}\"/></ConfigSet></Config></{root}>"
    ))?;
    Ok(state)
}

fn gem(name: &str, attributes: &str) -> String {
    format!("<Gem nameSpec=\"{name}\" skillId=\"{name}\" {attributes}/>")
}

fn gem_state(state: &AppState, group: usize, gem: usize) -> Result<GemState, Failure> {
    let states = state.skill_group_gem_states(group)?;
    Ok(states.gems.into_iter().nth(gem).ok_or("no state")?)
}

/// The text of the lines of the tooltip of a gem of the build.
fn tooltip_texts(state: &AppState, group: usize, gem: usize) -> Result<Vec<String>, Failure> {
    let tooltip = state.socketed_gem_tooltip(group, gem)?;
    let line_text =
        |line: &crate::GemTooltipLine| line.spans.iter().map(|span| span.text.as_str()).collect();
    Ok(tooltip.lines.iter().map(line_text).collect())
}

#[test]
fn a_gem_level_has_the_bonuses_of_modifiers() -> Result<(), Failure> {
    for game in [Game::Poe1, Game::Poe2] {
        let group = format!(
            "<Skill enabled=\"true\">{}</Skill>",
            gem("Firebolt", "level=\"12\" quality=\"5\"")
        );
        let state = state(game, &group)?;
        let lines = tooltip_texts(&state, 0, 0)?;
        let level_lines = [
            "Level: 14",
            "12 Levels from Gem",
            "+2 Levels from Global Modifiers",
        ];
        let start = lines.iter().position(|line| line == "Level: 14");
        let shown = start.and_then(|start| lines.get(start..start + level_lines.len()));
        assert_eq!(
            shown,
            Some(&level_lines.map(str::to_owned)[..]),
            "{game}: {lines:?}"
        );
        assert!(
            lines.contains(&"Quality: +5%".to_owned()),
            "{game}: {lines:?}"
        );
        let gem = gem_state(&state, 0, 0)?;
        assert_eq!((gem.level, gem.quality), (14, 5), "{game}");
        let bonus = GemBonus {
            source: GemBonusSource::Global,
            amount: 2,
        };
        assert_eq!(gem.level_bonuses, [bonus], "{game}");
        assert_eq!(gem.quality_bonuses, []);
        assert_eq!(gem.inactive, None);
    }
    Ok(())
}

#[test]
fn a_corrupted_poe2_gem_has_the_level_of_its_corruption() -> Result<(), Failure> {
    let group = format!(
        "<Skill enabled=\"true\">{}</Skill>",
        gem(
            "Firebolt",
            "level=\"12\" corrupted=\"true\" corruptLevel=\"-1\""
        )
    );
    let gem = gem_state(&state(Game::Poe2, &group)?, 0, 0)?;
    assert_eq!(gem.level, 13);
    let sources: Vec<_> = gem
        .level_bonuses
        .iter()
        .map(|bonus| (bonus.source, bonus.amount))
        .collect();
    assert_eq!(
        sources,
        [
            (GemBonusSource::Corruption, -1),
            (GemBonusSource::Global, 2)
        ]
    );
    Ok(())
}

#[test]
fn a_gem_that_does_nothing_has_the_reason() -> Result<(), Failure> {
    for game in [Game::Poe1, Game::Poe2] {
        let gems = [
            gem("Firebolt", "level=\"1\""),
            gem("AddedFire", "level=\"1\""),
            gem("AwakenedAddedFire", "level=\"1\""),
            gem("Melee", "level=\"1\""),
            gem("Firebolt", "level=\"1\" enabled=\"false\""),
        ];
        let gems = gems.concat();
        let groups = format!(
            "<Skill enabled=\"true\">{gems}</Skill><Skill enabled=\"false\">{gems}</Skill>\
             <Skill enabled=\"true\">{}</Skill>",
            gem("AddedFire", "level=\"1\"")
        );
        let state = state(game, &groups)?;
        let reason = |group, gem| gem_state(&state, group, gem).map(|gem| gem.inactive);
        assert_eq!(reason(0, 0)?, None, "{game}");
        assert_eq!(reason(0, 1)?, Some(InactiveGem::Superseded), "{game}");
        assert_eq!(reason(0, 2)?, None, "{game}");
        assert_eq!(reason(0, 3)?, Some(InactiveGem::CannotApply), "{game}");
        assert_eq!(reason(0, 4)?, Some(InactiveGem::Disabled), "{game}");
        assert_eq!(reason(1, 0)?, Some(InactiveGem::GroupDisabled), "{game}");
        assert_eq!(reason(1, 4)?, Some(InactiveGem::Disabled), "{game}");
        // A support without an active skill in its group has no reason, like upstream.
        assert_eq!(reason(2, 0)?, None, "{game}");
        assert!(state.socketed_gem_tooltip(0, 9).is_err());
    }
    Ok(())
}

#[test]
fn an_attack_without_its_weapon_has_the_reason() -> Result<(), Failure> {
    for game in [Game::Poe1, Game::Poe2] {
        let gems = [
            gem("BowShot", "level=\"1\""),
            gem("Firebolt", "level=\"1\""),
        ];
        let group = format!("<Skill enabled=\"true\">{}</Skill>", gems.concat());
        let mut state = state(game, &group)?;
        assert_eq!(gem_state(&state, 0, 0)?.inactive, None, "{game}");
        state.unequip_slot("Weapon 1")?;
        let inactive = gem_state(&state, 0, 0)?.inactive;
        assert_eq!(inactive, Some(InactiveGem::Unusable), "{game}");
        assert_eq!(gem_state(&state, 0, 1)?.inactive, None, "{game}");
    }
    Ok(())
}

#[test]
fn each_active_skill_lists_its_gem_then_the_supports_that_apply() -> Result<(), Failure> {
    for game in [Game::Poe1, Game::Poe2] {
        let gems = [
            gem("BowShot", "level=\"1\""),
            gem("Firebolt", "level=\"1\""),
            gem("AddedFire", "level=\"1\""),
            gem("Melee", "level=\"1\""),
        ];
        let group = format!("<Skill enabled=\"true\">{}</Skill>", gems.concat());
        let state = state(game, &group)?;
        let skills = state.skill_group_gem_states(0)?.active_skills;
        let effects: Vec<Vec<_>> = skills
            .iter()
            .map(|skill| {
                let effects = skill.effects.iter();
                effects
                    .map(|effect| (effect.name.as_str(), effect.gem))
                    .collect()
            })
            .collect();
        let expected = [
            vec![("BowShot", Some(0)), ("Melee", Some(3))],
            vec![("Firebolt", Some(1)), ("AddedFire", Some(2))],
        ];
        assert_eq!(effects, expected, "{game}");
    }
    Ok(())
}
