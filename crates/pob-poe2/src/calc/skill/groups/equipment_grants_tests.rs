use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use super::tests::{item_groups, sigil_gem, skill_entry};

pub(super) fn data() -> Result<GameDataBundle, String> {
    let skills = [
        ("Melee1HSwordPlayer", "Sword Strike"),
        ("MeleeSwordSwordPlayer", "Dual Sword Strike"),
        ("MeleeSwordShieldPlayer", "Sword and Shield Strike"),
        ("MeleeDaggerPlayer", "Dagger Strike"),
        ("Melee2HSwordPlayer", "Two-Handed Sword Strike"),
        ("Melee1HMacePlayer", "Mace Strike"),
        ("MeleeSpearPlayer", "Spear Stab"),
        ("MeleeSpearOffHandPlayer", "Spear Stab"),
        ("SpearThrowPlayer", "Spear Throw"),
        ("ShrapnelTrapThrowPlayer", "Shrapnel Trap"),
        ("ParryPlayer", "Parry"),
        ("ParryDaggerPlayer", "Parry"),
        ("ParrySwordPlayer", "Parry"),
        ("ParrySwordTwoHandPlayer", "Parry"),
        ("ShieldBlockPlayer", "Raise Shield"),
        ("BloodbarrierPlayer", "Bloodbarrier"),
        ("SupportMinionPactPlayer", "Minion Pact I"),
    ];
    let mut gems = Vec::new();
    let mut effects = Vec::new();
    for (id, name) in skills {
        let is_support = id.starts_with("Support");
        let mut gem = sigil_gem();
        gem["id"] = json!(format!("Gem/{id}"));
        gem["name"] = json!(name);
        gem["granted_effect_id"] = json!(id);
        gem["is_support"] = json!(is_support);
        gems.push(gem);
        let mut effect = skill_entry(id, name, 20);
        if is_support {
            // Saved groups name their supports, and names only find socketable gems.
            effect["is_support"] = json!(true);
            effect["origin"] = json!("gem");
        }
        effects.push(effect);
    }
    let grant = |id, off_hand_only| json!({"skill_id": id, "off_hand_only": off_hand_only});
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": bases(),
        "gems": gems,
        "skills": effects,
        "character_skill_display_mods": {
            "Buckler": {"grants skill: parry": grant("ParryPlayer", false)},
            "Crest Shield": {"grants skill: raise shield": grant("ShieldBlockPlayer", false)},
            "Targe": {
                "grants skill: parry": grant("ParryPlayer", false),
                "grants skill: raise shield": grant("ShieldBlockPlayer", false)
            },
            "Tower Shield": {"grants skill: raise shield": grant("ShieldBlockPlayer", false)},
            "One Hand Sword": {"grants skill: parry": grant("ParrySwordPlayer", true)},
            "Two Hand Sword": {"grants skill: parry": grant("ParrySwordTwoHandPlayer", false)},
            "Dagger": {"grants skill: parry": grant("ParryDaggerPlayer", true)},
            "Spear": {"grants skill: spear throw": grant("SpearThrowPlayer", false)},
            "Trap": {"grants skill: shrapnel trap": grant("ShrapnelTrapThrowPlayer", false)}
        }
    })))
    .map_err(|err| err.to_string())
}

