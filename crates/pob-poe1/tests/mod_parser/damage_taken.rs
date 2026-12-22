//! Damage taken, resistance, ailment, and mine modifiers, plus skill-specific aura modifiers.

use pob_core::mod_db::ModType::{Base, Flag, Inc, List, More};
use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModTag, ModValue, MultiplierTag, SkillNameTag,
};

use crate::support::{assert_mod, parse_complete};

#[test]
fn armor_also_applies_to_lightning_damage_taken() {
    assert_mod(
        "Armour also applies to Lightning Damage taken from Hits",
        "ArmourAppliesToLightningDamageTaken",
        Base,
        100.0,
    );
}

#[test]
fn lightning_resistance_does_not_affect_lightning_damage_taken() {
    let result = parse_complete("Lightning Resistance does not affect Lightning Damage taken");
    let names: Vec<_> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["SelfIgnoreLightningResistance"]);
}

#[test]
fn cannot_penetrate_resistance_sets_flags_for_the_named_damage_types() {
    use crate::support::{names, single};

    assert_eq!(
        names("Elemental Resistances cannot be Penetrated"),
        [
            "EnemyCannotPenFireResistance",
            "EnemyCannotPenColdResistance",
            "EnemyCannotPenLightningResistance"
        ]
    );
    let chaos = single("Chaos Resistance cannot be Penetrated");
    assert_eq!(chaos.name, "EnemyCannotPenChaosResistance");
    assert_eq!(chaos.mod_type, Flag);
}

#[test]
fn nearby_enemies_have_wraps_the_modifier_for_the_enemy() {
    let result = parse_complete("Nearby Enemies have 18% increased Effect of Curses on them");
    assert_eq!(result.mods.len(), 1);
    assert_eq!(result.mods[0].name, "EnemyModifier");
    assert_eq!(result.mods[0].mod_type, List);
}

fn parse_enemy_mod(line: &str, tags: &[ModTag]) -> Result<Mod, Box<dyn std::error::Error>> {
    let result = parse_complete(line);
    let [outer] = result.mods.as_slice() else {
        return Err(format!("expected one enemy modifier for {line}").into());
    };
    assert_eq!(
        (outer.name.as_str(), outer.mod_type),
        ("EnemyModifier", List)
    );
    assert_eq!(outer.tags, tags);
    let ModValue::ListEntry(entry) = &outer.value else {
        return Err("expected an enemy modifier entry".into());
    };
    let Some(ModValue::Text(inner)) = entry.get("mod") else {
        return Err("expected a wrapped modifier".into());
    };
    Ok(serde_json::from_str(inner)?)
}

fn parse_single_enemy_mod(line: &str) -> Result<Mod, Box<dyn std::error::Error>> {
    parse_enemy_mod(line, &[])
}

#[test]
fn consecrated_ground_enemy_modifiers() -> Result<(), Box<dyn std::error::Error>> {
    let ground = "Consecrated Ground you create applies 15% increased Damage taken to Enemies";
    let flask =
        "Consecrated Ground created during Effect applies 10% increased Damage taken to Enemies";
    for (line, inner) in [
        (ground, parse_single_enemy_mod(ground)?),
        (
            flask,
            parse_enemy_mod(flask, &[ModTag::condition("UsingFlask")])?,
        ),
    ] {
        assert_eq!(inner.name, "DamageTakenConsecratedGround", "{line}");
        assert_eq!(inner.mod_type, Inc);
        assert_eq!(inner.tags, [ModTag::condition("OnConsecratedGround")]);
        assert_eq!(
            inner.value.as_number(),
            Some(if line == ground { 15.0 } else { 10.0 })
        );
    }
    assert_mod(
        "25% increased Effect of Consecrated Ground you create",
        "ConsecratedGroundEffect",
        Inc,
        25.0,
    );
    Ok(())
}

#[test]
fn inevitable_judgement_splits_critical_and_non_critical_resistance_modifiers() {
    let ignore =
        crate::support::single("Critical Strikes ignore Enemy Monster Elemental Resistances");
    assert_eq!(ignore.name, "IgnoreElementalResistances");
    assert_eq!(ignore.mod_type, Flag);
    assert_eq!(ignore.tags, [ModTag::condition("CriticalStrike")]);
    let penetration = assert_mod(
        "Non-Critical Strikes penetrate 10% of Enemy Elemental Resistances",
        "ElementalPenetration",
        Base,
        10.0,
    );
    assert_eq!(penetration.tags, [ModTag::not_condition("CriticalStrike")]);
}

