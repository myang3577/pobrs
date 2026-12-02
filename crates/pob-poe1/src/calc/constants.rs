//! Base character modifiers from `CalcSetup.initModDB` and `Data/Misc.lua`.

use pob_core::mod_db::{
    KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, MultiplierTag, PerStatTag,
};

use super::config::Config;

const SOURCE: &str = "Base";
const MAX_RESIST: f64 = 75.0;
const ELEMENTS: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];
/// `mana_regeneration_rate_per_minute_%` / 60 / 100.
const MANA_REGEN_BASE: f64 = 105.0 / 60.0 / 100.0;

fn add(db: &mut ModDB<'_>, name: &str, mod_type: ModType, value: f64, tag: Option<ModTag>) {
    let mut m = Mod::number(name, mod_type, value).with_source(SOURCE);
    m.tags.extend(tag);
    db.add_mod(m);
}

fn per_level(base: f64) -> ModTag {
    ModTag::Multiplier(MultiplierTag {
        var: "Level".to_owned(),
        base,
        ..MultiplierTag::default()
    })
}

fn per_charge(var: &str) -> ModTag {
    ModTag::multiplier(var)
}

/// Seeds the maximum leech rate and instance caps (`CalcSetup.lua`).
fn seed_leech_caps(db: &mut ModDB<'_>) {
    for (resource, rate) in [("Life", 20.0), ("Mana", 20.0), ("EnergyShield", 10.0)] {
        add(
            db,
            &format!("Max{resource}LeechRate"),
            ModType::Base,
            rate,
            None,
        );
        add(
            db,
            &format!("Max{resource}LeechInstance"),
            ModType::Base,
            10.0,
            None,
        );
    }
}

/// Seeds attributes, pools, resistances, and charge effects.
pub(super) fn seed(db: &mut ModDB<'_>, attributes: [u32; 3], level: u32, config: &Config) {
    db.state.set_multiplier("Level", f64::from(level));
    for (name, value) in ["Str", "Dex", "Int"].into_iter().zip(attributes) {
        add(db, name, ModType::Base, f64::from(value), None);
    }
    add(db, "Life", ModType::Base, 12.0, Some(per_level(38.0)));
    add(db, "Mana", ModType::Base, 6.0, Some(per_level(34.0)));
    add(
        db,
        "ManaRegen",
        ModType::Base,
        MANA_REGEN_BASE,
        Some(per_stat("Mana")),
    );
    add(db, "Evasion", ModType::Base, 15.0, None);
    add(db, "Accuracy", ModType::Base, 2.0, Some(per_level(-2.0)));
    add(db, "CritMultiplier", ModType::Base, 50.0, None);
    add(
        db,
        "DotMultiplier",
        ModType::Base,
        50.0,
        Some(ModTag::condition("CriticalStrike")),
    );
    add(db, "CritChanceCap", ModType::Base, 100.0, None);
    add(db, "ProjectileCount", ModType::Base, 1.0, None);
    add(db, "ActiveTotemLimit", ModType::Base, 1.0, None);
    add(db, "BleedStacksMax", ModType::Base, 1.0, None);
    add(db, "ImpaleStacksMax", ModType::Base, 5.0, None);
    seed_leech_caps(db);
    for element in ELEMENTS {
        add(
            db,
            &format!("{element}Resist"),
            ModType::Base,
            config.resistance_penalty(),
            None,
        );
        add(
            db,
            &format!("{element}ResistMax"),
            ModType::Base,
            MAX_RESIST,
            None,
        );
        add(
            db,
            &format!("Totem{element}ResistMax"),
            ModType::Base,
            MAX_RESIST,
            None,
        );
        let totem = if element == "Chaos" { 20.0 } else { 40.0 };
        add(
            db,
            &format!("Totem{element}Resist"),
            ModType::Base,
            totem,
            None,
        );
    }
    add(db, "BlockChanceMax", ModType::Base, MAX_RESIST, None);
    add(db, "SpellBlockChanceMax", ModType::Base, MAX_RESIST, None);
    add(db, "SpellDodgeChanceMax", ModType::Base, MAX_RESIST, None);
    add(db, "ChargeDuration", ModType::Base, 10.0, None);
    seed_charges(db);
    add(
        db,
        "ArmourAppliesToPhysicalDamageTaken",
        ModType::Base,
        100.0,
        None,
    );
    seed_dual_wield(db);
    db.add_mod(
        Mod::number("Damage", ModType::More, 200.0)
            .with_source(SOURCE)
            .with_keyword_flags(KeywordFlags::BLEED)
            .with_tag(ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some("Moving".to_owned()),
                neg: false,
            })
            .with_tag(ModTag::not_condition("NoExtraBleedDamageToMovingEnemy")),
    );
    db.add_mod(
        Mod::flag("Condition:BloodStance")
            .with_source(SOURCE)
            .with_tag(ModTag::not_condition("SandStance")),
    );
    db.add_mod(
        Mod::flag("Condition:PrideMinEffect")
            .with_source(SOURCE)
            .with_tag(ModTag::not_condition("PrideMaxEffect")),
    );
}

