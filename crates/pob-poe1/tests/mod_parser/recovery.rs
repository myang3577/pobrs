//! Recovery, leech cap, and on-hit lines.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModDB, ModFlags, ModStore, ModTag, ModType};

use crate::support::{assert_mod, keystone_db, names, parse_complete, single};

#[test]
fn ghost_reaver_doubles_the_energy_shield_leech_cap() {
    let db = keystone_db("Ghost Reaver");
    let cfg = EvalConfig::default();
    assert_eq!(db.more(&["MaxEnergyShieldLeechRate"], &cfg), 2.0);
    assert!(db.flag(&["GhostReaver"], &cfg));
}

#[test]
fn doubled_es_leech_instance_cap_has_a_shared_limit() {
    let mods = parse_complete("Maximum Recovery per Energy Shield Leech is Doubled").mods;
    assert_eq!(mods.len(), 2);
    let (double, marker) = (&mods[0], &mods[1]);
    assert_eq!(
        (double.name.as_str(), double.mod_type),
        ("MaxEnergyShieldLeechInstance", ModType::More)
    );
    assert!(matches!(
        double.tags.as_slice(),
        [
            ModTag::Multiplier(_),
            ModTag::GlobalLimit { limit: 100.0, .. }
        ]
    ));
    assert_eq!(
        marker.name,
        "Multiplier:MaxEnergyShieldLeechInstanceDoubled"
    );
}

#[test]
fn eternal_youth_moves_recharge_to_life_and_halves_life_recovery() {
    let db = keystone_db("Eternal Youth");
    let cfg = EvalConfig::default();
    assert!(db.flag(&["EnergyShieldRechargeAppliesToLife"], &cfg));
    assert_eq!(db.more(&["LifeRegen"], &cfg), 0.5);
    assert_eq!(db.more(&["MaxLifeLeechRate"], &cfg), 0.5);
}

#[test]
fn eldritch_battery_lets_energy_shield_protect_mana() {
    let db = keystone_db("Eldritch Battery");
    assert!(db.flag(&["EnergyShieldProtectsMana"], &EvalConfig::default()));
}

#[test]
fn leech_cap_names() {
    let cases = [
        (
            "20% increased maximum recovery per life leech",
            "MaxLifeLeechInstance",
        ),
        (
            "20% increased maximum recovery per energy shield leech",
            "MaxEnergyShieldLeechInstance",
        ),
        (
            "20% increased maximum recovery per mana leech",
            "MaxManaLeechInstance",
        ),
        (
            "20% increased maximum total recovery per second from life leech",
            "MaxLifeLeechRate",
        ),
        (
            "20% increased maximum total energy shield recovery per second from leech",
            "MaxEnergyShieldLeechRate",
        ),
        (
            "20% increased maximum total mana recovery per second from leech",
            "MaxManaLeechRate",
        ),
    ];
    for (line, name) in cases {
        assert_mod(line, name, ModType::Inc, 20.0);
    }
    assert_eq!(
        names(
            "20% increased maximum total life, mana and energy shield recovery per second from leech"
        ),
        [
            "MaxLifeLeechRate",
            "MaxManaLeechRate",
            "MaxEnergyShieldLeechRate"
        ]
    );
}

#[test]
fn recharge_delay_regeneration_and_recovery_rate_names() {
    assert_mod(
        "20% faster start of Energy Shield Recharge",
        "EnergyShieldRechargeFaster",
        ModType::Inc,
        20.0,
    );
    assert_mod(
        "20% increased Restoration of Ward",
        "WardRechargeFaster",
        ModType::Inc,
        20.0,
    );
    assert_mod(
        "20% increased Energy Shield Regeneration Rate",
        "EnergyShieldRegen",
        ModType::Inc,
        20.0,
    );
    assert_eq!(
        names("10% increased Recovery rate of Life and Energy Shield"),
        ["LifeRecoveryRate", "EnergyShieldRecoveryRate"]
    );
    assert_eq!(
        names("10% increased Recovery rate of Life, Mana and Energy Shield"),
        [
            "LifeRecoveryRate",
            "ManaRecoveryRate",
            "EnergyShieldRecoveryRate"
        ]
    );
}

#[test]
fn per_enemy_hit_recovery_needs_a_hit() {
    for line in [
        "Gain 3 Life per Enemy Hit",
        "Gain 3 Mana per Enemy Hit",
        "Gain 3 Energy Shield per Enemy Hit",
    ] {
        assert!(single(line).flags.contains(ModFlags::HIT), "line: {line}");
    }
    let on_kill = single("Gain 3 Life per Enemy Killed");
    assert!(!on_kill.flags.contains(ModFlags::HIT));
}

