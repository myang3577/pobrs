//! Craft sources other than the affix pools: which items they apply to, and where they add their
//! modifiers.

use pob_core::Game;
use serde_json::{Value, json};

use super::affix::load_affix_data;
use super::{TestResult, craft_build, raw};
use crate::{AffixQuery, AffixSource, AppError, AppState, ApplyAffixRequest};

pub(super) fn base(name: &str, item_type: &str, sub_type: Option<&str>, tags: &[&str]) -> Value {
    json!({"name": name, "item_type": item_type, "sub_type": sub_type, "tags": tags,
        "implicit_mod_types": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
        "hidden": false, "granted_skills_have_no_reservation": false})
}

pub(super) fn affix(id: &str, source: &str, affix_type: &str, line: &str, fields: &Value) -> Value {
    let mut affix = json!({"id": id, "source": source, "affix_type": affix_type, "group": id,
        "affix_name": "Name", "lines": [line], "level": 1, "mod_tags": [], "weight_keys": [],
        "weight_vals": []});
    if let (Some(affix), Some(fields)) = (affix.as_object_mut(), fields.as_object()) {
        affix.extend(fields.clone());
    }
    affix
}

pub(super) fn types(names: &[&str]) -> Value {
    json!({"allowed_types": names, "mod_tags": ["life"]})
}

pub(super) fn weights(tag: &str) -> Value {
    json!({"weight_keys": [tag, "default"], "weight_vals": [1, 0], "mod_tags": ["attack"]})
}

fn poe1_bases() -> Value {
    json!([
        base("Iron Gauntlets", "Gloves", None, &["gloves", "default"]),
        base(
            "Boot Knife",
            "Dagger",
            Some("Rune Dagger"),
            &["dagger", "default"]
        ),
        base("Crimson Jewel", "Jewel", None, &["jewel", "default"]),
    ])
}

fn poe1_affixes() -> Value {
    let rows = [
        (
            "Life",
            "explicit",
            "prefix",
            "+10 to maximum Life",
            weights("gloves"),
        ),
        (
            "EssenceLife",
            "essence",
            "prefix",
            "+20 to maximum Life",
            types(&["Gloves"]),
        ),
        (
            "Delve",
            "delve",
            "suffix",
            "+1 to Mana",
            types(&["Dagger: Rune Dagger"]),
        ),
        (
            "CatAspect",
            "beastcraft",
            "suffix",
            "Grants Level 20 Aspect",
            json!({}),
        ),
        (
            "Vaal1",
            "corrupted",
            "corrupted",
            "5% increased Attack Speed",
            weights("gloves"),
        ),
        (
            "Vaal2",
            "corrupted",
            "corrupted",
            "Culling Strike",
            weights("gloves"),
        ),
        (
            "Vaal3",
            "corrupted",
            "corrupted",
            "Adds 1 to 2 Damage",
            weights("gloves"),
        ),
        (
            "Exarch1",
            "eldritch",
            "exarch",
            "8% increased Attack Speed",
            weights("gloves"),
        ),
        (
            "Exarch2",
            "eldritch",
            "exarch",
            "9% increased Attack Speed",
            weights("gloves"),
        ),
        (
            "Eater1",
            "eldritch",
            "eater",
            "+5 to Dexterity",
            weights("gloves"),
        ),
        (
            "Lab1",
            "enchantment",
            "enchant",
            "12% increased Damage",
            types(&["Gloves"]),
        ),
        (
            "Lab2",
            "enchantment",
            "enchant",
            "14% increased Damage",
            types(&["Gloves"]),
        ),
        (
            "Synth",
            "synthesis",
            "synthesis",
            "+1 to Intelligence",
            json!({}),
        ),
    ];
    rows.iter()
        .map(|(id, source, affix_type, line, fields)| affix(id, source, affix_type, line, fields))
        .collect()
}

fn poe1_state(text: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let mut state = craft_build(Game::Poe1, text)?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;
    Ok(state)
}

const GLOVES: &str = "Rarity: RARE\nDoom Grip\nIron Gauntlets\nImplicits: 1\n+3 to Strength";

pub(super) fn add(state: &mut AppState, id: &str) -> Result<(), AppError> {
    state.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: id.to_owned(),
            tag: None,
        },
    )
}

