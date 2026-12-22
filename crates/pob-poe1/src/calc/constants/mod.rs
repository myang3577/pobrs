//! Base character modifiers from `CalcSetup.initModDB` and `Data/Misc.lua`.

mod charges;
mod pantheon;

use pob_core::mod_db::{
    KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, MultiplierTag, PerStatTag,
};
use pob_data_gen::constants::{CharacterClass, Poe1CharacterConstants, Poe1Constants};

use self::charges::seed_charges;
pub(super) use self::pantheon::add_pantheons;
use super::config::Config;

const SOURCE: &str = "Base";
const ELEMENTS: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];
/// Highest spell dodge chance in percent. Upstream types it in `CalcSetup.lua:45`; it is not the
/// attack `DodgeChanceCap` of `data.misc`.
const SPELL_DODGE_CHANCE_MAX: f64 = 75.0;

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

/// Seeds the maximum leech rate and instance caps (`CalcSetup.lua`).
fn seed_leech_caps(db: &mut ModDB<'_>, character: &Poe1CharacterConstants) {
    for (resource, rate, instance) in [
        (
            "Life",
            character.maximum_life_leech_rate,
            character.maximum_life_leech_instance,
        ),
        (
            "Mana",
            character.maximum_mana_leech_rate,
            character.maximum_mana_leech_instance,
        ),
        (
            "EnergyShield",
            character.maximum_energy_shield_leech_rate,
            character.maximum_energy_shield_leech_instance,
        ),
    ] {
        add(
            db,
            &format!("Max{resource}LeechRate"),
            ModType::Base,
            rate / 60.0,
            None,
        );
        add(
            db,
            &format!("Max{resource}LeechInstance"),
            ModType::Base,
            instance,
            None,
        );
    }
}

/// Seeds the constants that the player and its minions have (`calcs.initModDB`).
pub(super) fn seed_actor(db: &mut ModDB<'_>, constants: &Poe1Constants) {
    let character = &constants.character;
    for (name, value) in [
        ("CritChanceCap", 100.0),
        ("ArmourAppliesToPhysicalDamageTaken", 100.0),
        ("ActiveTotemLimit", character.base_number_of_totems_allowed),
        ("BleedStacksMax", 1.0),
        (
            "ImpaleStacksMax",
            character.impaled_debuff_number_of_reflected_hits,
        ),
        ("BlockChanceMax", character.maximum_block),
        ("SpellBlockChanceMax", character.base_maximum_spell_block),
        ("SpellDodgeChanceMax", SPELL_DODGE_CHANCE_MAX),
        ("ChargeDuration", 10.0),
        ("PowerChargesMax", character.max_power_charges),
        ("FrenzyChargesMax", character.max_frenzy_charges),
        ("EnduranceChargesMax", character.max_endurance_charges),
        ("InspirationChargesMax", character.maximum_righteous_charges),
        ("BloodChargesMax", character.maximum_blood_scythe_charges),
        ("TrapThrowingTime", 0.6),
        ("MineLayingTime", 0.3),
        ("WarcryCastTime", 0.8),
        ("TotemPlacementTime", 0.6),
        ("BallistaPlacementTime", 0.5),
    ] {
        add(db, name, ModType::Base, value, None);
    }
    for element in ELEMENTS {
        for prefix in ["", "Totem"] {
            let name = format!("{prefix}{element}ResistMax");
            add(
                db,
                &name,
                ModType::Base,
                character.base_maximum_all_resistances,
                None,
            );
        }
    }
    seed_leech_caps(db, character);
}

