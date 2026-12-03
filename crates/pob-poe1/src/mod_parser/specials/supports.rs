//! Whole-line specials that grant a support gem to the skills socketed in an item slot.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModTag, ModType, ModValue, SocketedInTag};

use super::super::scan::Captures;
use super::super::special::num;
use super::capitalized_words;

type Build = fn(&Captures) -> Vec<Mod>;

/// Slot name as upstream writes it (`extraSupport` in `ModParser.lua`): hand slots map to
/// weapon slots and other names are title-cased.
fn slot_name(slot: &str) -> String {
    match slot {
        "main hand" | "main hand weapon" => "Weapon 1".to_owned(),
        "off hand" | "off hand weapon" => "Weapon 2".to_owned(),
        _ => capitalized_words(slot).collect::<Vec<_>>().join(" "),
    }
}

fn skills_socketed_in_slot(caps: &Captures) -> Vec<Mod> {
    let (Some(slot), Some(name)) = (caps.texts.first(), caps.texts.get(1)) else {
        return Vec::new();
    };
    let entry = BTreeMap::from([
        ("name".to_owned(), ModValue::Text(name.trim().to_owned())),
        ("level".to_owned(), ModValue::Number(num(caps))),
        ("applies_to_granted_skills".to_owned(), ModValue::Bool(true)),
    ]);
    let tag = SocketedInTag {
        slot_name: Some(slot_name(slot.trim())),
        ..SocketedInTag::default()
    };
    vec![
        Mod::new("ExtraSupport", ModType::List, ModValue::ListEntry(entry))
            .with_tag(ModTag::SocketedIn(tag)),
    ]
}

pub(in crate::mod_parser) static SUPPORT_SPECIALS: &[(&str, Build)] = &[(
    "skills socketed in your * are supported by level # *",
    skills_socketed_in_slot,
)];