pub(super) fn sources(state: &AppState) -> Result<Vec<AffixSource>, AppError> {
    let pool = state.available_item_affixes(1, &AffixQuery::default())?;
    Ok(pool.sources)
}

pub(super) fn ids(state: &AppState, source: AffixSource) -> Result<Vec<String>, AppError> {
    let query = AffixQuery {
        source: Some(source),
        ..AffixQuery::default()
    };
    let pool = state.available_item_affixes(1, &query)?;
    let tiers = pool.groups.into_iter().flat_map(|group| group.tiers);
    Ok(tiers.map(|tier| tier.id).collect())
}

#[test]
fn an_item_lists_the_sources_that_have_modifiers_for_it() -> TestResult {
    use AffixSource::{
        Beastcraft, Corrupted, Delve, Eldritch, Enchantment, Essence, Explicit, Synthesis,
    };
    let gloves = poe1_state(GLOVES)?;
    assert_eq!(
        sources(&gloves)?,
        [
            Explicit,
            Essence,
            Eldritch,
            Corrupted,
            Enchantment,
            Beastcraft
        ]
    );
    let dagger = poe1_state("Rarity: RARE\nDoom\nBoot Knife\nImplicits: 0\nSynthesised Item")?;
    assert_eq!(sources(&dagger)?, [Delve, Beastcraft, Synthesis]);
    let jewel = poe1_state("Rarity: RARE\nEye\nCrimson Jewel\nImplicits: 0")?;
    assert_eq!(sources(&jewel)?, [] as [AffixSource; 0]);
    let unique = poe1_state("Rarity: UNIQUE\nEye\nIron Gauntlets\nImplicits: 0")?;
    assert_eq!(sources(&unique)?, [Corrupted, Enchantment]);
    Ok(())
}

#[test]
fn the_default_query_lists_the_affix_pools_only() -> TestResult {
    let state = poe1_state(GLOVES)?;
    let pool = state.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.groups.len(), 1);
    assert_eq!(ids(&state, AffixSource::Essence)?, ["EssenceLife"]);
    assert_eq!(ids(&state, AffixSource::Delve)?, [""; 0]);
    Ok(())
}

#[test]
fn an_essence_adds_a_tagged_explicit_modifier() -> TestResult {
    let mut state = poe1_state(GLOVES)?;
    add(&mut state, "EssenceLife")?;
    assert!(
        raw(&state)?
            .text
            .ends_with("\n+3 to Strength\n{tags:life}{prefix}+20 to maximum Life")
    );
    assert!(add(&mut state, "Delve").is_err());
    Ok(())
}

#[test]
fn corruption_replaces_the_implicit_and_stops_at_two() -> TestResult {
    let mut state = poe1_state(GLOVES)?;
    add(&mut state, "Vaal1")?;
    let text = raw(&state)?.text.clone();
    assert!(text.contains("\nCorrupted"), "{text}");
    assert!(
        text.ends_with("Implicits: 1\n{tags:attack}5% increased Attack Speed"),
        "{text}"
    );
    add(&mut state, "Vaal2")?;
    assert!(raw(&state)?.text.ends_with(
        "Implicits: 2\n{tags:attack}5% increased Attack Speed\n{tags:attack}Culling Strike"
    ));
    assert!(add(&mut state, "Vaal3").is_err());
    Ok(())
}

#[test]
fn a_corruption_group_applies_once_and_an_explicit_affix_does_not_block_it() -> TestResult {
    let speed = |id, source, affix_type, line| {
        let mut fields = weights("gloves");
        fields["group"] = json!("IncreasedAttackSpeed");
        affix(id, source, affix_type, line, &fields)
    };
    let mut state = poe1_state(&format!("{GLOVES}\n9% increased Attack Speed"))?;
    let affixes = json!([
        speed(
            "Explicit",
            "explicit",
            "suffix",
            "(8-10)% increased Attack Speed"
        ),
        speed(
            "Vaal1",
            "corrupted",
            "corrupted",
            "(8-10)% increased Attack Speed"
        ),
        speed(
            "Vaal2",
            "corrupted",
            "corrupted",
            "(11-12)% increased Attack Speed"
        ),
        affix(
            "Vaal3",
            "corrupted",
            "corrupted",
            "Culling Strike",
            &weights("gloves")
        ),
    ]);
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), affixes)?;
    assert!(add(&mut state, "Explicit").is_err());
    add(&mut state, "Vaal1")?;
    let corrupted = raw(&state)?.text.clone();
    let error = add(&mut state, "Vaal2").map_err(|error| error.to_string());
    assert!(error.is_err_and(|error| error.contains("group 'IncreasedAttackSpeed'")));
    assert_eq!(raw(&state)?.text, corrupted);
    add(&mut state, "Vaal3")?;
    Ok(())
}

