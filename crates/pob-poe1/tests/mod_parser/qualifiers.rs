//! Flags, conditions, multipliers, and per-stat scaling.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, PerStatTag};

use crate::support::{assert_mod, parse_complete, single, tags};
use pob_core::mod_db::ModType::{self, Inc};

fn cond(var: &str) -> ModTag {
    ModTag::condition(var)
}

#[test]
fn weapon_and_mode_flags() {
    let bows = assert_mod("10% increased Damage with Bows", "Damage", Inc, 10.0);
    assert_eq!(bows.flags, ModFlags::BOW | ModFlags::HIT);
    let attacks = assert_mod("10% increased Damage with Attacks", "Damage", Inc, 10.0);
    assert_eq!(attacks.keyword_flags, KeywordFlags::ATTACK);
    let spells = assert_mod("10% increased Damage with Spells", "Damage", Inc, 10.0);
    assert_eq!(spells.keyword_flags, KeywordFlags::SPELL);
    let melee = assert_mod(
        "10% increased Damage with Melee Weapons",
        "Damage",
        Inc,
        10.0,
    );
    assert_eq!(melee.flags.bits(), 0x0400_0000);
    let swords = assert_mod("10% increased Attack Speed with Swords", "Speed", Inc, 10.0);
    assert_eq!(
        swords.flags,
        ModFlags::ATTACK | ModFlags::SWORD | ModFlags::HIT
    );
}

#[test]
fn weapon_prefix_lines() {
    let m = assert_mod("Axe Attacks deal 20% increased Damage", "Damage", Inc, 20.0);
    assert_eq!(m.flags, ModFlags::AXE);
    let m = assert_mod(
        "Wand Attacks have 5% increased Critical Strike Chance",
        "CritChance",
        Inc,
        5.0,
    );
    assert_eq!(m.flags, ModFlags::WAND);
}

#[test]
fn holding_and_wielding_conditions() {
    let shield = tags("10% increased Damage while holding a Shield");
    assert_eq!(
        shield,
        [ModTag::ConditionList {
            var_list: vec!["UsingShield".to_owned()],
            neg: false
        }]
    );
    assert_eq!(
        tags("10% increased Damage while Dual Wielding"),
        [cond("DualWielding")]
    );
    assert_eq!(
        tags("10% increased Damage while wielding a Staff"),
        [cond("UsingStaff")]
    );
    assert_eq!(
        tags("10% increased Damage while holding a Fishing Rod"),
        [cond("UsingFishing")]
    );
}

#[test]
fn life_conditions() {
    assert_eq!(
        tags("20% increased Damage while on Full Life"),
        [cond("FullLife")]
    );
    assert_eq!(
        tags("20% increased Damage while on Low Life"),
        [cond("LowLife")]
    );
    assert_eq!(
        tags("20% increased Damage while not on Low Life"),
        [ModTag::not_condition("LowLife")]
    );
}

#[test]
fn recent_event_conditions() {
    assert_eq!(
        tags("30% increased Critical Strike Chance if you have Crit Recently"),
        [cond("CritRecently")]
    );
    assert_eq!(
        tags("10% increased Damage if you've Killed Recently"),
        [cond("KilledRecently")]
    );
    assert_eq!(
        tags("10% increased Damage if you haven't dealt a Critical Strike Recently"),
        [ModTag::not_condition("CritRecently")]
    );
}

#[test]
fn enemy_conditions() {
    for (line, var) in [
        ("20% increased Damage against Chilled Enemies", "Chilled"),
        ("20% increased Damage against Ignited Enemies", "Ignited"),
        ("20% increased Damage against Shocked Enemies", "Shocked"),
    ] {
        let expected = ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some(var.to_owned()),
            neg: false,
        };
        assert_eq!(tags(line), [expected]);
    }
}

#[test]
fn charge_multipliers() {
    assert_eq!(
        tags("5% increased Damage per Power Charge"),
        [ModTag::multiplier("PowerCharge")]
    );
    assert_eq!(
        tags("5% increased Attack Speed per Frenzy Charge"),
        [ModTag::multiplier("FrenzyCharge")]
    );
    assert_eq!(
        tags("1% additional Physical Damage Reduction per Endurance Charge"),
        [ModTag::multiplier("EnduranceCharge")]
    );
}

