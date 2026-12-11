//! Spells that gain the damage of the Wands of the player (`CalcOffence.lua:916-936`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

use super::super::SkillActor;
use super::super::skill::MainSkill;
use crate::calc::modlib::skill_data_num;
use crate::calc::setup::Env;
use crate::calc::weapon::{DAMAGE_TYPES, WeaponData};

const WAND: &str = "Wand";

/// Damage that a spell gains from the Wands. Two Wands give the average of both.
pub(in crate::calc::offence) fn wand_damage(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Vec<Mod> {
    let percent = skill_data_num(db, cfg, "gainPercentBaseWandDamageToSpells");
    let Some(percent) = percent.filter(|_| skill.actor == SkillActor::Player) else {
        return Vec::new();
    };
    let wands: Vec<&WeaponData> = ["Weapon 1", "Weapon 2"]
        .iter()
        .filter_map(|slot| env.item(slot)?.weapon.as_ref())
        .filter(|weapon| weapon.item_type == WAND)
        .collect();
    let Some(first) = wands.first() else {
        return Vec::new();
    };
    let second = wands.last().unwrap_or(first);
    let mut mods = Vec::new();
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let (first, second) = (first.damage[index], second.damage[index]);
        for (bound, damage) in [
            ("Min", f64::midpoint(first.0, second.0)),
            ("Max", f64::midpoint(first.1, second.1)),
        ] {
            let added = (damage * percent / 100.0).floor();
            mods.push(
                Mod::number(&format!("{kind}{bound}"), ModType::Base, added)
                    .with_source("Spellslinger")
                    .with_flags(ModFlags::SPELL),
            );
        }
    }
    mods
}