#[test]
fn eldritch_implicits_replace_the_one_of_the_same_influence() -> TestResult {
    let mut state = poe1_state(GLOVES)?;
    for id in ["Exarch1", "Eater1", "Exarch2"] {
        add(&mut state, id)?;
    }
    let text = &raw(&state)?.text;
    for part in [
        "Searing Exarch Item",
        "Eater of Worlds Item",
        "{tags:attack}{exarch}9% increased Attack Speed",
        "{tags:attack}{eater}+5 to Dexterity",
        "Implicits: 3",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(!text.contains("8% increased"), "{text}");

    let mut shaper = poe1_state(&GLOVES.replace("Implicits", "Shaper Item\nImplicits"))?;
    assert!(add(&mut shaper, "Exarch1").is_err());
    Ok(())
}

#[test]
fn an_enchantment_replaces_the_previous_one() -> TestResult {
    let mut state = poe1_state(GLOVES)?;
    add(&mut state, "Lab1")?;
    add(&mut state, "Lab2")?;
    let text = &raw(&state)?.text;
    assert!(text.contains("{crafted}14% increased Damage"), "{text}");
    assert!(!text.contains("12% increased"), "{text}");
    assert!(text.contains("+3 to Strength"), "{text}");
    Ok(())
}

#[test]
fn poe2_corruption_and_desecration_keep_anoints_and_runes() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: RARE\nDoom\nGold Amulet\nImplicits: 3\n{enchant}Allocates Beef\n\
         {rune}+5 to Spirit\n{enchant}+1 to Level",
    )?;
    let affixes = json!([
        affix(
            "Corruption1",
            "corrupted",
            "corrupted",
            "+9 to Spirit",
            &weights("amulet")
        ),
        affix(
            "Abyss1",
            "desecrated",
            "suffix",
            "+8 to Dexterity",
            &weights("amulet")
        ),
        affix(
            "Emotion1",
            "emotion",
            "prefix",
            "+7 to Strength",
            &types(&["Ruby"])
        ),
    ]);
    let bases = json!([base("Gold Amulet", "Amulet", None, &["amulet", "default"])]);
    load_affix_data(&mut state, Game::Poe2, bases, affixes)?;
    assert_eq!(
        sources(&state)?,
        [AffixSource::Desecrated, AffixSource::Corrupted]
    );
    add(&mut state, "Corruption1")?;
    add(&mut state, "Abyss1")?;
    let text = &raw(&state)?.text;
    for part in [
        "{enchant}Allocates Beef",
        "{rune}+5 to Spirit",
        "{tags:attack}{enchant}+9 to Spirit",
        "{tags:attack}{suffix}{desecrated}+8 to Dexterity",
        "\nCorrupted\n",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(!text.contains("+1 to Level"), "{text}");
    Ok(())
}

#[test]
fn a_cannot_roll_line_excludes_the_modifiers_with_its_tag_from_every_source() -> TestResult {
    let unique = "Rarity: UNIQUE\nEye\nIron Gauntlets\nImplicits: 0";
    let state = poe1_state(unique)?;
    assert_eq!(
        ids(&state, AffixSource::Corrupted)?,
        ["Vaal1", "Vaal3", "Vaal2"]
    );
    let state = poe1_state(&format!("{unique}\nCannot roll Attack Modifiers"))?;
    assert_eq!(ids(&state, AffixSource::Corrupted)?, [""; 0]);
    assert_eq!(ids(&state, AffixSource::Enchantment)?, ["Lab1", "Lab2"]);
    assert!(
        add(
            &mut poe1_state(&format!("{unique}\nCannot roll Attack Modifiers"))?,
            "Vaal1"
        )
        .is_err()
    );
    Ok(())
}
