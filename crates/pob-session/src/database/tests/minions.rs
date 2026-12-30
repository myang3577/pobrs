//! The minions of gems and the triggered skills of loyalty tattoos.

use pob_build::{BuildState, CalcsSkillTarget, GemPick, GemUpdate, calcs_view};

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
            .any(|m| m.heading.as_deref() == Some("Summoned Skeleton · Level 70"))
    );
    assert!(
        minions
            .iter()
            .any(|m| m.heading.as_deref() == Some("Summoned Skeleton Archer · Level 70"))
    );
    Ok(())
}

#[test]
fn poe1_minions_follow_the_gem_level() -> TestResult {
    check_minions(Game::Poe1, 60)
}

#[test]
fn poe2_minions_follow_the_gem_level() -> TestResult {
    check_minions(Game::Poe2, 33)
}

fn check_minions(game: Game, count: usize) -> TestResult {
    let db = Database::open(game)?;
    let data = db.game_data()?;
    let entries = db.entries(DatabaseCategory::Gems);
    let minion_gems = entries
        .iter()
        .filter(|entry| !data.gem_minions(&entry.key, 20, 0).is_empty());
    assert_eq!(minion_gems.count(), count);
    if game == Game::Poe2 {
        let hound = db.details(DatabaseCategory::Gems, "Summon Infernal Hound")?;
        let EntryCard::Gem(hound) = hound.card else {
            return Err("missing hound".into());
        };
        assert_eq!(hound.preview.minions.len(), 1);
    }
    let EntryCard::Gem(card) = db.details(DatabaseCategory::Gems, "Raise Zombie")?.card else {
        return Err("missing gem".into());
    };
    let pick = GemPick {
        name: &card.name,
        gem_id: Some(&card.gem_id),
        skill_id: Some(&card.skill_id),
    };
    let low = db.session.database_gem_preview(game, &pick, 1, 0)?;
    let high = db.session.database_gem_preview(game, &pick, 20, 0)?;
    let [low] = low.minions.as_slice() else {
        return Err("missing zombie".into());
    };
    let [high] = high.minions.as_slice() else {
        return Err("missing zombie".into());
    };
    assert_ne!(low.lines, high.lines);
    assert!(
        low.lines
            .iter()
            .any(|line| line.starts_with("Gem level 1 · Life: "))
    );
    assert!(
        high.lines
            .iter()
            .any(|line| line.starts_with("Gem level 20 · Life: "))
    );
    assert!(high.lines.iter().any(|line| line.starts_with("Skills: ")));
    assert!(
        high.lines
            .iter()
            .any(|line| line.starts_with("Attack time: "))
    );
    let level = if game == Game::Poe1 { 70 } else { 40 };
    assert_eq!(high.heading, Some(format!("Raised Zombie · Level {level}")));
    compare_calcs(&db, &pick, high)
}

fn compare_calcs(db: &Database, pick: &GemPick<'_>, minion: &TextBlock) -> TestResult {
    let data = db.game_data()?;
    let mut state = BuildState::new();
    state.load_game_data(data.clone());
    state.new_build(db.game)?;
    state.add_skill_group(None, None)?;
    state.add_gem(0, pick)?;
    state.update_gem(
        0,
        0,
        GemUpdate {
            level: Some(20),
            quality: Some(0),
            ..GemUpdate::default()
        },
    )?;
    let target = CalcsSkillTarget {
        show_minion: true,
        ..CalcsSkillTarget::default()
    };
    let view = calcs_view(
        state.active_build().ok_or("no build")?,
        &data,
        &target,
        None,
    )?;
    assert!(view.has_minion);
    let output = &view.output;
    let stat = |key: &str| output.stat(key).ok_or_else(|| format!("missing {key}"));
    let life = stat("Minion.Life")?;
    let min = stat("Minion.MainHand.PhysicalMinBase")?;
    let max = stat("Minion.MainHand.PhysicalMaxBase")?;
    let whole = |n: f64| pob_format::localize_number(&format!("{n:.0}"));
    assert!(
        minion
            .lines
            .contains(&format!("Gem level 20 · Life: {}", whole(life)))
    );
    assert!(minion.lines.contains(&format!(
        "Base physical damage: {}–{}",
        whole(min),
        whole(max)
    )));
    let resistance = |kind: &str| stat(&format!("Minion.{kind}Resist"));
    assert!(minion.lines.contains(&format!(
        "Fire resistance: {}% · Cold: {}%",
        resistance("Fire")?,
        resistance("Cold")?
    )));
    assert!(minion.lines.contains(&format!(
        "Lightning resistance: {}% · Chaos: {}%",
        resistance("Lightning")?,
        resistance("Chaos")?
    )));
    Ok(())
}