/// Seeds the effects of the conditions of a minion.
pub(super) fn seed_minion_conditions(db: &mut ModDB<'_>) {
    for (flag, condition) in [
        ("Onslaught", "Onslaught"),
        ("UnholyMight", "UnholyMight"),
        ("ChaoticMight", "ChaoticMight"),
        ("Fortify", "Fortify"),
        ("Fortified", "Fortified"),
        ("Tailwind", "Tailwind"),
        ("Adrenaline", "Adrenaline"),
        ("Fanaticism", "Fanaticism"),
        ("Convergence", "Convergence"),
        ("LuckyHits", "LuckyHits"),
        ("Blind", "Blinded"),
        ("Chill", "Chilled"),
        ("Freeze", "Frozen"),
    ] {
        let tag = ModTag::condition(condition);
        db.add_mod(Mod::flag(flag).with_source(SOURCE).with_tag(tag));
    }
    let conditional = |name: &str, kind: ModType, value: f64, condition: &str| {
        Mod::number(name, kind, value)
            .with_source(SOURCE)
            .with_tag(ModTag::condition(condition))
    };
    db.add_list(&[
        conditional("MovementSpeed", ModType::Inc, -30.0, "Maimed"),
        conditional("DamageTaken", ModType::Inc, 10.0, "Intimidated").with_flags(ModFlags::ATTACK),
        conditional("DamageTaken", ModType::Inc, 10.0, "Unnerved").with_flags(ModFlags::SPELL),
        conditional("Damage", ModType::More, -10.0, "Debilitated"),
        conditional("MovementSpeed", ModType::More, -20.0, "Debilitated"),
        conditional("PhysicalDamageReduction", ModType::Base, -15.0, "Crushed"),
    ]);
    seed_malignant_madness(db);
}

