//! Damage conversion, gain-as-extra, and conversion of damage modifiers (`CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};

use super::super::modlib::{round, scale_limit_tag};
use super::super::setup::Env;
use super::super::weapon::DAMAGE_TYPES;

const ELEMENTAL: [&str; 3] = ["Lightning", "Cold", "Fire"];
const CHAOS: usize = 4;

/// Share of each damage type that ends up in each later type, and the share that stays.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ConversionTable {
    /// `to[source][destination]`: converted and gained fraction.
    pub(super) to: [[f64; 5]; 5],
    /// Fraction of the source damage that is not converted.
    pub(super) kept: [f64; 5],
    /// `conversion[source][destination]`: converted fraction.
    pub(super) conversion: [[f64; 5]; 5],
    /// `gain[source][destination]`: gained fraction.
    pub(super) gain: [[f64; 5]; 5],
}

fn sum(db: &dyn ModStore, cfg: &EvalConfig, names: &[String]) -> f64 {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    db.sum(ModType::Base, &names, cfg).max(0.0)
}

/// Names of the modifiers that convert (`ConvertTo`) or gain (`GainAs`) damage.
pub(super) fn names(source: &str, dest: &str, verb: &str) -> Vec<String> {
    let mut list = vec![format!("{source}Damage{verb}{dest}")];
    if ELEMENTAL.contains(&source) {
        list.push(format!("ElementalDamage{verb}{dest}"));
    }
    if source != "Chaos" {
        list.push(format!("NonChaosDamage{verb}{dest}"));
    }
    list
}

/// Scales conversion down to 100%. Skill conversion takes priority over global conversion.
fn limit(global: &mut [f64; 5], skill: &mut [f64; 5]) {
    let skill_total: f64 = skill.iter().sum();
    let global_total: f64 = global.iter().sum();
    if skill_total > 100.0 {
        let factor = 100.0 / skill_total;
        for value in skill.iter_mut() {
            *value *= factor;
        }
        *global = [0.0; 5];
    } else if global_total + skill_total > 100.0 {
        let factor = (100.0 - skill_total) / global_total;
        for value in global.iter_mut() {
            *value *= factor;
        }
    }
}

impl ConversionTable {
    /// Builds the table from the skill modifiers.
    pub(super) fn build(db: &dyn ModStore, cfg: &EvalConfig) -> Self {
        let mut table = Self {
            kept: [1.0; 5],
            ..Self::default()
        };
        for (i, source) in DAMAGE_TYPES.iter().enumerate().take(CHAOS) {
            let (mut global, mut skill, mut gain) = ([0.0; 5], [0.0; 5], [0.0; 5]);
            for (j, dest) in DAMAGE_TYPES.iter().enumerate().skip(i + 1) {
                global[j] = sum(db, cfg, &names(source, dest, "ConvertTo"));
                skill[j] = sum(db, cfg, &[format!("Skill{source}DamageConvertTo{dest}")]);
                gain[j] = sum(db, cfg, &names(source, dest, "GainAs"));
            }
            limit(&mut global, &mut skill);
            let mut converted = 0.0;
            for j in (i + 1)..5 {
                let conversion = round(global[j] + skill[j]);
                table.to[i][j] = (conversion + gain[j]) / 100.0;
                table.conversion[i][j] = conversion / 100.0;
                table.gain[i][j] = gain[j] / 100.0;
                converted += conversion;
            }
            table.kept[i] = 1.0 - (converted / 100.0).min(1.0);
        }
        table
    }
}

/// Applies damage bonuses and modifier conversions to the skill.
pub(super) fn apply_damage_conversions(env: &Env<'_>, db: &mut ModDB<'_>, cfg: &EvalConfig) {
    let global = EvalConfig::default();
    let strength = db.get_stat("StrDmgBonus", &global);
    for (flag, name, flags) in [
        (
            "IronGrip",
            "PhysicalDamage",
            ModFlags::ATTACK | ModFlags::PROJECTILE,
        ),
        ("IronWill", "Damage", ModFlags::SPELL),
    ] {
        if db.flag(&[flag], &global) {
            db.add_mod(
                Mod::number(name, ModType::Inc, strength)
                    .with_flags(flags)
                    .with_source("Strength"),
            );
        }
    }
    split_random_elements(env, db, cfg);
    let ratio = env.constants.misc.transfiguration;
    for (name, stat, flags) in [
        ("Body", "Life", ModFlags::ATTACK),
        ("Mind", "Mana", ModFlags::default()),
        ("Soul", "EnergyShield", ModFlags::SPELL),
    ] {
        if db.flag(&[&format!("TransfigurationOf{name}")], &global) {
            let inc = (db.sum(ModType::Inc, &[stat], &global) * ratio).floor();
            db.add_mod(Mod::number("Damage", ModType::Inc, inc).with_flags(flags));
        }
    }
    if cfg.flags.contains(ModFlags::ATTACK) && db.flag(&["SpellDamageAppliesToAttacks"], cfg) {
        spell_damage_applies_to_attacks(db, cfg);
    }
    if db.flag(&["ProjectileSpeedAppliesToBowDamage"], &global) {
        for entry in db.tabulate(Some(ModType::Inc), &["ProjectileSpeed"], &global) {
            let mut modifier = entry.source_mod;
            "Damage".clone_into(&mut modifier.name);
            modifier.flags = ModFlags::BOW | ModFlags::HIT;
            db.add_mod(modifier);
        }
    }
}