fn seed_dual_wield(db: &mut ModDB<'_>) {
    let dw = ModTag::condition("DualWielding");
    let no_block = ModTag::not_condition("NoInherentBlock");
    for (doubled, speed, block) in [(false, 10.0, 20.0), (true, 20.0, 40.0)] {
        let speed_tag = ModTag::Condition {
            var: "DoubledInherentDualWieldingSpeed".to_owned(),
            neg: !doubled,
        };
        let block_tag = ModTag::Condition {
            var: "DoubledInherentDualWieldingBlock".to_owned(),
            neg: !doubled,
        };
        db.add_mod(
            Mod::number("Speed", ModType::More, speed)
                .with_source(SOURCE)
                .with_flags(ModFlags::ATTACK)
                .with_tag(dw.clone())
                .with_tag(speed_tag),
        );
        db.add_mod(
            Mod::number("BlockChance", ModType::Base, block)
                .with_source(SOURCE)
                .with_tag(dw.clone())
                .with_tag(no_block.clone())
                .with_tag(block_tag),
        );
    }
}

fn per_stat(stat: &str) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        div: Some(1.0),
        ..PerStatTag::default()
    })
}

fn seed_charges(db: &mut ModDB<'_>) {
    for charge in ["Power", "Frenzy", "Endurance"] {
        add(db, &format!("{charge}ChargesMax"), ModType::Base, 3.0, None);
    }
    // `maximum_righteous_charges` and `maximum_blood_scythe_charges` character constants.
    for charge in ["Inspiration", "Blood"] {
        add(db, &format!("{charge}ChargesMax"), ModType::Base, 5.0, None);
    }
    add(db, "MaximumRage", ModType::Base, 30.0, None);
    add(db, "MaximumFortification", ModType::Base, 20.0, None);
    db.add_mod(
        Mod::flag("Fortified")
            .with_source(SOURCE)
            .with_tag(ModTag::condition("Fortified")),
    );
    add(
        db,
        "CritChance",
        ModType::Inc,
        50.0,
        Some(per_charge("PowerCharge")),
    );
    db.add_mod(
        Mod::number("Speed", ModType::Inc, 4.0)
            .with_source(SOURCE)
            .with_flags(ModFlags::ATTACK)
            .with_tag(ModTag::multiplier("FrenzyCharge")),
    );
    db.add_mod(
        Mod::number("Speed", ModType::Inc, 4.0)
            .with_source(SOURCE)
            .with_flags(ModFlags::CAST)
            .with_tag(ModTag::multiplier("FrenzyCharge")),
    );
    add(
        db,
        "Damage",
        ModType::More,
        4.0,
        Some(per_charge("FrenzyCharge")),
    );
    add(
        db,
        "PhysicalDamageReduction",
        ModType::Base,
        4.0,
        Some(per_charge("EnduranceCharge")),
    );
    add(
        db,
        "ElementalDamageReduction",
        ModType::Base,
        4.0,
        Some(per_charge("EnduranceCharge")),
    );
}

/// Adds the bandit reward (`bandit` config value).
pub(super) fn add_bandit(db: &mut ModDB<'_>, bandit: &str) {
    match bandit {
        "Alira" => add(db, "ElementalResist", ModType::Base, 15.0, None),
        "Kraityn" => add(db, "MovementSpeed", ModType::Inc, 8.0, None),
        "Oak" => add(db, "Life", ModType::Base, 40.0, None),
        _ => add(db, "ExtraPoints", ModType::Base, 1.0, None),
    }
}