fn bases() -> Vec<Value> {
    let base = |name, item_type, tag, implicit: Option<&str>| {
        // The exported one handed martial weapons have the `one_hand_weapon` tag.
        let one_hand = matches!(
            item_type,
            "One Hand Sword" | "One Hand Mace" | "Dagger" | "Spear"
        );
        let tags = if one_hand {
            vec![tag, "one_hand_weapon"]
        } else {
            vec![tag]
        };
        let mut base = json!({
            "name": name, "item_type": item_type, "tags": tags, "implicit": implicit,
            "implicit_mod_types": [], "req_level": 1, "req_str": 0, "req_dex": 0,
            "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false
        });
        if !matches!(
            item_type,
            "Buckler" | "Crest Shield" | "Ring" | "Targe" | "Tower Shield"
        ) {
            base["weapon"] = json!({
                "attack_rate_base": 1.5, "crit_chance_base": 5, "phys_min": 4, "phys_max": 8,
                "fire_min": 0, "fire_max": 0, "cold_min": 0, "cold_max": 0,
                "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0, "range": 10
            });
        }
        base
    };
    vec![
        base(
            "Shortsword",
            "One Hand Sword",
            "sword",
            Some("Grants Skill: Parry"),
        ),
        base(
            "Soaring Targe",
            "Targe",
            "targe",
            Some("Grants Skill: Parry"),
        ),
        base(
            "Iron Buckler",
            "Buckler",
            "buckler",
            Some("Grants Skill: Parry"),
        ),
        base(
            "Splintered Tower Shield",
            "Tower Shield",
            "shield",
            Some("Grants Skill: Raise Shield"),
        ),
        base("Iron Ring", "Ring", "ring", None),
        base(
            "Blazon Crest Shield",
            "Crest Shield",
            "crest",
            Some("Grants Skill: Raise Shield"),
        ),
        base(
            "Parrying Dagger",
            "Dagger",
            "dagger",
            Some("Grants Skill: Parry"),
        ),
        base("Montante", "Two Hand Sword", "sword", None),
        base(
            "Balanced Longsword",
            "Two Hand Sword",
            "sword",
            Some("Grants Skill: Parry"),
        ),
        base(
            "Hardwood Spear",
            "Spear",
            "spear",
            Some("Grants Skill: Spear Throw"),
        ),
        base("Wooden Club", "One Hand Mace", "mace", None),
        base(
            "Basket Trap",
            "Trap",
            "trap",
            Some("Grants Skill: Shrapnel Trap"),
        ),
    ]
}

pub(super) fn build(main: &str, off: &str, groups: &str) -> Result<BuildDocument, String> {
    BuildDocument::parse(&format!(
        r#"<PathOfBuilding2><Build level="80"/><Skills><SkillSet id="1">{groups}</SkillSet></Skills>
        <Items activeItemSet="1">
        <Item id="1">Rarity: Normal
{main}</Item>
        <Item id="2">Rarity: Normal
{off}</Item>
        <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Weapon 2" itemId="2"/></ItemSet>
        </Items></PathOfBuilding2>"#
    ))
    .map_err(|err| err.to_string())
}

pub(super) fn ids(groups: &[SkillGroup]) -> Vec<&str> {
    groups
        .iter()
        .filter_map(|group| group.gems[0].skill_id.as_deref())
        .collect()
}

#[test]
fn weapon_pairs_grant_each_equipment_skill_once() -> Result<(), String> {
    let data = data()?;
    let cases: [(_, _, &[&str]); 7] = [
        ("Shortsword", "", &["Melee1HSwordPlayer"]),
        (
            "Shortsword",
            "Shortsword",
            &["MeleeSwordSwordPlayer", "ParrySwordPlayer"],
        ),
        (
            "Shortsword",
            "Soaring Targe",
            &["MeleeSwordShieldPlayer", "ParryPlayer"],
        ),
        (
            "Wooden Club",
            "Blazon Crest Shield",
            &["Melee1HMacePlayer", "ShieldBlockPlayer"],
        ),
        ("Parrying Dagger", "", &["MeleeDaggerPlayer"]),
        ("Montante", "", &["Melee2HSwordPlayer"]),
        ("Basket Trap", "", &["ShrapnelTrapThrowPlayer"]),
    ];
    for (main, off, expected) in cases {
        let doc = build(main, off, "")?;
        let doc = item_groups(&doc, &data).ok_or("expected equipment groups")?;
        assert_eq!(ids(&doc.skill_sets[0].groups), expected, "{main}, {off}");
        if off.ends_with("Shield") || off.ends_with("Targe") {
            assert_eq!(
                doc.skill_sets[0].groups[1].slot.as_deref(),
                Some("Weapon 2")
            );
        }
    }
    Ok(())
}

