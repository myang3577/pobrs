//! The curses of the party members (`allyCurses`, `CalcPerform.lua:3289-3311`).

use pob_core::mod_db::{EvalConfig, ModStore};

use super::{Curse, CursePass};
use crate::calc::buffs::party::AllyBuff;
use crate::calc::modlib::scale_mod_with;
use crate::calc::setup::Env;

impl CursePass {
    /// Queues the curses of the party members, which take a free slot of their own limit only.
    pub(in crate::calc::buffs) fn add_party_curses(
        &mut self,
        env: &Env<'_>,
        curses: &[AllyBuff],
        limit: f64,
    ) {
        let more = env
            .enemy_db
            .more(&["CurseEffectOnSelf"], &EvalConfig::default());
        self.party_limit = limit;
        for curse in curses {
            let mut mult = curse.effect / 100.0;
            if !curse.is_mark {
                mult *= more;
            }
            let mods = curse
                .mods
                .iter()
                .map(|(m, _)| {
                    let mut m = m.clone();
                    scale_mod_with(&mut m, mult, &env.db.state);
                    m
                })
                .collect();
            self.party_curses.push(Curse {
                name: curse.name.clone(),
                is_mark: curse.is_mark,
                priority: 0,
                ignore_hex_limit: false,
                socketed_limit: false,
                mods,
            });
        }
    }
}
