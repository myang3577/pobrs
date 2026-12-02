//! Evasion, overcapped resistance, gem level, and effect scaling lines.

use std::collections::BTreeMap;

use pob_core::mod_db::{ModTag, ModType, ModValue};
use pob_poe1::mod_parser::parse_mod;

#[test]
fn hits_cannot_be_evaded() {
    let result = parse_mod("Hits can't be Evaded");
    assert!(result.is_complete());
    assert_eq!(result.mods[0].name, "CannotBeEvaded");
}

#[test]
fn armour_is_increased_by_overcapped_resistance() {
    let result = parse_mod("Armour is increased by Overcapped Fire Resistance");
    assert!(result.is_complete());
    let m = &result.mods[0];
    assert_eq!((m.name.as_str(), m.mod_type), ("Armour", ModType::Inc));
    assert!(matches!(&m.tags[0], ModTag::PerStat(tag) if tag.stat == "FireResistOverCap"));
}

#[test]
fn gem_level_lines_become_gem_properties() {
    for (line, keyword, value) in [
        ("+1 to Level of all Spell Skill Gems", "spell", 1.0),
        ("+2 to Level of all Minion Skill Gems", "minion", 2.0),
        ("+1 to Level of all Skill Gems", "all", 1.0),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        let entry = match &result.mods[0].value {
            ModValue::ListEntry(entry) => entry.clone(),
            _ => BTreeMap::new(),
        };
        let expected = Some(ModValue::Text(keyword.to_owned()));
        assert_eq!(entry.get("keyword").cloned(), expected, "{line}");
        let expected = Some(ModValue::Number(value));
        assert_eq!(entry.get("value").cloned(), expected, "{line}");
    }
}

#[test]
fn aura_and_flask_effect_lines() {
    let aura = parse_mod("Auras from your Skills have 8% increased Effect on you");
    assert_eq!(aura.mods[0].name, "AuraEffectOnSelf");
    let flask = parse_mod("Flasks applied to you have 5% increased Effect");
    assert_eq!(flask.mods[0].name, "FlaskEffect");
    assert_eq!(flask.mods[0].value.as_number(), Some(5.0));
}