#[test]
fn hits_treat_cold_resistance_as_higher() {
    let m = assert_mod(
        "Your Hits treat Cold Resistance as 10% higher than actual value",
        "ColdPenetration",
        Base,
        -10.0,
    );
    assert_eq!(m.keyword_flags, KeywordFlags::HIT);
}

#[test]
fn the_taming_checks_each_enemy_ailment() {
    let mods = parse_complete("40% increased Elemental Damage with Hits and Ailments for each type of Elemental Ailment on Enemy").mods;
    let ailments = [
        "Frozen", "Chilled", "Ignited", "Shocked", "Scorched", "Brittle", "Sapped",
    ];
    assert_eq!(mods.len(), ailments.len());
    for (modifier, ailment) in mods.into_iter().zip(ailments) {
        assert_eq!(modifier.name, "ElementalDamage");
        assert_eq!(modifier.mod_type, Inc);
        assert_eq!(modifier.value.as_number(), Some(40.0));
        assert_eq!(
            modifier.keyword_flags,
            KeywordFlags::HIT | KeywordFlags::AILMENT
        );
        assert_eq!(
            modifier.tags,
            [ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some(ailment.to_owned()),
                neg: false,
            }]
        );
    }
}

#[test]
fn ailment_gates_enemy_physical_damage_conversion() -> Result<(), Box<dyn std::error::Error>> {
    for (condition, kind, amount) in [("Ignited", "Fire", 40.0), ("Shocked", "Lightning", 30.0)] {
        let inner = parse_single_enemy_mod(&format!(
            "Enemies {condition} by you have {amount}% of Physical Damage they deal Converted to {kind}"
        ))?;
        assert_eq!(inner.name, format!("PhysicalDamageConvertTo{kind}"));
        assert_eq!(inner.mod_type, Base);
        assert_eq!(inner.value.as_number(), Some(amount));
        // The enemy evaluates its own condition, so skill-applied ailments also count.
        assert_eq!(inner.tags, [ModTag::condition(condition)]);
    }
    Ok(())
}

#[test]
fn unaffected_by_ailment_lines_remove_the_effect_on_the_player() {
    assert_mod("Unaffected by Ignite", "SelfIgniteEffect", More, -100.0);
    assert_mod("Unaffected by Shock", "SelfShockEffect", More, -100.0);
    let both = parse_complete(
        "Unaffected by Ignite or Shock if Maximum Life and Maximum Mana are within 500",
    );
    assert_eq!(both.mods.len(), 2);
}

#[test]
fn two_damage_types_from_hits_taken_as_a_third() {
    let result = crate::support::parse_mod(
        "100% of Cold and Lightning Damage from Hits taken as Fire Damage",
    );
    assert!(result.is_complete());
    let names: Vec<_> = result.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "ColdDamageFromHitsTakenAsFire",
            "LightningDamageFromHitsTakenAsFire"
        ]
    );
    assert!(
        result
            .mods
            .iter()
            .all(|m| m.value.as_number() == Some(100.0))
    );
}

#[test]
fn certain_non_damaging_ailment_lines() {
    let block = assert_mod(
        "Scorch Enemies in Close Range when you Block",
        "EnemyScorchChance",
        Base,
        100.0,
    );
    assert_eq!(block.tags, [] as [ModTag; 0]);
    for (line, name, aura) in [
        (
            "Always Scorch while affected by Anger",
            "EnemyScorchChance",
            "AffectedByAnger",
        ),
        (
            "Always inflict Brittle while affected by Hatred",
            "EnemyBrittleChance",
            "AffectedByHatred",
        ),
        (
            "Always Sap while affected by Wrath",
            "EnemySapChance",
            "AffectedByWrath",
        ),
    ] {
        let m = assert_mod(line, name, Base, 100.0);
        assert_eq!(m.tags, [ModTag::condition(aura)]);
    }
}

#[test]
fn maximum_effect_of_shock_adds_to_the_shock_limit() {
    assert_mod("+40% to Maximum Effect of Shock", "ShockMax", Base, 40.0);
}

