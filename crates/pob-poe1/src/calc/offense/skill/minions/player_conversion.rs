//! Modifiers of minions that also apply to the player (`CalcOffence.lua:617-649`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType};

use super::buffs::listed_mods;
use crate::calc::modlib::scale_limit_tag;

/// An increase of the player that the increases of its minions give.
struct Conversion {
    /// Flag that enables the conversion.
    flag: &'static str,
    name: &'static str,
    /// The kind of speed that the player gets. `None` keeps the flags of the minion modifier.
    speed: Option<ModFlags>,
}

const CONVERSIONS: [Conversion; 3] = [
    Conversion {
        flag: "MinionDamageAppliesToPlayer",
        name: "Damage",
        speed: None,
    },
    Conversion {
        flag: "MinionAttackSpeedAppliesToPlayer",
        name: "Speed",
        speed: Some(ModFlags::ATTACK),
    },
    Conversion {
        flag: "MinionCastSpeedAppliesToPlayer",
        name: "Speed",
        speed: Some(ModFlags::CAST),
    },
];

/// The modifiers that a player skill with the modifiers `db` gets from those of the minions.
pub(in super::super) fn player_mods(db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
    let mut mods = Vec::new();
    for conversion in &CONVERSIONS {
        let flag = [conversion.flag];
        if !db.flag(&flag, &EvalConfig::default()) && !db.flag(&flag, cfg) {
            continue;
        }
        let improved = format!("Improved{}", conversion.flag);
        let multiplier = db.max_val(&[&improved], cfg).unwrap_or(100.0) / 100.0;
        let from = listed_mods(db, cfg, None);
        mods.extend(
            from.into_iter()
                .filter_map(|m| conversion.convert(m, multiplier)),
        );
    }
    mods
}

impl Conversion {
    fn convert(&self, mut m: Mod, multiplier: f64) -> Option<Mod> {
        if m.name != self.name || m.mod_type != ModType::Inc {
            return None;
        }
        if let Some(speed) = self.speed {
            if m.flags != ModFlags::NONE && !m.flags.intersects(speed) {
                return None;
            }
            m.flags = speed;
        }
        m.value = (m.value.as_number()? * multiplier).into();
        for tag in &mut m.tags {
            // The parent of the minion is the player.
            if let ModTag::ActorCondition {
                actor: Some(actor),
                var: Some(var),
                neg: false,
            } = tag
                && actor == "parent"
            {
                *tag = ModTag::condition(var);
            } else {
                scale_limit_tag(tag, multiplier);
            }
        }
        Some(m)
    }
}
