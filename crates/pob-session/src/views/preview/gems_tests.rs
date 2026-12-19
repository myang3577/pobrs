use pob_build::GroupSource;

use super::{PreviewGemGroup, preview_gem_groups};
use crate::BuildView;
use crate::tests::loaded_state;
use crate::views::skill_views::{GemView, SkillGroupView};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The fixture build: one group `Main` in `Weapon 1` with Cleave 20/5.
fn fixture() -> Result<BuildView, Box<dyn std::error::Error>> {
    Ok(loaded_state()?.build_view()?.ok_or("no build view")?)
}

fn first_group(build: &BuildView) -> Result<SkillGroupView, Box<dyn std::error::Error>> {
    Ok(build
        .skills
        .first()
        .ok_or("the fixture has a group")?
        .clone())
}

/// A group of the template without label, slot, active skills, and gems.
fn bare_group(template: &SkillGroupView) -> SkillGroupView {
    let mut group = template.clone();
    group.label = None;
    group.slot = None;
    group.active_skills.clear();
    group.active_skill_gems.clear();
    group.gems.clear();
    group
}

fn gem(template: &GemView, name: &str, is_support: bool) -> GemView {
    let mut gem = template.clone();
    name.clone_into(&mut gem.name_spec);
    gem.is_support = is_support;
    gem
}

fn titles<'a>(groups: &[PreviewGemGroup<'a>]) -> Vec<(&'a str, Option<&'a str>)> {
    groups
        .iter()
        .map(|group| (group.title, group.slot_badge))
        .collect()
}

#[test]
fn shows_gem_names_colors_and_level_quality() -> TestResult {
    let mut build = fixture()?;
    if let Some(gem) = build
        .skills
        .first_mut()
        .and_then(|group| group.gems.first_mut())
    {
        gem.color = Some("str".to_owned());
    }
    let groups = preview_gem_groups(&build);
    let [group] = groups.as_slice() else {
        return Err("one group".into());
    };
    assert_eq!((group.title, group.slot_badge), ("Main", Some("Weapon 1")));
    assert!(group.is_main && group.enabled);
    let gem = group.gems.first().ok_or("a gem")?;
    assert_eq!(
        (gem.name, gem.color, gem.level_quality.as_deref()),
        ("Cleave", Some("str"), Some("20/5"))
    );
    Ok(())
}

#[test]
fn titles_groups_by_label_slot_or_first_skill() -> TestResult {
    let mut build = fixture()?;
    let template = first_group(&build)?;
    let gem_template = template.gems.first().ok_or("a gem")?.clone();
    let mut same_slot = template.clone();
    same_slot.label = Some("Weapon 1".to_owned());
    let mut slot_only = bare_group(&template);
    slot_only.slot = Some("Helmet".to_owned());
    let mut first_gem = bare_group(&template);
    first_gem.gems = vec![gem(&gem_template, "Fireball", false)];
    let mut first_skill = bare_group(&template);
    first_skill.label = Some("  ".to_owned());
    first_skill.active_skills = vec!["Arc".to_owned()];
    first_skill.active_skill_gems = vec![3];
    build.skills = vec![
        template,
        same_slot,
        slot_only,
        first_gem,
        first_skill,
        bare_group(&first_group(&build)?),
    ];
    assert_eq!(
        titles(&preview_gem_groups(&build)),
        [
            ("Main", Some("Weapon 1")),
            ("Weapon 1", None),
            ("Helmet", None),
            ("Fireball", None),
            ("Arc", None),
            ("Skill group", None),
        ]
    );
    Ok(())
}

#[test]
fn lists_active_gems_before_supports_and_names_granted_gems() -> TestResult {
    let mut build = fixture()?;
    let mut group = first_group(&build)?;
    let template = group.gems.first().ok_or("a gem")?.clone();
    let mut granted = gem(&template, "", false);
    granted.skill_id = Some("EnemyExplode".to_owned());
    let mut unknown = gem(&template, "", false);
    unknown.skill_id = Some("UnknownSkill".to_owned());
    group.gems = vec![
        gem(&template, "Melee Physical Damage", true),
        granted,
        gem(&template, "Brutality", true),
        unknown,
    ];
    group.active_skills = vec![String::new(), "Explode".to_owned()];
    group.active_skill_gems = vec![1, 1];
    build.skills = vec![group];
    let groups = preview_gem_groups(&build);
    let names: Vec<_> = groups
        .iter()
        .flat_map(|group| group.gems.iter().map(|gem| (gem.name, gem.is_support)))
        .collect();
    assert_eq!(
        names,
        [
            ("Explode", false),
            ("UnknownSkill", false),
            ("Melee Physical Damage", true),
            ("Brutality", true),
        ]
    );
    Ok(())
}

#[test]
fn a_gem_without_name_or_skill_takes_the_group_label() -> TestResult {
    let mut build = fixture()?;
    let mut group = first_group(&build)?;
    let template = group.gems.first().ok_or("a gem")?.clone();
    let mut nameless = gem(&template, "", false);
    nameless.skill_id = None;
    group.gems = vec![nameless.clone()];
    let mut unlabelled = bare_group(&group);
    unlabelled.gems = vec![nameless];
    build.skills = vec![group, unlabelled];
    let names: Vec<_> = preview_gem_groups(&build)
        .iter()
        .flat_map(|group| group.gems.iter().map(|gem| gem.name))
        .collect();
    assert_eq!(names, ["Main", "Skill"]);
    Ok(())
}

#[test]
fn formats_level_and_quality() -> TestResult {
    let mut build = fixture()?;
    let mut group = first_group(&build)?;
    let template = group.gems.first().ok_or("a gem")?.clone();
    group.gems = [
        (Some(20), Some(5)),
        (Some(1), None),
        (None, Some(23)),
        (None, None),
    ]
    .into_iter()
    .map(|(level, quality)| GemView {
        level,
        quality,
        ..template.clone()
    })
    .collect();
    build.skills = vec![group];
    let texts: Vec<_> = preview_gem_groups(&build)
        .iter()
        .flat_map(|group| group.gems.iter().map(|gem| gem.level_quality.clone()))
        .collect();
    assert_eq!(
        texts,
        [
            Some("20/5".to_owned()),
            Some("1".to_owned()),
            Some("23%".to_owned()),
            None
        ]
    );
    Ok(())
}

#[test]
fn marks_the_clamped_main_group_disabled_groups_and_granted_sources() -> TestResult {
    let mut build = fixture()?;
    let user = first_group(&build)?;
    let mut granted = user.clone();
    granted.enabled = false;
    granted.source = Some("Item:3:Doom Bite, Steel Ring".to_owned());
    granted.granted_by = Some(GroupSource {
        name: "Doom Bite, Steel Ring".to_owned(),
    });
    granted.imbued_support = Some("Added Fire Damage".to_owned());
    build.skills = vec![user, granted];
    build.main_socket_group = 9;
    let groups = preview_gem_groups(&build);
    let marks: Vec<_> = groups
        .iter()
        .map(|group| {
            (
                group.is_main,
                group.enabled,
                group.source,
                group.imbued_support,
            )
        })
        .collect();
    assert_eq!(
        marks,
        [
            (false, true, None, None),
            (
                true,
                false,
                Some("Doom Bite, Steel Ring"),
                Some("Added Fire Damage")
            ),
        ]
    );
    build.skills.clear();
    assert_eq!(
        preview_gem_groups(&build).len(),
        0,
        "a build without groups"
    );
    Ok(())
}