#[test]
fn mines_detonated_recently_multiplier_with_total_limit() {
    for (line, name, mod_type, value, limit) in [
        (
            "10% increased Critical Strike Chance for each Mine Detonated Recently, up to 100%",
            "CritChance",
            Inc,
            10.0,
            100.0,
        ),
        (
            "+4% to Critical Strike Multiplier for each Mine Detonated Recently, up to 40%",
            "CritMultiplier",
            Base,
            4.0,
            40.0,
        ),
        (
            "10% increased Damage for each of your Mines Detonated Recently, up to 50%",
            "Damage",
            Inc,
            10.0,
            50.0,
        ),
        (
            "Regenerate 2% of Life per second for each Mine Detonated Recently, up to 10% per second",
            "LifeRegenPercent",
            Base,
            2.0,
            10.0,
        ),
    ] {
        let m = assert_mod(line, name, mod_type, value);
        assert_eq!(
            m.tags,
            [ModTag::Multiplier(MultiplierTag {
                var: "MineDetonatedRecently".to_owned(),
                limit: Some(limit),
                limit_total: true,
                ..MultiplierTag::default()
            })],
            "{line}"
        );
    }
}

fn skill(name: &str) -> ModTag {
    ModTag::SkillName(SkillNameTag {
        skill_names: vec![name.to_owned()],
        include_transfigured: true,
        ..SkillNameTag::default()
    })
}

#[test]
fn skill_specific_mana_reservation_efficiency() {
    let inc = assert_mod(
        "Hatred has 32% increased Mana Reservation Efficiency",
        "ManaReservationEfficiency",
        Inc,
        32.0,
    );
    assert_eq!(inc.tags, [skill("Hatred")]);

    let red = assert_mod(
        "Herald of Agony has 80% reduced Mana Reservation Efficiency",
        "ManaReservationEfficiency",
        Inc,
        -80.0,
    );
    assert_eq!(red.tags, [skill("Herald of Agony")]);
}

#[test]
fn zealotry_critical_strike_elemental_penetration() {
    let m = assert_mod(
        "Critical Strikes Penetrate 10% of Enemy Elemental Resistances while affected by Zealotry",
        "ElementalPenetration",
        Base,
        10.0,
    );
    assert_eq!(
        m.tags,
        [
            ModTag::condition("CriticalStrike"),
            ModTag::condition("AffectedByZealotry"),
        ]
    );
}

#[test]
fn enemies_ignited_or_chilled_have_reduced_elemental_resistances()
-> Result<(), Box<dyn std::error::Error>> {
    let afflicted = ModTag::ActorConditionList {
        actor: "enemy".to_owned(),
        var_list: vec!["Ignited".to_owned(), "Chilled".to_owned()],
        neg: false,
    };
    let inner = parse_enemy_mod(
        "Enemies Ignited or Chilled by you have -5% to Elemental Resistances",
        &[afflicted],
    )?;
    assert_eq!(
        (inner.name.as_str(), inner.mod_type),
        ("ElementalResist", Base)
    );
    assert_eq!(inner.value.as_number(), Some(-5.0));
    assert_eq!(inner.tags, []);
    Ok(())
}

#[test]
fn each_mine_applies_damage_taken_to_nearby_enemies() -> Result<(), Box<dyn std::error::Error>> {
    for line in [
        "Each Mine applies 2% increased Damage taken to Enemies near it, up to 10%",
        "Each Mine applies 2% increased Damage taken to Enemies within 6 metres, up to 10%",
    ] {
        let inner = parse_single_enemy_mod(line)?;
        assert_eq!((inner.name.as_str(), inner.mod_type), ("DamageTaken", Inc));
        assert_eq!(inner.value.as_number(), Some(2.0));
        assert_eq!(
            inner.tags,
            [ModTag::Multiplier(MultiplierTag {
                var: "ActiveMineCount".to_owned(),
                limit: Some(5.0),
                ..MultiplierTag::default()
            })],
            "{line}"
        );
    }
    Ok(())
}

