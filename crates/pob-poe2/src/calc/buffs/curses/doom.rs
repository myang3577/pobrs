//! Doom increases the effect of a hex cast directly (`CalcPerform.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

#[derive(Default)]
pub(in crate::calc::buffs) struct Doom {
    limit: Option<f64>,
    stacks: f64,
}

impl Doom {
    pub(in crate::calc::buffs) fn add(&mut self, skill: &SkillSetup, db: &mut ModDB<'_>) {
        if !skill.skill_flags.contains("hex") || skill.types.contains("TotemCastsWhenNotDetached") {
            return;
        }
        let cfg = EvalConfig::default();
        let limit = db.sum(ModType::Base, &["MaxDoom"], &cfg);
        let stacks = db.sum(ModType::Base, &["Multiplier:HexDoomStack"], &cfg);
        let effect = db.more(&["DoomEffect"], &cfg);
        self.limit = Some(self.limit.unwrap_or(0.0).max(limit));
        self.stacks = self.stacks.max(stacks);
        db.add_mod(
            Mod::number("CurseEffect", ModType::Inc, stacks.min(limit) * effect)
                .with_source("Doom"),
        );
    }

    pub(in crate::calc::buffs) fn apply(self, env: &mut Env) {
        if let Some(limit) = self.limit {
            env.db.state.set_stat("HexDoomLimit", limit);
            env.db
                .state
                .set_multiplier("HexDoom", self.stacks.min(limit));
        }
    }
}
