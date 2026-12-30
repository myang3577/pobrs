//! Tests for the effects of quality on gems, and for the passive that gives the additional ones.

use super::*;

/// The effects of quality on the gem `name`, and its additional effects with their passive.
fn quality(
    database: &Database,
    name: &str,
) -> Result<(Vec<TextBlock>, Option<AdditionalQuality>), Box<dyn std::error::Error>> {
    let details = database.details(DatabaseCategory::Gems, name)?;
    match section(&details, "Quality") {
        Some(SectionBody::Quality { normal, additional }) => {
            Ok((normal.clone(), additional.clone()))
        }
        _ => Err(format!("{name} has no quality").into()),
    }
}

#[test]
fn the_passive_for_additional_quality_effects_lists_each_gem_once() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let details = database.details(DatabaseCategory::Passives, "Advanced Thaumaturgy")?;
    let [
        DetailSection {
            body: SectionBody::Effects { groups, .. },
            ..
        },
    ] = details.sections.as_slice()
    else {
        return Err("no list of effects".into());
    };
    let labels: Vec<&str> = groups.iter().map(|group| group.title.as_str()).collect();
    let expected = [
        "Strength",
        "Dexterity",
        "Intelligence",
        "Strength and Dexterity",
        "Strength and Intelligence",
        "Dexterity and Intelligence",
        "No attribute",
    ];
    assert_eq!(labels, expected);
    let mut shown: Vec<&str> = links(&details).map(|link| link.id.key.as_str()).collect();
    shown.sort_unstable();
    assert!(links(&details).all(|link| database.has(&link.id)));

    let game_data = database.session.lock()?.game_data_shared(Game::Poe2);
    let data = &game_data.as_ref().ok_or("no game data")?.data;
    let has_effect = |key: &str| {
        data.gem_by_id(key).is_some_and(|gem| {
            let granted = std::iter::once(&gem.granted_effect_id);
            let mut skills = granted.chain(&gem.additional_granted_effect_ids);
            skills.any(|id| {
                let skill = data.skill_by_id(id);
                skill.is_some_and(|skill| !skill.alt_quality_stats.is_empty())
            })
        })
    };
    let gems = database.entries(DatabaseCategory::Gems).iter();
    let mut keys: Vec<&str> = gems
        .map(|gem| gem.key.as_str())
        .filter(|key| has_effect(key))
        .collect();
    keys.sort_unstable();
    assert_eq!(shown, keys);

    let blue = groups
        .iter()
        .find(|group| group.title == "Intelligence")
        .ok_or("no blue gems")?;
    let spark = blue.rows.iter().find(|effect| effect.entry.name == "Spark");
    let spark = spark.ok_or("no Spark")?;
    assert_eq!(spark.effects[0].lines, ["Fires +3 Projectiles"]);
    Ok(())
}

#[test]
fn other_passives_do_not_list_the_quality_effects() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let details = database.details(DatabaseCategory::Passives, "Resolute Technique")?;
    assert_eq!(details.sections, []);
    Ok(())
}

#[test]
fn a_poe2_gem_shows_its_quality_effects_and_the_passive_for_the_additional_one() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let effect = |skill: Option<&str>, lines: &[&str]| TextBlock {
        heading: skill.map(str::to_owned),
        lines: lines.iter().map(|&line| line.to_owned()).collect(),
    };
    let (normal, additional) = quality(&database, "Arc")?;
    assert_eq!(normal, [effect(None, &["Chains +2 times"])]);
    let additional = additional.ok_or("Arc has no additional effect")?;
    let chain = "Projectiles deal 2% more Damage with Hits for each remaining Chain";
    assert_eq!(additional.effects, [effect(None, &[chain])]);
    assert_eq!(additional.passive.name, "Advanced Thaumaturgy");
    assert!(database.has(&additional.passive.id));

    let additional = |name: &str| -> Result<Vec<TextBlock>, Box<dyn std::error::Error>> {
        let (_, additional) = quality(&database, name)?;
        Ok(additional.ok_or("no additional effect")?.effects)
    };
    // The effect belongs to another skill of the gem.
    let darkness = "+2 seconds to Engulfed in Darkness duration";
    assert_eq!(
        additional("Blade of Night")?,
        [effect(Some("Grasp of Darkness"), &[darkness])]
    );
    // One description has both stats.
    let eclipse = [
        "+2 seconds to Darkness loss grace period",
        "+2 Darkness lost per second",
    ];
    assert_eq!(additional("Eclipse")?, [effect(None, &eclipse)]);
    // The scopes of the skill do not describe the stat.
    let fire = "Gains 20% of Physical damage as Fire damage";
    assert_eq!(additional("Seismic Cry")?, [effect(None, &[fire])]);
    Ok(())
}
