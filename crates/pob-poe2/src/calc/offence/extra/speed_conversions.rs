//! Copies of speed modifiers to other stats (`CalcOffence.lua:944-958`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType, ModValue};

/// Copies the increased projectile speed of bow skills to hit damage with bows
/// (`CalcOffence.lua:953-958`). Mods with a keyword, such as arrow speed, are not copied because
/// the upstream query has no keyword flags.
pub(in crate::calc::offence) fn apply_projectile_speed_to_bow_damage(db: &mut ModDB<'_>) {
    if !db.flag(
        &["ProjectileSpeedAppliesToBowDamage"],
        &EvalConfig::default(),
    ) {
        return;
    }
    let cfg = EvalConfig {
        flags: ModFlags::BOW,
        ..EvalConfig::default()
    };
    let copies: Vec<Mod> = db
        .tabulate(Some(ModType::Inc), &["ProjectileSpeed"], &cfg)
        .into_iter()
        .map(|entry| Mod {
            name: "Damage".to_owned(),
            flags: ModFlags::from_bits(ModFlags::BOW.bits() | ModFlags::HIT.bits()),
            ..entry.source_mod
        })
        .collect();
    db.add_list(&copies);
}

/// Copies the increased cast speed modifiers to projectile speed at the highest
/// `ImprovedCastSpeedAppliesToProjectileSpeed` percentage (`CalcOffence.lua:944-952`).
pub(in crate::calc::offence) fn apply_cast_speed_to_projectile_speed(db: &mut ModDB<'_>) {
    let default_cfg = EvalConfig::default();
    if !db.flag(&["CastSpeedAppliesToProjectileSpeed"], &default_cfg) {
        return;
    }
    let multiplier = db
        .max_val(&["ImprovedCastSpeedAppliesToProjectileSpeed"], &default_cfg)
        .unwrap_or(100.0)
        / 100.0;
    let cfg = EvalConfig {
        flags: ModFlags::CAST,
        ..EvalConfig::default()
    };
    let copies: Vec<Mod> = db
        .tabulate(Some(ModType::Inc), &["Speed"], &cfg)
        .into_iter()
        .filter_map(|entry| {
            let value = entry.source_mod.value.as_number()?;
            Some(Mod {
                name: "ProjectileSpeed".to_owned(),
                value: ModValue::Number(value * multiplier),
                flags: ModFlags::from_bits(entry.source_mod.flags.bits() & !ModFlags::CAST.bits()),
                ..entry.source_mod
            })
        })
        .collect();
    db.add_list(&copies);
}