#[test]
fn buckler_with_other_item_skills_grants_the_shield_parry() -> Result<(), String> {
    let data = data()?;
    let buckler = "Iron Buckler\nImplicits: 1\nGrants Skill: Parry\nInflict Corrupted Blood for 5.55 \
        seconds on Block, dealing 55.5% of your maximum Life as Physical damage per second";
    let cases: [(_, &[&str]); 2] = [
        ("", &["BloodbarrierPlayer", "ParryPlayer"]),
        (
            "Hardwood Spear",
            &[
                "BloodbarrierPlayer",
                "MeleeSpearOffHandPlayer",
                "SpearThrowPlayer",
                "ParryPlayer",
            ],
        ),
    ];
    for (main, expected) in cases {
        let doc = build(main, buckler, "")?;
        let doc = item_groups(&doc, &data).ok_or("expected equipment groups")?;
        let groups = &doc.skill_sets[0].groups;
        assert_eq!(ids(groups), expected, "{main}");
        let parry = groups.last().ok_or("missing Parry")?;
        assert_eq!(parry.slot.as_deref(), Some("Weapon 2"));
    }
    Ok(())
}

#[test]
fn disabled_equipment_implicit_keeps_the_weapon_attack() -> Result<(), String> {
    let data = data()?;
    for (base, text, attack, grant, main) in [
        (
            "Shortsword",
            "Parry",
            "MeleeSwordSwordPlayer",
            "ParrySwordPlayer",
            false,
        ),
        (
            "Soaring Targe",
            "Parry",
            "MeleeSwordShieldPlayer",
            "ParryPlayer",
            false,
        ),
        (
            "Soaring Targe",
            "Raise Shield",
            "MeleeSwordShieldPlayer",
            "ShieldBlockPlayer",
            false,
        ),
        (
            "Balanced Longsword",
            "Parry",
            "Melee2HSwordPlayer",
            "ParrySwordTwoHandPlayer",
            true,
        ),
        (
            "Hardwood Spear",
            "Spear Throw",
            "MeleeSpearPlayer",
            "SpearThrowPlayer",
            true,
        ),
    ] {
        for disabled in ["", "{disabled}"] {
            let item = format!("{base}\nImplicits: 1\n{disabled}Grants Skill: {text}");
            let (main, off) = if main {
                (item.as_str(), "")
            } else {
                ("Shortsword", item.as_str())
            };
            let doc = build(main, off, "")?;
            let doc = item_groups(&doc, &data).ok_or("expected equipment groups")?;
            let expected = if disabled.is_empty() {
                vec![attack, grant]
            } else {
                vec![attack]
            };
            assert_eq!(ids(&doc.skill_sets[0].groups), expected, "{item}");
        }
    }
    Ok(())
}

#[test]
fn distinct_shield_grants_keep_both_skills() -> Result<(), String> {
    let data = data()?;
    for text in [
        "Implicits: 2\nGrants Skill: Parry\nGrants Skill: Raise Shield",
        "Implicits: 2\nGrants Skill: Raise Shield\nGrants Skill: Parry",
        "Implicits: 1\nGrants Skill: Parry\nGrants Skill: Raise Shield",
    ] {
        let doc = build("", &format!("Soaring Targe\n{text}"), "")?;
        let doc = item_groups(&doc, &data).ok_or("expected equipment groups")?;
        let mut grants = ids(&doc.skill_sets[0].groups);
        grants.sort_unstable();
        assert_eq!(grants, ["ParryPlayer", "ShieldBlockPlayer"]);
    }
    Ok(())
}

#[test]
fn skills_of_items_have_the_quality_of_the_item() -> Result<(), String> {
    let data = data()?;
    let qualities = |quality: &str| -> Result<Vec<Option<u32>>, String> {
        let buckler = format!(
            "Iron Buckler\n{quality}Implicits: 1\nGrants Skill: Parry\nInflict Corrupted Blood for \
             5.55 seconds on Block, dealing 55.5% of your maximum Life as Physical damage per second"
        );
        let doc = build("", &buckler, "")?;
        let doc = item_groups(&doc, &data).ok_or("expected equipment groups")?;
        let groups = &doc.skill_sets[0].groups;
        assert_eq!(ids(groups), ["BloodbarrierPlayer", "ParryPlayer"]);
        Ok(groups.iter().map(|group| group.gems[0].quality).collect())
    };
    assert_eq!(qualities("")?, [Some(0), Some(0)]);
    // The default attack of the shield has no quality.
    assert_eq!(qualities("Quality: 18\n")?, [Some(18), Some(0)]);
    Ok(())
}