#[test]
fn regeneration_conversion_lines() {
    assert_mod(
        "Increases and Reductions to Light Radius also apply to Life Regeneration Rate at 50% value",
        "LightRadiusAppliesToLifeRegen",
        ModType::Max,
        50.0,
    );
    assert_mod(
        "Increases and Reductions to Mana Regeneration Rate also apply to Energy Shield \
         Recharge Rate at 40% of their value",
        "ManaRegenAppliesToEnergyShieldRecharge",
        ModType::Max,
        40.0,
    );
    let armour = parse_complete(
        "Increases and Reductions to Armour also apply to Energy Shield Recharge Rate at 20% \
         of their value",
    );
    assert_eq!(
        armour
            .mods
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        [
            "ArmourAppliesToEnergyShieldRecharge",
            "ImprovedArmourAppliesToEnergyShieldRecharge"
        ]
    );
    assert_eq!(
        names("Damage taken Recouped as Life is also Recouped as Energy Shield"),
        ["AddLifeRecoupToEnergyShieldRecoup"]
    );
}

#[test]
fn ground_skill_leech_and_varunastra_lines() {
    let totem = assert_mod(
        "5% of Damage dealt by your Totems is Leeched to you as Life",
        "DamageLifeLeechToPlayer",
        ModType::Base,
        5.0,
    );
    assert_eq!(totem.keyword_flags, KeywordFlags::TOTEM);
    let mine = assert_mod(
        "5% of Damage dealt by Mines is Leeched to you as Life",
        "DamageLifeLeechToPlayer",
        ModType::Base,
        5.0,
    );
    assert_eq!(mine.keyword_flags, KeywordFlags::MINE);
    assert_eq!(
        names("Counts as all One Handed Melee Weapon Types"),
        ["WeaponData"]
    );
}

#[test]
fn leech_recovery_rate_lines_increase_the_leech_rate() {
    assert_mod(
        "100% increased total Recovery per second from Life Leech",
        "LifeLeechRate",
        ModType::Inc,
        100.0,
    );
    assert_mod(
        "20% increased Recovery per second from Mana Leech",
        "ManaLeechRate",
        ModType::Inc,
        20.0,
    );
}

#[test]
fn parses_totem_trap_mine_and_brand_stats() {
    let cases: &[(&str, &str, f64)] = &[
        ("30% increased Totem Duration", "TotemDuration", 30.0),
        (
            "15% increased Totem Placement speed",
            "TotemPlacementSpeed",
            15.0,
        ),
        ("20% increased Totem Life", "TotemLife", 20.0),
        (
            "10% increased Trap Throwing Speed",
            "TrapThrowingSpeed",
            10.0,
        ),
        ("10% increased Trap Duration", "TrapDuration", 10.0),
        ("10% increased Mine Laying Speed", "MineLayingSpeed", 10.0),
        ("10% increased Mine Duration", "MineDuration", 10.0),
        (
            "10% increased Brand Activation Frequency",
            "BrandActivationFrequency",
            10.0,
        ),
    ];
    for (line, name, value) in cases {
        assert_mod(line, name, ModType::Inc, *value);
    }
}

#[test]
fn accuracy_equal_to_an_attribute_scales_with_the_attribute() {
    for (line, stat, factor) in [
        (
            "Gain Accuracy Rating equal to your Intelligence",
            "Int",
            1.0,
        ),
        ("Gain Accuracy Rating equal to your Strength", "Str", 1.0),
        (
            "Gain Accuracy Rating equal to twice your Strength",
            "Str",
            2.0,
        ),
    ] {
        let m = assert_mod(line, "Accuracy", ModType::Base, factor);
        assert!(
            m.tags
                .iter()
                .any(|t| matches!(t, ModTag::PerStat(p) if p.stat == stat)),
            "{line}"
        );
    }
}

#[test]
fn flask_lines_use_the_flask_modifier_names() {
    for (line, name, mod_type, value) in [
        (
            "65% increased Amount Recovered",
            "FlaskRecovery",
            ModType::Inc,
            65.0,
        ),
        (
            "33% reduced Recovery rate",
            "FlaskRecoveryRate",
            ModType::Inc,
            -33.0,
        ),
        (
            "15% reduced Charges per use",
            "FlaskChargesUsed",
            ModType::Inc,
            -15.0,
        ),
        (
            "+17 to Maximum Charges",
            "FlaskCharges",
            ModType::Base,
            17.0,
        ),
        ("16% increased Duration", "Duration", ModType::Inc, 16.0),
        (
            "Life Flasks gain 3 Charges every 3 seconds",
            "LifeFlaskChargesGenerated",
            ModType::Base,
            1.0,
        ),
    ] {
        assert_mod(line, name, mod_type, value);
    }
}