#[test]
fn per_attribute_scaling() {
    let expected = |stat: &str, div: f64| {
        [ModTag::PerStat(PerStatTag {
            stat: stat.to_owned(),
            div: Some(div),
            ..PerStatTag::default()
        })]
    };
    assert_eq!(
        tags("1% increased Damage per 10 Strength"),
        expected("Str", 10.0)
    );
    assert_eq!(
        tags("2% increased Evasion Rating per 5 Dexterity"),
        expected("Dex", 5.0)
    );
    assert_eq!(
        tags("1% increased Spell Damage per 16 Intelligence"),
        expected("Int", 16.0)
    );
    let plain = tags("1% increased Damage per Strength");
    assert!(matches!(&plain[0], ModTag::PerStat(t) if t.stat == "Str" && t.div.is_none()));
}

#[test]
fn flags_and_tags_combine() {
    let m = single("10% increased Attack Speed with Bows while on Low Life");
    assert_eq!(m.flags, ModFlags::ATTACK | ModFlags::BOW | ModFlags::HIT);
    assert_eq!(m.tags, [cond("LowLife")]);
}

#[test]
fn unknown_qualifier_stays_unparsed() {
    let result = pob_poe1::mod_parser::parse_mod("10% increased Damage while frobnicating");
    assert_eq!(result.mods.len(), 1);
    assert_eq!(
        result.unparsed_remainder.as_deref(),
        Some("while frobnicating")
    );
    assert!(!result.is_complete());
}

#[test]
fn skill_prefixes_and_keyword_names() {
    let m = assert_mod(
        "Attack Skills deal 20% increased Damage while holding a Shield",
        "Damage",
        Inc,
        20.0,
    );
    assert_eq!(m.keyword_flags, KeywordFlags::ATTACK);
    assert_eq!(m.tags.len(), 1);
    let m = assert_mod("12% increased Trap Damage", "Damage", Inc, 12.0);
    assert_eq!(m.keyword_flags, KeywordFlags::TRAP);
    let m = assert_mod(
        "12% increased Physical Damage with Maces or Sceptres",
        "PhysicalDamage",
        Inc,
        12.0,
    );
    assert_eq!(m.flags, ModFlags::MACE | ModFlags::HIT);
    assert_mod(
        "50% increased Global Critical Strike Chance",
        "CritChance",
        Inc,
        50.0,
    );
}

#[test]
fn unencumbered_lines_need_the_unencumbered_condition() {
    for line in [
        "10% increased Damage while Unencumbered",
        "10% increased Damage while you are Unencumbered",
    ] {
        assert_eq!(tags(line), [cond("Unencumbered")], "{line}");
    }
}

#[test]
fn per_player_maximum_life_scales_with_the_life_of_the_player() {
    let m = assert_mod(
        "4% increased Spell Critical Strike Chance per 100 Player Maximum Life",
        "CritChance",
        Inc,
        4.0,
    );
    assert_eq!(
        m.tags,
        [ModTag::PerStat(PerStatTag {
            stat: "Life".to_owned(),
            actor: Some("player".to_owned()),
            div: Some(100.0),
            ..PerStatTag::default()
        })]
    );
}

#[test]
fn critical_strikes_against_enemies_on_consecrated_ground_need_the_enemy_condition() {
    let tags = tags("118% increased Critical Strike Chance against Enemies on Consecrated Ground");
    assert!(tags.iter().any(|tag| matches!(
        tag,
        ModTag::ActorCondition { actor, var, .. }
            if actor.as_deref() == Some("enemy")
                && var.as_deref() == Some("OnConsecratedGround")
    )));
}

#[test]
fn socketed_spells_grant_extra_skill_modifiers_to_spell_gems() {
    let m = single("Socketed Spells have +3% to Critical Strike Chance");
    assert_eq!(m.name, "ExtraSkillMod");
    assert!(m.tags.iter().any(|tag| matches!(
        tag,
        ModTag::SocketedIn(socketed) if socketed.keyword.as_deref() == Some("spell")
    )));
}

#[test]
fn shrine_buff_without_flasks_needs_no_flask_effect() {
    let m = single("You have Diamond Shrine Buff while affected by no Flasks");
    assert_eq!(m.name, "Condition:DiamondShrine");
    assert_eq!(m.tags, [ModTag::not_condition("UsingFlask")]);
}

