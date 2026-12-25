//! Curses applied to the player by an item modifier.

use pob_core::mod_db::{Mod, ModTag};

use crate::mod_parser::modifiers::{entry, inc, list};

/// Without a level, the curse has its default effect.
fn curse_on_player(name: &str, level: Option<f64>) -> Mod {
    let mut fields = vec![("skillName", name.into()), ("applyToPlayer", true.into())];
    fields.extend(level.map(|level| ("level", level.into())));
    list("ExtraCurse", entry(&fields))
}

special_lines! {
    pub(in crate::mod_parser) static SELF_CURSES |c| {
        "you are cursed with level (%d+) (%D+)" => [curse_on_player(c.text(2), Some(c.num(1)))],
        "you are cursed with (%D+), with (%d+)%% increased effect" => [
            curse_on_player(c.text(1), None),
            inc("CurseEffectOnSelf", c.num(2)).with_tag(ModTag::skill_name(&[c.text(1)])),
        ],
        "you are cursed with (%D+)" => [curse_on_player(c.text(1), None)],
    }
}