#[test]
fn flask_immunity_lines_need_an_active_flask() {
    let m = single("Grants Immunity to Bleeding for 9 seconds if used while Bleeding");
    assert_eq!(m.name, "BleedImmune");
    assert!(matches!(&m.tags[0], ModTag::Condition { var, .. } if var == "UsingFlask"));
}

#[test]
fn wise_oak_lines_follow_the_lowest_and_highest_uncapped_resistance() {
    let mut db = ModDB::new();
    for line in [
        "During Effect, 6% reduced Damage taken of each Element for which your Uncapped \
         Elemental Resistance is lowest",
        "During Effect, Damage Penetrates 8% Resistance of each Element for which your \
         Uncapped Elemental Resistance is highest",
    ] {
        db.add_list(&parse_complete(line).mods);
    }
    for (stat, value) in [
        ("LightningResistTotal", 73.0),
        ("ColdResistTotal", 115.0),
        ("FireResistTotal", 166.0),
    ] {
        db.state.set_stat(stat, value);
    }
    let cfg = EvalConfig::default();
    let sum = |mod_type, name| db.sum(mod_type, &[name], &cfg);
    assert_eq!(sum(ModType::Inc, "LightningDamageTaken"), -6.0);
    assert_eq!(sum(ModType::Inc, "ColdDamageTaken"), 0.0);
    assert_eq!(sum(ModType::Inc, "FireDamageTaken"), 0.0);
    assert_eq!(sum(ModType::Base, "FirePenetration"), 8.0);
    assert_eq!(sum(ModType::Base, "ColdPenetration"), 0.0);
    assert_eq!(sum(ModType::Base, "LightningPenetration"), 0.0);
}

#[test]
fn poisoned_and_marked_enemies_never_crit_through_enemy_modifiers() {
    for line in [
        "Enemies Poisoned by you cannot deal Critical Strikes",
        "Marked Enemy cannot deal Critical Strikes",
    ] {
        assert_eq!(names(line), ["EnemyModifier", "EnemyModifier"], "{line}");
    }
}

#[test]
fn flask_effect_not_removed_lines_set_the_flask_kind_flag() {
    for (line, name) in [
        (
            "Life flask effects are not removed when Unreserved Life is Filled",
            "LifeFlaskEffectNotRemoved",
        ),
        (
            "Mana Flask Effects are not removed when Unreserved Mana is Filled",
            "ManaFlaskEffectNotRemoved",
        ),
        (
            "Effect is not removed when Unreserved Mana is Filled",
            "ManaFlaskEffectNotRemoved",
        ),
    ] {
        assert_eq!(names(line), [name], "line: {line}");
    }
}

#[test]
fn summoned_totem_regeneration_applies_to_you_and_your_totems() {
    let mods = parse_complete(
        "You and your Totems Regenerate 0.5% of Life per second for each Summoned Totem",
    )
    .mods;
    assert_eq!(mods.len(), 2);
    for m in &mods {
        assert_eq!(m.name, "LifeRegenPercent");
        assert_eq!(m.mod_type, ModType::Base);
        assert_eq!(m.value.as_number(), Some(0.5));
    }
    // As upstream, only the modifier of the player scales with the totems.
    assert!(
        matches!(&mods[0].tags[..], [ModTag::PerStat(tag)] if tag.stat == "TotemsSummoned"),
        "tags: {:?}",
        mods[0].tags
    );
    assert_eq!(mods[1].tags, []);
    let flags: Vec<KeywordFlags> = mods.iter().map(|m| m.keyword_flags).collect();
    assert_eq!(flags, [KeywordFlags::NONE, KeywordFlags::TOTEM]);
}

#[test]
fn energy_shield_regeneration_while_a_rare_or_unique_enemy_is_nearby() {
    let m = assert_mod(
        "Regenerate 150 Energy Shield per second while a Rare or Unique Enemy is Nearby",
        "EnergyShieldRegen",
        ModType::Base,
        150.0,
    );
    assert_eq!(
        m.tags,
        [ModTag::ActorConditionList {
            actor: "enemy".to_owned(),
            var_list: vec![
                "NearbyRareOrUniqueEnemy".to_owned(),
                "RareOrUnique".to_owned()
            ],
            neg: false,
        }]
    );
}