/// Splits physical damage that becomes damage of a random element (`PhysicalDamageGainAsRandom`
/// and similar) between the elements. The config can select one element.
fn split_random_elements(env: &Env<'_>, db: &mut ModDB<'_>, cfg: &EvalConfig) {
    const ELEMENTS: [&str; 3] = ["Fire", "Cold", "Lightning"];
    let mode = env.config.text("physMode").unwrap_or("AVERAGE");
    for (name, target, elements) in [
        (
            "PhysicalDamageGainAsRandom",
            "PhysicalDamageGainAs",
            &ELEMENTS[..],
        ),
        (
            "PhysicalDamageConvertToRandom",
            "PhysicalDamageConvertTo",
            &ELEMENTS[..],
        ),
        (
            "PhysicalDamageGainAsColdOrLightning",
            "PhysicalDamageGainAs",
            &ELEMENTS[1..],
        ),
    ] {
        let selected: Vec<_> = elements
            .iter()
            .filter(|element| element.eq_ignore_ascii_case(mode))
            .collect();
        let selected = if selected.is_empty() {
            elements.iter().collect()
        } else {
            selected
        };
        let share = [1.0, 1.0, 1.0 / 2.0, 1.0 / 3.0][selected.len()];
        for entry in db.tabulate(Some(ModType::Base), &[name], cfg) {
            for element in &selected {
                let mut part = entry.source_mod.clone();
                part.name = format!("{target}{element}");
                if let pob_core::mod_db::ModValue::Number(value) = &mut part.value {
                    *value *= share;
                    db.add_mod(part);
                }
            }
        }
    }
}

/// Converts increased spell damage to attack damage (Crown of Eyes, Kinetic Bolt, Arcane Might,
/// `CalcOffence.lua:655`).
fn spell_damage_applies_to_attacks(db: &mut ModDB<'_>, cfg: &EvalConfig) {
    let ratio = db
        .max_val(&["ImprovedSpellDamageAppliesToAttacks"], cfg)
        .unwrap_or(100.0)
        / 100.0;
    let spell = EvalConfig {
        flags: ModFlags::SPELL,
        ..EvalConfig::default()
    };
    for entry in db.tabulate(Some(ModType::Inc), &["Damage"], &spell) {
        let mut modifier = entry.source_mod;
        if modifier.flags.contains(ModFlags::SPELL) {
            modifier.flags = ModFlags::from_bits(modifier.flags.bits() & !ModFlags::SPELL.bits())
                | ModFlags::ATTACK;
            if let pob_core::mod_db::ModValue::Number(value) = &mut modifier.value {
                *value *= ratio;
                for tag in &mut modifier.tags {
                    scale_limit_tag(tag, ratio);
                }
                if modifier.source.as_deref() == Some("Strength") {
                    // Local negation stands in for upstream `ReplaceMod` on the parent store.
                    let strength = db.get_stat("StrDmgBonus", cfg);
                    db.add_mod(
                        Mod::number("PhysicalDamage", ModType::Inc, -strength)
                            .with_flags(ModFlags::MELEE)
                            .with_source("Strength"),
                    );
                }
                db.add_mod(modifier);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{
        EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, MultiplierTag,
    };

    use super::spell_damage_applies_to_attacks;

    #[test]
    fn converted_spell_damage_scales_the_total_limit() {
        let mut db = ModDB::new();
        db.add_mod(Mod::flag("SpellDamageAppliesToAttacks"));
        db.add_mod(Mod::number(
            "ImprovedSpellDamageAppliesToAttacks",
            ModType::Max,
            150.0,
        ));
        // 10% per stack, up to 20% in total.
        db.add_mod(
            Mod::number("Damage", ModType::Inc, 10.0)
                .with_flags(ModFlags::SPELL)
                .with_tag(ModTag::Multiplier(MultiplierTag {
                    var: "Stack".to_owned(),
                    limit: Some(20.0),
                    limit_total: true,
                    ..MultiplierTag::default()
                })),
        );
        db.state.set_multiplier("Stack", 10.0);
        let attack = EvalConfig {
            flags: ModFlags::ATTACK,
            ..EvalConfig::default()
        };
        spell_damage_applies_to_attacks(&mut db, &attack);
        // 150% of the value and of the limit: 15% per stack, up to 30%.
        assert_eq!(db.sum(ModType::Inc, &["Damage"], &attack), 30.0);
    }
}
