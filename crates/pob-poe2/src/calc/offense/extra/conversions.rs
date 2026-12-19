//! Copies of speed and damage modifiers to other stats (`CalcOffence.lua:944-958`, `:1053-1067`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue};

/// Copies the increased projectile speed of a skill to its hit damage with bows, and to its
/// projectile damage (`CalcOffence.lua:1099`, `1143`). Mods with a keyword, such as arrow speed,
/// are not copied because the upstream query has no keyword flags.
pub(in crate::calc::offense) fn apply_projectile_speed_to_damage(db: &mut ModDB<'_>) {
    for (flag, query, result) in [
        (
            "ProjectileSpeedAppliesToBowDamage",
            ModFlags::BOW,
            ModFlags::BOW | ModFlags::HIT,
        ),
        (
            "ProjectileSpeedAppliesToProjectileDamage",
            ModFlags::NONE,
            ModFlags::PROJECTILE,
        ),
    ] {
        if !db.flag(&[flag], &EvalConfig::default()) {
            continue;
        }
        let cfg = EvalConfig {
            flags: query,
            ..EvalConfig::default()
        };
        let copies: Vec<Mod> = db
            .tabulate(Some(ModType::Inc), &["ProjectileSpeed"], &cfg)
            .into_iter()
            .map(|entry| Mod {
                name: "Damage".to_owned(),
                flags: result,
                ..entry.source_mod
            })
            .collect();
        db.add_list(&copies);
    }
}

/// Copies the increased cast speed modifiers to projectile speed at the highest
/// `ImprovedCastSpeedAppliesToProjectileSpeed` percentage (`CalcOffence.lua:944-952`).
pub(in crate::calc::offense) fn apply_cast_speed_to_projectile_speed(db: &mut ModDB<'_>) {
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

/// Copies the increases of spell damage to attack damage at the highest
/// `ImprovedSpellDamageAppliesToAttacks` percentage (`CalcOffence.lua:1053-1067`). A limit of the
/// scaled value scales with the copy (`calcLib.getConvertedModTags`).
pub(in crate::calc::offense) fn apply_spell_damage_to_attacks(db: &mut ModDB<'_>) {
    let default_cfg = EvalConfig::default();
    if !db.flag(&["SpellDamageAppliesToAttacks"], &default_cfg) {
        return;
    }
    let multiplier = db
        .max_val(&["ImprovedSpellDamageAppliesToAttacks"], &default_cfg)
        .unwrap_or(100.0)
        / 100.0;
    let cfg = EvalConfig {
        flags: ModFlags::SPELL,
        ..EvalConfig::default()
    };
    let copies: Vec<Mod> = db
        .tabulate(Some(ModType::Inc), &["Damage"], &cfg)
        .into_iter()
        .filter(|entry| entry.source_mod.flags.contains(ModFlags::SPELL))
        .filter_map(|entry| {
            let value = entry.source_mod.value.as_number()?;
            let flags = entry.source_mod.flags.bits() & !ModFlags::SPELL.bits();
            Some(Mod {
                value: ModValue::Number(value * multiplier),
                flags: ModFlags::from_bits(flags) | ModFlags::ATTACK,
                tags: entry
                    .source_mod
                    .tags
                    .iter()
                    .map(|tag| scaled_limit(tag, multiplier))
                    .collect(),
                ..entry.source_mod
            })
        })
        .collect();
    db.add_list(&copies);
}

/// `tag` whose limit of the scaled value is `multiplier` times as large.
fn scaled_limit(tag: &ModTag, multiplier: f64) -> ModTag {
    let mut tag = tag.clone();
    let limit = match &mut tag {
        ModTag::Multiplier(t) if t.limit_total => t.limit.as_mut(),
        ModTag::PerStat(t) if t.limit_total => t.limit.as_mut(),
        ModTag::PercentStat(t) if t.limit_total => t.limit.as_mut(),
        _ => None,
    };
    if let Some(limit) = limit {
        *limit *= multiplier;
    }
    tag
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};

    use super::apply_spell_damage_to_attacks;

    fn damage(db: &ModDB<'_>, flags: ModFlags) -> f64 {
        let cfg = EvalConfig {
            flags,
            ..EvalConfig::default()
        };
        db.sum(ModType::Inc, &["Damage"], &cfg)
    }

    #[test]
    fn spell_damage_increases_apply_to_attacks_at_their_share() {
        let mut db = ModDB::new();
        db.add_list(&[
            Mod::number("Damage", ModType::Inc, 30.0).with_flags(ModFlags::SPELL),
            Mod::number("Damage", ModType::Inc, 8.0).with_flags(ModFlags::ATTACK),
        ]);
        apply_spell_damage_to_attacks(&mut db);
        assert_eq!(damage(&db, ModFlags::ATTACK), 8.0);
        db.add_list(&[
            Mod::flag("SpellDamageAppliesToAttacks"),
            Mod::number("ImprovedSpellDamageAppliesToAttacks", ModType::Max, 50.0),
        ]);
        apply_spell_damage_to_attacks(&mut db);
        // `CalcOffence.lua:1053-1067`: the 30% of spells adds 15% to attacks.
        assert_eq!(damage(&db, ModFlags::ATTACK), 23.0);
        assert_eq!(damage(&db, ModFlags::SPELL), 30.0);
    }
}
