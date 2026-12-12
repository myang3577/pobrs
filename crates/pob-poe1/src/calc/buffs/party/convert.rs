//! Modifiers of the party boxes as engine modifiers (upstream `modLib.parseFormattedSourceMod`).

use pob_core::build_xml::{FormattedMod, FormattedValue, TagValue};
use pob_core::mod_db::{Mod, ModTag};
use pob_data_gen::constants::{StatModTemplate, StatTag};
use serde_json::Value;

use super::super::stat_map::template_mod;

/// `ModFlag` of upstream `Global.lua`.
const MOD_FLAGS: [(&str, u32); 27] = [
    ("Attack", 0x1),
    ("Spell", 0x2),
    ("Hit", 0x4),
    ("Dot", 0x8),
    ("Cast", 0x10),
    ("Melee", 0x100),
    ("Area", 0x200),
    ("Projectile", 0x400),
    ("SourceMask", 0x600),
    ("Ailment", 0x800),
    ("MeleeHit", 0x1000),
    ("Weapon", 0x2000),
    ("Axe", 0x1_0000),
    ("Bow", 0x2_0000),
    ("Claw", 0x4_0000),
    ("Dagger", 0x8_0000),
    ("Mace", 0x10_0000),
    ("Staff", 0x20_0000),
    ("Sword", 0x40_0000),
    ("Wand", 0x80_0000),
    ("Unarmed", 0x100_0000),
    ("Fishing", 0x200_0000),
    ("WeaponMelee", 0x400_0000),
    ("WeaponRanged", 0x800_0000),
    ("Weapon1H", 0x1000_0000),
    ("Weapon2H", 0x2000_0000),
    ("WeaponMask", 0x2FFF_0000),
];

/// `KeywordFlag` of upstream `Global.lua`.
const KEYWORD_FLAGS: [(&str, u32); 30] = [
    ("Aura", 0x1),
    ("Curse", 0x2),
    ("Warcry", 0x4),
    ("Movement", 0x8),
    ("Physical", 0x10),
    ("Fire", 0x20),
    ("Cold", 0x40),
    ("Lightning", 0x80),
    ("Chaos", 0x100),
    ("Vaal", 0x200),
    ("Bow", 0x400),
    ("Arrow", 0x800),
    ("Trap", 0x1000),
    ("Mine", 0x2000),
    ("Totem", 0x4000),
    ("Minion", 0x8000),
    ("Attack", 0x1_0000),
    ("Spell", 0x2_0000),
    ("Hit", 0x4_0000),
    ("Ailment", 0x8_0000),
    ("Brand", 0x10_0000),
    ("Poison", 0x20_0000),
    ("Bleed", 0x40_0000),
    ("Ignite", 0x80_0000),
    ("PhysicalDot", 0x100_0000),
    ("LightningDot", 0x200_0000),
    ("ColdDot", 0x400_0000),
    ("FireDot", 0x800_0000),
    ("ChaosDot", 0x1000_0000),
    ("MatchAll", 0x4000_0000),
];

/// The bits of one flag name. A list of names, `-`, or an unknown name has no bits, as upstream
/// `ModFlag[name] or 0`.
fn flag_bits(table: &[(&str, u32)], name: &str) -> u32 {
    table
        .iter()
        .find(|(flag, _)| *flag == name)
        .map_or(0, |(_, bits)| *bits)
}

fn tag_value(value: &TagValue) -> Value {
    match value {
        TagValue::True => Value::Bool(true),
        TagValue::Number(n) => Value::from(*n),
        // Lua uses a text that is a number as the number in arithmetic.
        TagValue::Text(text) => text
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map_or_else(|| Value::String(text.clone()), Value::from),
    }
}

fn stat_tag(tag: &std::collections::BTreeMap<String, TagValue>) -> Option<StatTag> {
    let tag_type = tag.get("type")?.as_text()?.to_owned();
    let fields = tag
        .iter()
        .filter(|(name, _)| name.as_str() != "type")
        .map(|(name, value)| (name.clone(), tag_value(value)))
        .collect();
    Some(StatTag { tag_type, fields })
}

/// The engine modifier of a party modifier. `None` for a type that the engine does not read, such
/// as `LIST`, whose value upstream reads as 0.
pub(super) fn party_mod(m: &FormattedMod) -> Option<Mod> {
    let template = StatModTemplate {
        name: m.name.clone(),
        mod_type: m.mod_type.clone(),
        value: match m.value {
            FormattedValue::True => Value::Bool(true),
            FormattedValue::Number(n) => Value::from(n),
        },
        flags: flag_bits(&MOD_FLAGS, &m.flags),
        keyword_flags: flag_bits(&KEYWORD_FLAGS, &m.keyword_flags),
        tags: m.tags.iter().filter_map(stat_tag).collect(),
    };
    let (mut converted, _) = template_mod(&template, 0.0)?;
    // `ScaleAddMod` does not scale a modifier with an `unscalable` tag.
    if m.tags.iter().any(|tag| tag.contains_key("unscalable")) {
        converted.tags.push(ModTag::Unscalable);
    }
    Some(converted.with_source(&m.source))
}

/// The modifiers of a list of party modifiers.
pub(super) fn party_mods<'a>(mods: impl IntoIterator<Item = &'a FormattedMod>) -> Vec<Mod> {
    mods.into_iter().filter_map(party_mod).collect()
}
