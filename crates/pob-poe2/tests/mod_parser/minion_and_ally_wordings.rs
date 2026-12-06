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