#[test]
fn additional_projectile_lines_add_to_the_projectile_count() {
    let totems = assert_mod(
        "Totems fire 2 additional Projectiles",
        "ProjectileCount",
        ModType::Base,
        2.0,
    );
    assert_eq!(totems.keyword_flags, KeywordFlags::TOTEM);
    let spells = assert_mod(
        "Spells fire an additional Projectile",
        "ProjectileCount",
        ModType::Base,
        1.0,
    );
    assert_eq!(spells.flags, ModFlags::SPELL);
    assert_mod(
        "Skills fire an additional Projectile",
        "ProjectileCount",
        ModType::Base,
        1.0,
    );
}

#[test]
fn affected_by_herald_lines_use_the_herald_condition() {
    for line in [
        "1% increased Attack and Cast Speed while affected by a Herald",
        "10% increased Damage while affected by a Herald",
    ] {
        assert_eq!(tags(line), vec![cond("AffectedByHerald")], "{line}");
    }
}

#[test]
fn hand_qualified_lines_use_the_hand_attack_condition() {
    for (line, hand) in [
        (
            "30% increased Attack Speed with Off Hand while Dual Wielding",
            "OffHandAttack",
        ),
        (
            "30% increased Off Hand Attack Speed while wielding two different Weapon Types",
            "OffHandAttack",
        ),
        (
            "60% increased Main Hand Attack Damage while wielding two different Weapon Types",
            "MainHandAttack",
        ),
    ] {
        assert!(tags(line).contains(&cond(hand)), "{line}");
    }
}

#[test]
fn wielding_two_different_weapon_types_uses_its_own_condition() {
    let line = "60% increased Main Hand Attack Damage while wielding two different Weapon Types";
    assert!(tags(line).contains(&cond("WieldingDifferentWeaponTypes")));
}

#[test]
fn long_hand_phrases_win_over_the_bare_hand_tags() {
    let empty = tags("10% increased Damage while your off hand is empty");
    assert!(empty.contains(&cond("OffHandIsEmpty")));
    assert!(!empty.contains(&cond("OffHandAttack")));
    let recent = tags("10% increased Damage if you've hit with your main hand weapon recently");
    assert!(recent.contains(&cond("HitRecentlyWithWeapon")));
    assert!(!recent.contains(&cond("MainHandAttack")));
    assert!(
        tags("10% increased Damage when in main hand").contains(&ModTag::SlotNumber { num: 1 })
    );
    assert!(tags("10% increased Damage when in off hand").contains(&ModTag::SlotNumber { num: 2 }));
}

#[test]
fn per_brand_scales_with_active_brands_up_to_the_global_limit() {
    use pob_core::mod_db::{EvalConfig, ModDB, ModStore};
    let result = parse_complete("4% increased Damage per Brand, up to a maximum of 40%");
    let damage = |brands: f64| {
        let mut db = ModDB::new();
        db.add_list(&result.mods);
        db.state.set_multiplier("ActiveBrand", brands);
        db.sum(Inc, &["Damage"], &EvalConfig::default())
    };
    assert_eq!(damage(5.0), 20.0);
    assert_eq!(damage(12.0), 40.0);
    assert!(
        single("10% increased Damage per Brand")
            .tags
            .contains(&ModTag::multiplier("ActiveBrand"))
    );
}

#[test]
fn culling_strike_lines_set_the_cull_percent() {
    let plain = assert_mod("Culling Strike", "CullPercent", ModType::Max, 10.0);
    assert!(
        plain
            .tags
            .iter()
            .any(|t| matches!(t, ModTag::GlobalEffect { .. }))
    );
    assert!(plain.tags.contains(&ModTag::Unscalable));
    let marked = assert_mod(
        "Culling Strike against Marked Enemy",
        "CullPercent",
        ModType::Max,
        10.0,
    );
    assert!(
        !marked
            .tags
            .iter()
            .any(|t| matches!(t, ModTag::GlobalEffect { .. }))
    );
    let spells = assert_mod(
        "Your Spells have Culling Strike",
        "CullPercent",
        ModType::Max,
        10.0,
    );
    assert_eq!(spells.flags, ModFlags::SPELL);
    assert_mod(
        "Critical Strikes have Culling Strike",
        "CriticalCullPercent",
        ModType::Max,
        10.0,
    );
}

#[test]
fn blind_lines_modify_the_enemy_and_its_damage_taken() {
    for line in [
        "Nearby Enemies are Blinded",
        "Enemies within 3.5 metres are Blinded",
        "Blind Enemies on Hit",
        "15% increased Blind Effect",
    ] {
        assert_eq!(single(line).name, "EnemyModifier", "{line}");
    }
    let taken = assert_mod(
        "15% reduced Damage taken from Blinded Enemies",
        "DamageTaken",
        Inc,
        -15.0,
    );
    assert!(taken.tags.iter().any(|t| matches!(
        t,
        ModTag::ActorCondition { var: Some(var), .. } if var == "Blinded"
    )));
}

