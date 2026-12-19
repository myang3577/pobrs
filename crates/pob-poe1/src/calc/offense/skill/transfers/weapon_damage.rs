//! Spells that gain the damage of the weapons of the player.

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

use crate::calc::modlib::skill_data_num;
use crate::calc::setup::Env;
use crate::calc::weapon::{self, DAMAGE_TYPES, WeaponData};

const WAND: &str = "Wand";
const DAGGER: &str = "Dagger";
/// Share of the damage of each weapon that a dual wielding Spellblade gains.
const SPELLBLADE_DUAL_WIELD: f64 = 0.6;

/// Damage of weapons, for each of [`DAMAGE_TYPES`].
type Damage = [(f64, f64); 5];

fn added(damage: &Damage, multiplier: f64, source: &str) -> Vec<Mod> {
    let mut mods = Vec::new();
    for (kind, (min, max)) in DAMAGE_TYPES.iter().zip(damage) {
        for (bound, value) in [("Min", min), ("Max", max)] {
            let value = (value * multiplier).floor();
            if value != 0.0 {
                mods.push(
                    Mod::number(&format!("{kind}{bound}"), ModType::Base, value)
                        .with_source(source)
                        .with_flags(ModFlags::SPELL),
                );
            }
        }
    }
    mods
}

/// Average damage of the weapons.
fn average(weapons: &[&WeaponData]) -> Option<Damage> {
    let first = weapons.first()?.damage;
    let last = weapons.last()?.damage;
    Some(std::array::from_fn(|i| {
        (
            f64::midpoint(first[i].0, last[i].0),
            f64::midpoint(first[i].1, last[i].1),
        )
    }))
}

/// Damage that a skill with the modifiers `db` gains from the weapons.
pub(super) fn mods(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
    let global = EvalConfig::default();
    let main = env.item("Weapon 1").and_then(|item| item.weapon.as_ref());
    let off = env.off_hand_weapon();
    let mut mods = Vec::new();
    if let Some(main) = main {
        if db.flag(&["Battlemage"], &global) {
            let percent = db.max_val(&["MainHandWeaponDamageAppliesToSpells"], cfg);
            let multiplier = percent.unwrap_or(100.0) / 100.0;
            mods.extend(added(&main.damage, multiplier, "Battlemage"));
        }
        mods.extend(spellblade(main, off, db, cfg));
        if db.flag(&["WeaponPhysAppliesToSpells"], &global) {
            let percent = db.sum(ModType::Base, &["WeaponPhysAppliesToSpellsPercent"], cfg);
            let mut physical = Damage::default();
            physical[0] = main.damage[0];
            let source = "Runegraft of the Spellbound";
            mods.extend(added(&physical, percent / 100.0, source));
        }
    }
    for (kind, data) in [
        (WAND, "gainPercentBaseWandDamageToSpells"),
        (DAGGER, "gainPercentBaseDaggerDamageToSpells"),
    ] {
        let Some(percent) = skill_data_num(db, cfg, data) else {
            continue;
        };
        let of_kind = |weapon: &&WeaponData| {
            weapon.item_type == kind || (kind == DAGGER && weapon.counts_as_all_1h)
        };
        let weapons: Vec<_> = [main, off].into_iter().flatten().filter(of_kind).collect();
        if let Some(damage) = average(&weapons) {
            mods.extend(added(&damage, percent / 100.0, data));
        }
    }
    mods
}

fn spellblade(
    main: &WeaponData,
    off: Option<&WeaponData>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Vec<Mod> {
    let is_one_handed_melee =
        weapon::type_info(&main.item_type).is_some_and(|(_, one_hand, melee)| one_hand && melee);
    let percent = db.max_val(&["OneHandWeaponDamageAppliesToSpells"], cfg);
    let Some(percent) = percent.filter(|_| is_one_handed_melee) else {
        return Vec::new();
    };
    let multiplier = percent / 100.0;
    let Some(off) = off else {
        return added(&main.damage, multiplier, "Spellblade");
    };
    [main, off]
        .into_iter()
        .flat_map(|weapon| {
            added(
                &weapon.damage,
                multiplier * SPELLBLADE_DUAL_WIELD,
                "Spellblade",
            )
        })
        .collect()
}
