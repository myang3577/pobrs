//! Tests for skill group clipboard formatting and parsing.

use pob_build::{GemCorruption, GroupWeaponSets};
use pob_core::build_xml::{SkillCount, SkillWeaponSets};

use super::clipboard::{format_skill_group, parse_skill_group_text};
use super::{GemFields, GemView, SkillGroupView, test_skill_group};

fn sample_gem(name: &str) -> GemView {
    GemView {
        name_spec: name.to_owned(),
        level: Some(20),
        quality: Some(20),
        fields: GemFields::ALL,
        enabled: true,
        count: SkillCount::ONE,
        is_support: false,
        skill_id: None,
        base_id: None,
        color: Some("int".to_owned()),
        uncut_support_level: None,
        vaal_skills: Vec::new(),
        corruption: None,
        is_granted: false,
        err_msg: None,
    }
}

fn sample_group() -> SkillGroupView {
    test_skill_group(Some("Body Armour"), Some("Main"), vec![sample_gem("Arc")])
}

#[test]
fn round_trips_poe1_and_poe2_clipboard_format() {
    let mut group = sample_group();
    let mut support = sample_gem("Spell Echo");
    support.enabled = false;
    support.quality = Some(0);
    support.count = SkillCount::from(2);
    support.corruption = Some(GemCorruption::LevelUp);
    group.gems.push(support);
    group.weapon_sets = Some(GroupWeaponSets {
        sets: SkillWeaponSets {
            set1: true,
            set2: false,
            set3: true,
        },
        count: 3,
        valid: [true, true, true],
        fixed: None,
    });

    let text = format_skill_group(&group);
    assert!(text.contains("Label: Main\r\n"));
    assert!(text.contains("Slot: Body Armour\r\n"));
    assert!(text.contains("Weapon Set: Sets 1, 3\r\n"));
    assert!(text.contains("Arc 20/20  1\r\n"));
    assert!(text.contains("Spell Echo 20/0 DISABLED 2 C+1\r\n"));

    let parsed = parse_skill_group_text(&text);
    assert!(parsed.is_some());
    let Some(parsed) = parsed else {
        return;
    };
    assert_eq!(parsed.label.as_deref(), Some("Main"));
    assert_eq!(parsed.slot.as_deref(), Some("Body Armour"));
    assert_eq!(
        parsed.weapon_sets,
        SkillWeaponSets {
            set1: true,
            set2: false,
            set3: true,
        }
    );
    assert_eq!(parsed.gems.len(), 2);
    assert_eq!(parsed.gems[0].name_spec, "Arc");
    assert!(parsed.gems[0].enabled);
    assert_eq!(parsed.gems[1].name_spec, "Spell Echo");
    assert!(!parsed.gems[1].enabled);
    assert_eq!(parsed.gems[1].count, SkillCount::from(2));
    assert_eq!(parsed.gems[1].corruption, GemCorruption::LevelUp);
}

#[test]
fn copy_and_paste_keep_fractional_counts() {
    let mut group = sample_group();
    group.gems[0].count = SkillCount::new(1.5).unwrap_or_default();
    let text = format_skill_group(&group);
    assert!(text.contains("Arc 20/20  1.5\r\n"), "{text}");
    let counts = |text: &str| {
        parse_skill_group_text(text).map(|group| {
            group
                .gems
                .iter()
                .map(|gem| gem.count.get())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(counts(&text), Some(vec![1.5]));
    assert_eq!(counts("Spark 20/0  2.25C\r\n"), Some(vec![2.25]));
    assert_eq!(counts("Spark 20/0  0.5\r\n"), Some(vec![0.5]));
    assert_eq!(counts("Spark 20/0  0\r\n"), Some(vec![0.0]));
    assert_eq!(
        counts(r#"{"gems":[{"name_spec":"Spark","count":2.5}]}"#),
        Some(vec![2.5])
    );
    assert_eq!(
        counts(r#"{"gems":[{"name_spec":"Spark","count":0.5},{"name_spec":"Arc","count":0}]}"#),
        Some(vec![0.5, 0.0])
    );
    assert_eq!(
        counts(r#"{"gems":[{"name_spec":"Spark"},{"name_spec":"Arc","count":-1}]}"#),
        Some(vec![1.0, 1.0])
    );
}

#[test]
fn keeps_hyphenated_gem_names() {
    let text = "Slot: Weapon\r\nIce-Tipped Arrows 20/0  1\r\nSelf-Destruct 1/0 DISABLED 1\r\n";
    let gems = parse_skill_group_text(text).map(|group| group.gems);
    let names: Vec<&str> = gems
        .iter()
        .flatten()
        .map(|gem| gem.name_spec.as_str())
        .collect();
    assert_eq!(names, ["Ice-Tipped Arrows", "Self-Destruct"]);
    let enabled: Vec<bool> = gems.iter().flatten().map(|gem| gem.enabled).collect();
    assert_eq!(enabled, [true, false]);
}

#[test]
fn parses_json_and_rejects_non_skill_payloads() {
    let json = r#"{"label":"Boss","slot":"Helmet","enabled":false,"include_in_full_dps":true,"weapon_sets":"Set 2","gems":[{"name_spec":"Fireball","level":0,"quality":23,"count":0,"corruption":"level_down"}]}"#;
    let parsed = parse_skill_group_text(json);
    assert!(parsed.is_some());
    let Some(parsed) = parsed else {
        return;
    };
    assert!(!parsed.enabled);
    assert!(parsed.include_in_full_dps);
    assert_eq!(parsed.weapon_sets, SkillWeaponSets::only(2));
    assert_eq!(parsed.gems[0].level, 1);
    assert_eq!(parsed.gems[0].count, SkillCount::from(0));
    assert_eq!(parsed.gems[0].corruption, GemCorruption::LevelDown);

    assert!(parse_skill_group_text("https://pobb.in/abc").is_none());
    assert!(parse_skill_group_text("Rarity: Rare\nHubris Circlet").is_none());
    assert!(parse_skill_group_text("").is_none());
}

#[test]
fn parses_skill_id_prefix_and_spectre_companion_names() {
    let text = "\
        skillId:LightningSpearPlayer Lightning Spear 20/7  2 C +1\r\n\
        Spectre: Vaal Guard 19/10  1\r\n\
        Companion: Diretusk Boar 18/0 DISABLED 1\r\n";
    let parsed = parse_skill_group_text(text);
    assert!(parsed.is_some());
    let Some(parsed) = parsed else {
        return;
    };
    assert_eq!(parsed.gems.len(), 3);
    assert_eq!(
        parsed.gems[0].skill_id.as_deref(),
        Some("LightningSpearPlayer")
    );
    assert_eq!(parsed.gems[0].name_spec, "Lightning Spear");
    assert_eq!((parsed.gems[0].level, parsed.gems[0].quality), (20, 7));
    assert_eq!(parsed.gems[0].count, SkillCount::from(2));
    assert_eq!(parsed.gems[0].corruption, GemCorruption::LevelUp);
    assert_eq!(parsed.gems[1].skill_id, None);
    assert_eq!(parsed.gems[1].name_spec, "Spectre: Vaal Guard");
    assert_eq!(parsed.gems[2].name_spec, "Companion: Diretusk Boar");
    assert!(!parsed.gems[2].enabled);
}
