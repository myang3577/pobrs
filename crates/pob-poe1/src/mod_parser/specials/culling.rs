//! Whole-line specials for culling strike (`ModParser.lua:5175`).

use pob_core::mod_db::{Mod, ModFlags, ModTag, ModType};

use super::super::scan::Captures;
use super::super::special::Build;
use crate::mod_parser::spec::WEAPON_MELEE;

fn cull() -> Mod {
    Mod::number("CullPercent", ModType::Max, 10.0)
}

/// The cull applies from any source, so a global effect tag lets it reach the skill modifiers.
/// Marked unscalable so flask effect does not push `CullPercent` above 10 (`ModParser.lua:5175`).
fn global_cull() -> Mod {
    cull()
        .with_tag(ModTag::GlobalEffect {
            effect_type: "Global".to_owned(),
            effect_name: String::new(),
        })
        .with_tag(ModTag::Unscalable)
}

fn melee_weapon() -> ModFlags {
    ModFlags::from_bits(WEAPON_MELEE)
}

fn in_flask_effect(_: &Captures) -> Vec<Mod> {
    vec![global_cull().with_tag(ModTag::condition("UsingFlask"))]
}

fn against(condition: &str) -> Vec<Mod> {
    vec![cull().with_tag(ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some(condition.to_owned()),
        neg: false,
    })]
}

pub(in crate::mod_parser) static CULLING_SPECIALS: &[(&str, Build)] = &[
    ("culling strike", |_| vec![global_cull()]),
    ("culling strike with melee weapons", |_| {
        vec![global_cull().with_flags(melee_weapon())]
    }),
    ("melee weapon attacks have culling strike", |_| {
        vec![global_cull().with_flags(ModFlags::ATTACK | melee_weapon())]
    }),
    ("culling strike during effect", in_flask_effect),
    ("culling strike during flask effect", in_flask_effect),
    ("culling strike during any flask effect", in_flask_effect),
    (
        "hits with this weapon have culling strike against bleeding enemies",
        |_| against("Bleeding"),
    ),
    ("you have culling strike against cursed enemies", |_| {
        against("Cursed")
    }),
    ("culling strike against burning enemies", |_| {
        against("Burning")
    }),
    ("culling strike against frozen enemies", |_| {
        against("Frozen")
    }),
    ("culling strike against marked enemy", |_| against("Marked")),
    ("hits that stun enemies have culling strike", |_| {
        vec![Mod::flag("Condition:maceMasteryStunCullSpecced")]
    }),
    ("critical strikes have culling strike", |_| {
        vec![Mod::number("CriticalCullPercent", ModType::Max, 10.0)]
    }),
    ("your critical strikes have culling strike", |_| {
        vec![Mod::number("CriticalCullPercent", ModType::Max, 10.0)]
    }),
    ("your spells have culling strike", |_| {
        vec![cull().with_flags(ModFlags::SPELL)]
    }),
    ("bow attacks have culling strike", |_| {
        vec![cull().with_flags(ModFlags::ATTACK | ModFlags::BOW)]
    }),
];
