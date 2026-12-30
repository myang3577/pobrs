//! The minions of gems and the triggered skills of loyalty tattoos.

use std::sync::Arc;

use pob_build::{
    BuildState, CalcsSkillTarget, CalcsView, GameData, GemOption, GemPick, GemUpdate, calcs_view,
};

use super::*;

#[test]
fn each_loyalty_tattoo_shows_the_skill_it_triggers() -> TestResult {
    let db = Database::open(Game::Poe1)?;
    let mut count = 0;
    for entry in db.entries(DatabaseCategory::Tattoos) {
        let EntryCard::Tattoo { skills, .. } =
            db.details(DatabaseCategory::Tattoos, &entry.name)?.card
        else {
            return Err("missing tattoo card".into());
        };
        if let Some(name) = entry.name.strip_prefix("Loyalty Tattoo of ") {
            let [(_, tooltip)] = skills.as_slice() else {
                return Err(format!("missing skill for {name}").into());
            };
            assert_eq!(tooltip.name, format!("Summon Spirit of {name}"));
            assert_ne!(tooltip.lines, []);
            count += 1;
        } else {
            assert_eq!(skills, [], "{}", entry.name);
        }
    }
    assert_eq!(count, 10);
    Ok(())
}

#[test]
fn a_vaal_gem_shows_the_minions_of_both_skills() -> TestResult {
    let db = Database::open(Game::Poe1)?;
    let EntryCard::Gem(card) = db
        .details(DatabaseCategory::Gems, "Vaal Summon Skeletons")?
        .card
    else {
        return Err("missing gem".into());
    };
    let minions = &card.preview.minions;
    assert_eq!(minions.len(), 4);
    assert!(
        minions
            .iter()
            .any(|m| m.name == "Summoned Skeleton" && m.level == 70)
    );
    assert!(
        minions
            .iter()
            .any(|m| m.name == "Summoned Skeleton Archer" && m.level == 70)
    );
    Ok(())
}

#[test]
fn the_minions_of_poe1_gems_have_the_stats_of_the_calcs_page() -> TestResult {
    check_minions(Game::Poe1, (60, 56))
}

#[test]
fn the_minions_of_poe2_gems_have_the_stats_of_the_calcs_page() -> TestResult {
    check_minions(Game::Poe2, (33, 22))
}

/// Compares the first minion of each gem with the Calcs page, which does not show the minions of a
/// Vaal gem or of a gem that the Skills page hides. `counts` has the gems with minions and those
/// that the Calcs page shows.
fn check_minions(game: Game, counts: (usize, usize)) -> TestResult {
    let db = Database::open(game)?;
    let data = db.game_data()?;
    let mut found = (0, 0);
    for gem in data.reference_gems() {
        // Quality gives some minions more life.
        let minions = data.gem_minions(&gem.gem_id, gem.default_level, 20);
        let Some(minion) = minions.first() else {
            continue;
        };
        found.0 += 1;
        let Some(view) = calcs(&data, &gem)? else {
            continue;
        };
        found.1 += 1;
        let stat = |key: &str| view.output.stat(&format!("Minion.{key}"));
        let name = &gem.name;
        // A minion that enemies cannot damage has a life of 1.
        assert_eq!(Some(minion.life.unwrap_or(1.0)), stat("Life"), "{name}");
        assert_eq!(Some(minion.def.fire_resist), stat("FireResist"), "{name}");
        assert_eq!(Some(minion.def.chaos_resist), stat("ChaosResist"), "{name}");
        if gem.name == "Raise Zombie" {
            let base = (
                stat("MainHand.PhysicalMinBase"),
                stat("MainHand.PhysicalMaxBase"),
            );
            assert_eq!((Some(minion.damage.0), Some(minion.damage.1)), base);
        }
    }
    assert_eq!(found, counts);
    Ok(())
}

/// The Calcs page of a new build that has only `gem`. `None` when it shows no minion.
fn calcs(
    data: &Arc<GameData>,
    gem: &GemOption,
) -> Result<Option<CalcsView>, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(data.clone());
    state.new_build(data.game)?;
    state.add_skill_group(None, None)?;
    let pick = GemPick {
        name: &gem.name,
        gem_id: Some(&gem.gem_id),
        skill_id: Some(&gem.skill_id),
    };
    state.add_gem(0, &pick)?;
    let update = GemUpdate {
        level: Some(gem.default_level),
        quality: Some(20),
        ..GemUpdate::default()
    };
    state.update_gem(0, 0, update)?;
    let target = CalcsSkillTarget {
        show_minion: true,
        ..CalcsSkillTarget::default()
    };
    let build = state.active_build().ok_or("no build")?;
    let view = calcs_view(build, data, &target, None)?;
    Ok(view.has_minion.then_some(view))
}

#[test]
fn the_minions_follow_the_level_and_the_quality_of_the_gem() -> TestResult {
    let db = Database::open(Game::Poe2)?;
    let gems = db.game_data()?.reference_gems();
    let gem = gems.iter().find(|gem| gem.name == "Summon Infernal Hound");
    let gem = gem.ok_or("no hound")?;
    let pick = GemPick {
        name: &gem.name,
        gem_id: Some(&gem.gem_id),
        skill_id: Some(&gem.skill_id),
    };
    let hound = |level, quality| {
        let preview = db
            .session
            .database_gem_preview(Game::Poe2, &pick, level, quality)?;
        let hound = preview.minions.into_iter().next();
        let hound = hound.ok_or("no minion")?;
        let life = hound.rows.into_iter().find(|(name, _)| *name == "Life");
        Ok::<_, Box<dyn std::error::Error>>((hound.level, life.ok_or("no life")?.1))
    };
    assert_eq!(hound(20, 0)?, (40, "2,191".to_owned()));
    assert_eq!(hound(20, 20)?, (40, "2,629".to_owned()));
    assert_ne!(hound(1, 0)?.0, 40);
    Ok(())
}