#[test]
fn weapon_double_damage_lines_carry_hand_and_chilled_tags() {
    let plain = assert_mod(
        "Attacks with this Weapon deal Double Damage",
        "DoubleDamageChance",
        Base,
        100.0,
    );
    assert_eq!(plain.flags, ModFlags::HIT);
    let attack = pob_poe1::calc::skill_type_id("Attack");
    assert_eq!(
        plain.tags,
        [
            ModTag::condition("{Hand}Attack"),
            ModTag::SkillType {
                skill_type: attack,
                neg: false,
            },
        ]
    );
    let chilled = assert_mod(
        "Attacks with this Weapon deal Double Damage to Chilled Enemies",
        "DoubleDamageChance",
        Base,
        100.0,
    );
    assert_eq!(chilled.flags, ModFlags::HIT);
    assert_eq!(
        chilled.tags,
        [
            ModTag::condition("{Hand}Attack"),
            ModTag::SkillType {
                skill_type: attack,
                neg: false,
            },
            ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some("Chilled".to_owned()),
                neg: false,
            },
        ]
    );
}

#[test]
fn melee_skills_pre_flag_and_warcry_buff_effect_parse_cleanly() {
    let aoe = assert_mod(
        "Melee Skills have 20% increased Area of Effect",
        "AreaOfEffect",
        Inc,
        20.0,
    );
    let melee = pob_poe1::calc::skill_type_id("Melee");
    assert_eq!(
        aoe.tags,
        [ModTag::SkillType {
            skill_type: melee,
            neg: false,
        }]
    );
    let dmg = assert_mod(
        "Melee Skills deal 15% increased Damage",
        "Damage",
        Inc,
        15.0,
    );
    assert_eq!(
        dmg.tags,
        [ModTag::SkillType {
            skill_type: melee,
            neg: false,
        }]
    );
    let warcry = assert_mod("30% increased Warcry Buff Effect", "BuffEffect", Inc, 30.0);
    assert_eq!(warcry.keyword_flags, KeywordFlags::WARCRY);
}

fn unwrap_enemy_mod(outer: &Mod) -> Result<Mod, Box<dyn std::error::Error>> {
    assert_eq!(
        (outer.name.as_str(), outer.mod_type),
        ("EnemyModifier", List)
    );
    let ModValue::ListEntry(entry) = &outer.value else {
        return Err("expected enemy modifier entry".into());
    };
    let Some(ModValue::Text(raw)) = entry.get("mod") else {
        return Err("expected wrapped modifier".into());
    };
    Ok(serde_json::from_str(raw)?)
}

#[test]
fn against_you_wraps_added_attack_damage_as_enemy_modifiers()
-> Result<(), Box<dyn std::error::Error>> {
    let result = parse_complete("Adds 3 to 9 Physical Damage to Attacks against you");
    assert_eq!(result.mods.len(), 2);
    for (outer, (name, value)) in result
        .mods
        .iter()
        .zip([("PhysicalMin", 3.0), ("PhysicalMax", 9.0)])
    {
        let inner = unwrap_enemy_mod(outer)?;
        assert_eq!((inner.name.as_str(), inner.mod_type), (name, Base));
        assert_eq!(inner.value.as_number(), Some(value));
        assert_eq!(inner.keyword_flags, KeywordFlags::ATTACK);
    }
    let tagged = crate::support::single("10% increased Damage per Power Charge against you");
    let inner = unwrap_enemy_mod(&tagged)?;
    assert_eq!(
        inner.tags,
        vec![ModTag::Multiplier(MultiplierTag {
            var: "PowerCharge".to_owned(),
            actor: Some("enemy".to_owned()),
            ..MultiplierTag::default()
        })]
    );
    Ok(())
}

#[test]
fn damage_can_ailment_and_enemies_within_meters_rewrite_parse() {
    let can = crate::support::single("Your Chaos Damage can Chill");
    assert_eq!((can.name.as_str(), can.mod_type), ("ChaosCanChill", Flag));
    let cannot = crate::support::single("Your Cold Damage cannot Chill");
    assert_eq!(
        (cannot.name.as_str(), cannot.mod_type),
        ("ColdCannotChill", Flag)
    );
    let elem_shock = parse_complete("Your Elemental Damage can Shock");
    let names: Vec<&str> = elem_shock.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, vec!["ColdCanShock", "FireCanShock"]);
    let wither = crate::support::single(
        "Every second, inflict Withered on Enemies within 6 metres for 15 seconds",
    );
    assert_eq!(
        (wither.name.as_str(), wither.mod_type),
        ("Condition:CanWither", Flag)
    );
}
