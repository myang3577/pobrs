//! Active tinctures (`CalcPerform.lua:1910-2004`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};

use super::{PendingFlask, clamped_count, is_local_mod, merge_mods, mod_params_key};
use crate::calc::modlib::scale_mod_with;
use crate::item::ItemRarity;
use crate::mod_parser::spec::{WEAPON_MELEE, WEAPON_RANGED};

/// Active tincture data and pre-reservation tincture totals (`CalcPerform.lua:1910-1912`).
pub(super) struct PendingTinctures {
    pub(super) effect_inc: f64,
    pub(super) magic_effect_inc: f64,
    pub(super) limit: f64,
    pub(super) items: Vec<PendingFlask>,
}

/// Plain modifiers that only change the tincture item itself (`Item.lua:2491-2499`).
pub(super) fn is_tincture_local(m: &Mod) -> bool {
    const LOCAL: [(&str, ModType); 4] = [
        ("TinctureManaBurnRate", ModType::Inc),
        ("TinctureManaBurnRate", ModType::More),
        ("TinctureCooldownRecovery", ModType::Inc),
        ("CooldownRecovery", ModType::Inc),
    ];
    is_local_mod(m, &LOCAL)
}

fn scale_mods(mods: Vec<Mod>, scale: f64, db: &ModDB<'_>) -> Vec<Mod> {
    mods.into_iter()
        .map(|mut m| {
            scale_mod_with(&mut m, scale, &db.state);
            m
        })
        .collect()
}

fn merge_tincture(
    db: &ModDB<'_>,
    tincture: &PendingFlask,
    effect_inc: f64,
    magic_effect_inc: f64,
    merged: &mut BTreeMap<String, Vec<Mod>>,
) {
    let mut total_inc = effect_inc + tincture.item_inc;
    if tincture.rarity == ItemRarity::Magic {
        total_inc += magic_effect_inc;
    }
    let effect_mod =
        (((1.0 + total_inc / 100.0) * (1.0 + tincture.quality / 100.0) * 100.0).floor() / 100.0)
            .max(0.0);
    if !tincture.buff_mods.is_empty() {
        merge_mods(
            merged,
            format!("buff:{}", tincture.base_name),
            scale_mods(tincture.buff_mods.clone(), effect_mod, db),
        );
    }
    if !tincture.global.is_empty() {
        let key = if tincture.rarity.is_unique() {
            format!("item:{}", tincture.name)
        } else {
            format!("item:{}", mod_params_key(&tincture.global))
        };
        merge_mods(
            merged,
            key,
            scale_mods(tincture.global.clone(), effect_mod, db),
        );
    }
}

/// Applies active tinctures after mana reservation (`CalcPerform.lua:1921-2004, 2187`).
pub(super) fn apply(db: &mut ModDB<'_>, pending: &PendingTinctures, mana_unreserved: f64) {
    if pending.items.is_empty() {
        return;
    }
    let cfg = EvalConfig::default();
    let not_inflict = db
        .sum(ModType::Base, &["TincturesNotInflictManaBurn"], &cfg)
        .min(100.0);
    let can_gain_burn = db.flag(&["Condition:WeepingWoundsInsteadOfManaBurn"], &cfg)
        || (not_inflict < 100.0 && mana_unreserved > 0.0);
    if !can_gain_burn {
        return;
    }
    let active_count = clamped_count(pending.limit.max(0.0), pending.items.len());
    let mut merged: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for tincture in pending.items.iter().take(active_count) {
        db.state.set_condition("UsingTincture", true);
        if !tincture.clean_base.is_empty() {
            db.state
                .set_condition(&format!("Using{}", tincture.clean_base), true);
        }
        merge_tincture(
            db,
            tincture,
            pending.effect_inc,
            pending.magic_effect_inc,
            &mut merged,
        );
    }
    let ranged = db.flag(&["TinctureRangedWeapons"], &cfg);
    let melee_flag = ModFlags::from_bits(WEAPON_MELEE);
    for mods in merged.into_values() {
        for m in mods {
            if ranged && m.flags.contains(melee_flag) {
                let mut ranged_mod = m.clone();
                ranged_mod.flags =
                    ModFlags::from_bits((m.flags.bits() & !WEAPON_MELEE) | WEAPON_RANGED);
                db.add_mod(ranged_mod);
            }
            db.add_mod(m);
        }
    }
}
