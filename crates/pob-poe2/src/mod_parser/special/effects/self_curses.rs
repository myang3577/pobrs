//! Curses applied to the player by an item modifier.

use pob_core::mod_db::{Mod, ModTag};

use crate::mod_parser::modifiers::{entry, inc, list};

fn curse_on_player(name: &str, level: f64) -> Mod {
    list(
        "ExtraCurse",
        entry(&[
            ("skillName", name.into()),
            ("level", level.into()),
            ("applyToPlayer", true.into()),
        ]),
    )
}

special_lines! {
    pub(in crate::mod_parser) static SELF_CURSES |c| {
        "you are cursed with level (%d+) (%D+)" => [curse_on_player(c.text(2), c.num(1))],
        "you are cursed with (%D+), with (%d+)%% increased effect" => [
            curse_on_player(c.text(1), 1.0),
            inc("CurseEffectOnSelf", c.num(2)).with_tag(ModTag::skill_name(&[c.text(1)])),
        ],
        "you are cursed with (%D+)" => [curse_on_player(c.text(1), 1.0)],
    }
}
