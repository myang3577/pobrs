//! Effects of charges and related character stacks.

use pob_core::mod_db::{Mod, ModDB, ModFlags, ModStore, ModTag, ModType};
use pob_data_gen::constants::Poe1CharacterConstants;

use super::{SOURCE, add};

pub(super) fn seed_charges(db: &mut ModDB<'_>, character: &Poe1CharacterConstants) {
    add(
        db,
        "MaximumRage",
        ModType::Base,
        character.maximum_rage,
        None,
    );
    add(
        db,
        "MaximumFortification",
        ModType::Base,
        character.base_max_fortification,
        None,
    );
    add(db, "Multiplier:IntensityLimit", ModType::Base, 3.0, None);
    seed_alternate_charge_effects(db, character);
    add(db, "TrapThrowCount", ModType::Base, 1.0, None);
    add(db, "MineThrowCount", ModType::Base, 1.0, None);
    for (name, value) in [
        ("ActiveTrapLimit", character.base_number_of_traps_allowed),
        (
            "ActiveMineLimit",
            character.base_number_of_remote_mines_allowed,
        ),
        (
            "ActiveBrandLimit",
            character.base_total_number_of_sigils_allowed,
        ),
    ] {
        add(db, name, ModType::Base, value, None);
    }
    db.add_mod(
        Mod::flag("Fortified")
            .with_source(SOURCE)
            .with_tag(ModTag::condition("Fortified")),
    );
    add(
        db,
        "CritChance",
        ModType::Inc,
        character.critical_strike_chance_per_power_charge,
        Some(per_charge("PowerCharge")),
    );
    db.add_mod(
        Mod::number(
            "Speed",
            ModType::Inc,
            character.attack_speed_per_frenzy_charge,
        )
        .with_source(SOURCE)
        .with_flags(ModFlags::ATTACK)
        .with_tag(ModTag::multiplier("FrenzyCharge")),
    );
    db.add_mod(
        Mod::number(
            "Speed",
            ModType::Inc,
            character.cast_speed_per_frenzy_charge,
        )
        .with_source(SOURCE)
        .with_flags(ModFlags::CAST)
        .with_tag(ModTag::multiplier("FrenzyCharge")),
    );
    add(
        db,
        "Damage",
        ModType::More,
        character.damage_per_frenzy_charge,
        Some(per_charge("FrenzyCharge")),
    );
    add(
        db,
        "PhysicalDamageReduction",
        ModType::Base,
        character.physical_damage_reduction_per_endurance_charge,
        Some(per_charge("EnduranceCharge")),
    );
    add(
        db,
        "ElementalDamageReduction",
        ModType::Base,
        character.elemental_damage_reduction_per_endurance_charge,
        Some(per_charge("EnduranceCharge")),
    );
}

fn seed_alternate_charge_effects(db: &mut ModDB<'_>, character: &Poe1CharacterConstants) {
    for (name, value) in [
        (
            "PerBrutalTripleDamageChance",
            character.chance_to_deal_triple_damage_per_brutal_charge,
        ),
        (
            "PerAfflictionAilmentDamage",
            character.ailment_damage_per_affliction_charge,
        ),
        (
            "PerAfflictionNonDamageEffect",
            character.non_damaging_ailment_effect_per_affliction_charge,
        ),
        (
            "PerAbsorptionElementalEnergyShieldRecoup",
            character.elemental_energy_shield_recoup_per_absorption_charge,
        ),
    ] {
        add(db, name, ModType::Base, value, None);
    }
    for (element, value) in [
        ("Cold", character.physical_damage_as_cold_per_brine_charge),
        (
            "Lightning",
            character.physical_damage_as_lightning_per_brine_charge,
        ),
    ] {
        let gain = format!("PhysicalDamageGainAs{element}");
        add(
            db,
            &gain,
            ModType::Base,
            value,
            Some(per_charge("BrineCharge")),
        );
    }
}
fn per_charge(var: &str) -> ModTag {
    ModTag::multiplier(var)
}
