//! `Minions have ...`, `Companions have ...`, and `Allies in your Presence ...` wordings wrap the
//! modifier in a list for the minions.

use pob_core::mod_db::{Mod, ModTag, ModType, ModValue};
use pob_poe2::mod_parser::parse_mod;

/// The list name, the inner modifier, and the outer tags of a wrapped line.
fn wrapped(line: &str) -> Result<(String, Mod, Vec<ModTag>), String> {
    let result = parse_mod(line);
    let [outer] = result.mods.as_slice() else {
        return Err(format!("expected one modifier: {:?}", result.mods));
    };
    let ModValue::ListEntry(entry) = &outer.value else {
        return Err(format!("expected a list entry: {outer:?}"));
    };
    let Some(ModValue::Text(json)) = entry.get("mod") else {
        return Err(format!("expected an inner modifier: {entry:?}"));
    };
    let inner: Mod = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok((outer.name.clone(), inner, outer.tags.clone()))
}

#[test]
fn minion_life_lines_become_minion_modifiers() -> Result<(), String> {
    let (list, inner, tags) = wrapped("Minions have 30% increased maximum Life")?;
    assert_eq!(list, "MinionModifier");
    assert_eq!(
        (inner.name.as_str(), inner.mod_type),
        ("Life", ModType::Inc)
    );
    assert_eq!(inner.value, ModValue::Number(30.0));
    assert_eq!(tags, [] as [ModTag; 0]);
    let (_, _, tags) = wrapped("Companions have 20% increased maximum Life")?;
    assert_eq!(tags.len(), 1);
    Ok(())
}

#[test]
fn ally_presence_lines_become_ally_auras() -> Result<(), String> {
    let (list, inner, _) = wrapped("Allies in your Presence deal 64% increased Damage")?;
    assert_eq!(list, "ExtraAura");
    assert_eq!(
        (inner.name.as_str(), inner.mod_type),
        ("Damage", ModType::Inc)
    );
    assert_eq!(inner.value, ModValue::Number(64.0));
    Ok(())
}

#[test]
fn minion_take_lines_append_the_taken_suffix() -> Result<(), String> {
    let (list, inner, _) = wrapped("Minions take 20% increased Damage")?;
    assert_eq!(list, "MinionModifier");
    assert_eq!(
        (inner.name.as_str(), inner.mod_type),
        ("DamageTaken", ModType::Inc)
    );
    assert_eq!(inner.value, ModValue::Number(20.0));

    let (_, reduced, _) = wrapped("Minions take 15% reduced Damage")?;
    assert_eq!(
        (reduced.name.as_str(), reduced.mod_type),
        ("DamageTaken", ModType::Inc)
    );
    assert_eq!(reduced.value, ModValue::Number(-15.0));
    Ok(())
}

#[test]
fn ally_presence_lines_hoist_parsed_tags_onto_the_outer_extra_aura() -> Result<(), String> {
    let (list, inner, outer_tags) =
        wrapped("Allies in your Presence deal 20% increased Damage while on Full Life")?;
    assert_eq!(list, "ExtraAura");
    assert_eq!(inner.tags, [] as [ModTag; 0]);
    assert_eq!(outer_tags, vec![ModTag::condition("FullLife")]);

    let (_, per_inner, per_outer) =
        wrapped("Allies in your Presence deal 10% increased Damage per 100 Intelligence")?;
    assert_eq!(per_inner.tags, [] as [ModTag; 0]);
    assert!(
        matches!(per_outer.as_slice(), [ModTag::PerStat(tag)] if tag.stat == "Int" && tag.div == Some(100.0)),
        "{per_outer:?}"
    );
    Ok(())
}

#[test]
fn minion_revival_speed_is_a_player_modifier() {
    let result = parse_mod("Minions Revive 25% faster");
    assert_eq!(result.unparsed_remainder, None);
    assert_eq!(
        result.mods,
        vec![Mod::number("MinionRevivalSpeed", ModType::Inc, 25.0)]
    );
}