/// Seeds attributes, pools, resistances, and charge effects. The base life and mana are those of
/// the class row of the client `Characters` table.
pub(super) fn seed(
    db: &mut ModDB<'_>,
    (attributes, class): ([u32; 3], &CharacterClass),
    level: u32,
    config: &Config,
    constants: &Poe1Constants,
) {
    let character = &constants.character;
    seed_actor(db, constants);
    db.state.set_multiplier("Level", f64::from(level));
    for (name, value) in ["Str", "Dex", "Int"].into_iter().zip(attributes) {
        add(db, name, ModType::Base, f64::from(value), None);
    }
    add(
        db,
        "Life",
        ModType::Base,
        character.life_per_level,
        Some(per_level(f64::from(class.base_max_life))),
    );
    add(
        db,
        "Mana",
        ModType::Base,
        character.mana_per_level,
        Some(per_level(f64::from(class.base_max_mana))),
    );
    add(
        db,
        "ManaRegen",
        ModType::Base,
        constants.misc.mana_regen_base,
        Some(per_stat("Mana")),
    );
    add(
        db,
        "Evasion",
        ModType::Base,
        character.base_evasion_rating,
        None,
    );
    add(
        db,
        "Accuracy",
        ModType::Base,
        character.accuracy_rating_per_level,
        Some(per_level(-character.accuracy_rating_per_level)),
    );
    add(
        db,
        "CritMultiplier",
        ModType::Base,
        character.base_critical_strike_multiplier - 100.0,
        None,
    );
    add(
        db,
        "DotMultiplier",
        ModType::Base,
        character.critical_ailment_dot_multiplier,
        Some(ModTag::condition("CriticalStrike")),
    );
    add(db, "ProjectileCount", ModType::Base, 1.0, None);
    add(db, "TinctureLimit", ModType::Base, 1.0, None);
    for element in ELEMENTS {
        add(
            db,
            &format!("{element}Resist"),
            ModType::Base,
            config.resistance_penalty(),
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
    seed_charges(db, character);
    seed_dual_wield(db, character);
    seed_malignant_madness(db);
    db.add_mod(
        moving_enemy_bleed_damage()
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

/// Malignant Madness of the character (`CalcSetup.lua:86`).
fn seed_malignant_madness(db: &mut ModDB<'_>) {
    for (name, mod_type) in [("Damage", ModType::More), ("ActionSpeed", ModType::Inc)] {
        db.add_mod(
            Mod::number(name, mod_type, -10.0)
                .with_source(SOURCE)
                .with_tag(ModTag::condition("MalignantMadness")),
        );
    }
}

/// Bleeding deals more damage to a moving enemy (`CalcSetup.lua`, `CalcPerform.lua:1233`).
pub(super) fn moving_enemy_bleed_damage() -> Mod {
    Mod::number("Damage", ModType::More, 200.0)
        .with_source(SOURCE)
        .with_keyword_flags(KeywordFlags::BLEED)
        .with_tag(ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some("Moving".to_owned()),
            neg: false,
        })
}

fn seed_dual_wield(db: &mut ModDB<'_>, character: &Poe1CharacterConstants) {
    let dw = ModTag::condition("DualWielding");
    let no_block = ModTag::not_condition("NoInherentBlock");
    for (doubled, multiplier) in [(false, 1.0), (true, 2.0)] {
        let speed_tag = ModTag::Condition {
            var: "DoubledInherentDualWieldingSpeed".to_owned(),
            neg: !doubled,
        };
        let block_tag = ModTag::Condition {
            var: "DoubledInherentDualWieldingBlock".to_owned(),
            neg: !doubled,
        };
        db.add_mod(
            Mod::number(
                "Speed",
                ModType::More,
                character.dual_wield_attack_speed * multiplier,
            )
            .with_source(SOURCE)
            .with_flags(ModFlags::ATTACK)
            .with_tag(dw.clone())
            .with_tag(speed_tag),
        );
        db.add_mod(
            Mod::number(
                "BlockChance",
                ModType::Base,
                character.dual_wield_block * multiplier,
            )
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

/// Act 2 bandit choice in `PoE` 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bandit {
    /// Kill all bandits (Eramir's +1 passive skill point).
    #[default]
    KillAll,
    /// Help Alira (+15% to all elemental resistances).
    Alira,
    /// Help Kraityn (+8% increased movement speed).
    Kraityn,
    /// Help Oak (+40 to maximum life).
    Oak,
}

impl Bandit {
    /// Parses the build XML or config `bandit` identifier.
    #[must_use]
    pub fn from_config(value: Option<&str>) -> Self {
        match value {
            Some("Alira") => Self::Alira,
            Some("Kraityn") => Self::Kraityn,
            Some("Oak") => Self::Oak,
            _ => Self::KillAll,
        }
    }
}

/// Adds the bandit reward for the selected [`Bandit`].
pub(super) fn add_bandit(db: &mut ModDB<'_>, bandit: Bandit) {
    match bandit {
        Bandit::Alira => add(db, "ElementalResist", ModType::Base, 15.0, None),
        Bandit::Kraityn => add(db, "MovementSpeed", ModType::Inc, 8.0, None),
        Bandit::Oak => add(db, "Life", ModType::Base, 40.0, None),
        Bandit::KillAll => add(db, "ExtraPoints", ModType::Base, 1.0, None),
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::EvalConfig;

    use super::*;

    #[test]
    fn bandit_parses_known_ids_and_applies_rewards() {
        assert_eq!(Bandit::from_config(Some("Alira")), Bandit::Alira);
        assert_eq!(Bandit::from_config(Some("Kraityn")), Bandit::Kraityn);
        assert_eq!(Bandit::from_config(Some("Oak")), Bandit::Oak);
        assert_eq!(Bandit::from_config(Some("None")), Bandit::KillAll);
        assert_eq!(Bandit::from_config(Some("Eramir")), Bandit::KillAll);
        assert_eq!(Bandit::from_config(None), Bandit::KillAll);

        let cfg = EvalConfig::default();
        for (bandit, stat, mod_type, expected) in [
            (Bandit::Alira, "ElementalResist", ModType::Base, 15.0),
            (Bandit::Kraityn, "MovementSpeed", ModType::Inc, 8.0),
            (Bandit::Oak, "Life", ModType::Base, 40.0),
            (Bandit::KillAll, "ExtraPoints", ModType::Base, 1.0),
        ] {
            let mut db = ModDB::new();
            add_bandit(&mut db, bandit);
            assert_eq!(db.sum(mod_type, &[stat], &cfg), expected, "{bandit:?}");
        }
    }
}