#[test]
fn suppression_lines_set_recovery_and_luck() {
    assert_mod(
        "Recover 50 Energy Shield when you Suppress Spell Damage",
        "EnergyShieldOnSuppress",
        ModType::Base,
        50.0,
    );
    for line in [
        "Chance to Suppress Spell Damage is Lucky",
        "Your Chance to Suppress Spell Damage is Lucky",
    ] {
        assert_eq!(single(line).name, "SpellSuppressionChanceIsLucky", "{line}");
    }
}

#[test]
fn recent_use_and_stance_phrases_add_conditions() {
    for (line, condition) in [
        (
            "+1 to Dexterity if you've Cast a Spell Recently",
            "CastSpellRecently",
        ),
        (
            "+1 to Dexterity if you have Attacked Recently",
            "AttackedRecently",
        ),
        (
            "+1 to Dexterity if you've Used a Minion Skill Recently",
            "UsedMinionSkillRecently",
        ),
        (
            "+1 to Dexterity if you've Used a Movement Skill Recently",
            "UsedMovementSkillRecently",
        ),
        ("+1 to Dexterity while in Sand Stance", "SandStance"),
        ("+1 to Dexterity while Burning", "Burning"),
    ] {
        assert!(
            tags(line).contains(&ModTag::condition(condition)),
            "line: {line}"
        );
    }
}

#[test]
fn curse_aura_efficiency_and_total_attribute_scaling_parse_completely() {
    let curse = single("10% increased Mana Reservation Efficiency of Curse Aura Skills");
    assert_eq!(curse.name, "ManaReservationEfficiency");
    assert!(!curse.keyword_flags.is_empty());
    let per_attributes =
        tags("3% increased Mana Reservation Efficiency of Skills per 250 total Attributes");
    assert!(matches!(
        per_attributes.as_slice(),
        [ModTag::PerStat(tag)] if tag.stat_list == ["Str", "Dex", "Int"]
            && tag.div == Some(250.0)
    ));
}

#[test]
fn aura_effect_on_enemies_scales_debuff_effect_and_only_death_aura() {
    let mods =
        parse_complete("10% increased Effect of Non-Curse Auras from your Skills on Enemies").mods;
    let names: Vec<_> = mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["DebuffEffect", "AuraEffect"]);
}

#[test]
fn mana_and_energy_shield_on_kill_are_percent_of_the_pool() {
    for (line, name, stat, sign) in [
        ("Recover 2% of Mana on Kill", "ManaOnKill", "Mana", 1.0),
        ("Lose 3% of Mana on Kill", "ManaOnKill", "Mana", -1.0),
        (
            "Recover 2% of Energy Shield on Kill",
            "EnergyShieldOnKill",
            "EnergyShield",
            1.0,
        ),
    ] {
        let m = single(line);
        assert_eq!(m.name, name, "line: {line}");
        assert_eq!(m.value.as_number(), Some(sign), "line: {line}");
        assert!(
            matches!(m.tags.as_slice(), [ModTag::PercentStat(t)] if t.stat == stat),
            "line: {line}"
        );
    }
}

#[test]
fn evasion_on_block_recovers_energy_shield_from_evasion_rating() {
    let m = single("Recover Energy Shield equal to 3% of Evasion Rating when you Block");
    assert_eq!(m.name, "EnergyShieldOnBlock");
    assert!(matches!(
        m.tags.as_slice(),
        [ModTag::PercentStat(t)] if t.stat == "Evasion" && t.percent == Some(3.0)
    ));
}

#[test]
fn damage_type_phrases_and_hand_conditions_add_tags() {
    let line = |text: &str| assert_mod(text, "Damage", Inc, 10.0);
    let cold = line("10% increased Damage with Cold Damage");
    assert!(cold.tags.contains(&cond("ColdHasDamage")));
    let hit = line("10% increased Damage if you have hit with your main hand weapon recently");
    assert!(hit.tags.contains(&cond("HitRecentlyWithWeapon")));
    let off_hand = line("10% increased Damage while in off hand");
    assert!(off_hand.tags.contains(&ModTag::SlotNumber { num: 2 }));
    let cull = single("Hits that stun Enemies have Culling Strike");
    assert_eq!(cull.name, "Condition:maceMasteryStunCullSpecced");
}
