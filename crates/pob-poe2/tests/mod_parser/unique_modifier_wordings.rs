//! Parser tests for wordings of unique items, keystones, and granted skills.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModType, ModValue};
use pob_core::mod_parser::tags::percent_stat;
use pob_poe2::mod_parser::keystone_mods;

use crate::{assert_names, parse_ok, single};

#[test]
fn attack_damage_equal_to_maximum_life_takes_any_damage_type() {
    for kind in ["Physical", "Chaos"] {
        let mods = parse_ok(&format!(
            "Attacks have added {kind} damage equal to 3% of maximum Life"
        ));
        let names: Vec<_> = mods.iter().map(|m| m.name.clone()).collect();
        assert_eq!(names, [format!("{kind}Min"), format!("{kind}Max")]);
        for modifier in &mods {
            assert!(
                matches!(&modifier.tags[0], ModTag::PercentStat(tag) if tag.stat == "Life"
                && tag.percent == Some(3.0))
            );
            assert!(matches!(
                &modifier.tags[1],
                ModTag::SkillType { neg: false, .. }
            ));
        }
    }
}

#[test]
fn life_recharge_keeps_energy_shield_recharge_unless_it_is_replaced() {
    assert_names("Life Recharges", &["EnergyShieldRechargeAppliesToLife"]);
    assert_names(
        "Life Recharges instead of Energy Shield",
        &[
            "EnergyShieldRechargeAppliesToLife",
            "NoEnergyShieldRecharge",
        ],
    );
}

#[test]
fn flask_effect_wordings_need_a_flask_effect() {
    let rage = single("No Inherent loss of Rage during effect");
    assert_eq!(rage.name, "InherentRageLossIsPrevented");
    assert_eq!(rage.tags, [ModTag::condition("UsingFlask")]);

    let cost = single(
        "Skills from Corrupted Gems have 30% increased Cost Efficiency during any Flask Effect",
    );
    assert_eq!(
        (cost.name.as_str(), cost.mod_type),
        ("CostEfficiency", ModType::Inc)
    );
    assert_eq!(cost.value, ModValue::Number(30.0));
    assert_eq!(
        cost.tags,
        [
            ModTag::condition("GemCorrupted"),
            ModTag::condition("UsingFlask")
        ]
    );
}

#[test]
fn per_item_with_a_resistance_modifier_is_a_multiplier() {
    let modifier =
        single("+4% to Chaos Resistance per Equipped Item with a Fire Resistance Modifier");
    assert_eq!(modifier.name, "ChaosResist");
    assert_eq!(modifier.tags, [ModTag::multiplier("FireResistModItem")]);
}

#[test]
fn trarthan_ingenuity_is_a_keystone_that_lets_grenades_use_martial_weapons() {
    let mods = parse_ok("Trarthan Ingenuity");
    assert_eq!(mods, keystone_mods("Trarthan Ingenuity"));
    assert_eq!(
        (mods[0].name.as_str(), &mods[0].value),
        ("Keystone", &ModValue::Text("Trarthan Ingenuity".to_owned()))
    );
    let grenades = single("You can use Grenade Skills with any Main Hand Martial Weapon");
    assert_eq!(
        (grenades.name.as_str(), grenades.mod_type),
        ("GrenadesUseMainHandMartialWeapon", ModType::Flag)
    );
}

#[test]
fn less_wand_bonuses_are_a_more_modifier() {
    let less = single("50% less bonuses gained from Equipped Wand");
    assert_eq!(
        (less.name.as_str(), less.mod_type, less.value),
        (
            "EffectOfBonusesFromWand",
            ModType::More,
            ModValue::Number(-50.0)
        )
    );
}

#[test]
fn thorns_of_life_has_a_minimum_and_a_maximum_percent() {
    let thorns = |line: &str, (min, max): (f64, f64), extra: &[ModTag]| {
        let mods = parse_ok(line);
        let found: Vec<_> = mods
            .iter()
            .map(|m| (m.name.as_str(), m.flags, m.value.clone()))
            .collect();
        assert_eq!(
            found,
            [
                ("PhysicalMin", ModFlags::THORNS, ModValue::Number(1.0)),
                ("PhysicalMax", ModFlags::THORNS, ModValue::Number(1.0)),
            ],
            "{line}"
        );
        for (m, percent) in mods.iter().zip([min, max]) {
            let mut tags = extra.to_vec();
            tags.push(percent_stat("Life", percent));
            assert_eq!(m.tags, tags, "{line}");
        }
    };
    let range = "Gain Physical Thorns damage equal to 8% - 12% of maximum Life";
    thorns(range, (8.0, 12.0), &[]);
    let shapeshifted = format!("{range} while Shapeshifted");
    thorns(
        &shapeshifted,
        (8.0, 12.0),
        &[ModTag::condition("Shapeshifted")],
    );
}

#[test]
fn a_granted_skill_names_its_skill_and_level() {
    let skill = |line: &str| {
        let m = single(line);
        assert_eq!((m.name.as_str(), m.mod_type), ("ExtraSkill", ModType::List));
        let ModValue::ListEntry(fields) = m.value else {
            return (String::new(), 0.0);
        };
        let name = match fields.get("skillName") {
            Some(ModValue::Text(name)) => name.clone(),
            _ => String::new(),
        };
        let level = fields.get("level").and_then(ModValue::as_number);
        (name, level.unwrap_or_default())
    };
    assert_eq!(
        skill("Grants Skill: Align Fate"),
        ("align fate".to_owned(), 1.0)
    );
    assert_eq!(
        skill("Grants Skill: Level 12 Raise Zombie Skill"),
        ("raise zombie".to_owned(), 12.0)
    );
}

#[test]
fn enemies_you_verb_wordings_use_condition_verbs() {
    let parse_enemy = |line: &str| {
        let m = single(line);
        assert_eq!(m.name, "EnemyModifier", "{line}");
        m
    };
    let cursed_res = parse_enemy("Enemies you Curse have -5% to Chaos Resistance");
    assert!(format!("{:?}", cursed_res.value).contains("Cursed"));
    let marked_acc = parse_enemy("Enemies you Mark have 20% reduced Accuracy Rating");
    assert!(format!("{:?}", marked_acc.value).contains("Marked"));
    let electrocuted = parse_enemy("Enemies you Electrocute have 20% increased Damage taken");
    assert!(format!("{:?}", electrocuted.value).contains("Electrocuted"));
    let no_recharge = parse_enemy("Enemies you Curse cannot Recharge Energy Shield");
    assert_eq!(no_recharge.tags, [ModTag::condition("Cursed")]);
}

#[test]
fn banner_totem_shield_and_item_wording_variants_parse() {
    let banner =
        single("Banners also grant +10% to all Elemental Resistances for affected targets");
    assert_eq!(banner.name, "ExtraAuraEffect");
    assert!(banner.tags.contains(&ModTag::condition("BannerPlanted")));
    assert!(
        banner
            .tags
            .iter()
            .any(|t| matches!(t, ModTag::SkillType { neg: false, .. }))
    );

    let emergent = single("Banners also grant +50 to Armour to affected targets");
    assert_eq!(emergent.name, "ExtraAuraEffect");

    let totem_cost = single("20% increased Cost Efficiency of Skills used by Totems");
    assert_eq!(totem_cost.name, "CostEfficiency");
    assert!(totem_cost.keyword_flags.contains(KeywordFlags::TOTEM));

    let bleed = single("Unaffected by Bleeding");
    assert_eq!(
        (bleed.name.as_str(), bleed.mod_type, bleed.value),
        ("SelfBleedEffect", ModType::More, ModValue::Number(-100.0))
    );

    assert_eq!(single("+1 to Trap Limit").name, "ActiveTrapLimit");
    assert_eq!(
        single("+2% to Maximum Elemental Resistances").name,
        "ElementalResistMax"
    );
    assert_eq!(
        single("20% increased Damage with Shield Skills").name,
        "Damage"
    );
    assert_eq!(
        single("15% increased Cost Efficiency of Channelling Skills").name,
        "CostEfficiency"
    );
    assert_eq!(
        single("20% Global Chance to Blind Enemies on Hit").name,
        "BlindChance"
    );
    assert_eq!(
        single("Minions revive 25% slower").value,
        ModValue::Number(-25.0)
    );
    assert_eq!(
        single("Attacks fire 2 additional Projectiles").value,
        ModValue::Number(2.0)
    );
    assert_eq!(
        single("20% reduced Reservation Efficiency of Skills which create Undead Minions").value,
        ModValue::Number(-20.0)
    );
    assert_eq!(
        single("Life Recovery from Flasks is instant").name,
        "LifeFlaskInstantRecovery"
    );
    assert_eq!(
        single("Equipment has no Attribute Requirements").name,
        "GlobalItemAttributeRequirements"
    );
    assert_eq!(single("Has 2 Augment Sockets").name, "SocketCount");
    assert_eq!(single("Has no Spirit").name, "NoSpirit");
    assert!(
        single("15% increased Area of Effect of Totem Skills")
            .keyword_flags
            .contains(KeywordFlags::TOTEM)
    );
    assert!(
        single("20% increased Area of Effect of Curses")
            .keyword_flags
            .contains(KeywordFlags::CURSE)
    );
}

#[test]
fn bloodmarked_and_new_keystone_wordings_parse() {
    for ks in [
        "Arcane Archery",
        "Embrace the Night",
        "Emergency Aid",
        "Indomitable Will",
        "Withering Disintegration",
    ] {
        assert_eq!(parse_ok(ks), keystone_mods(ks), "{ks}");
    }

    let opening = single("Opening Blows Leech 5% of Physical Attack Damage as Life");
    assert_eq!(opening.name, "PhysicalDamageLifeLeech");
    assert_eq!(opening.tags, [ModTag::condition("OpeningBlow")]);

    let poison = single("Always Poison on Hit with Attacks");
    assert_eq!(poison.name, "PoisonChance");
    assert!(poison.keyword_flags.contains(KeywordFlags::ATTACK));

    let phys_bleed = single("Physical Spell Hits inflict Bleeding");
    assert_eq!(phys_bleed.name, "BleedChance");
    assert_eq!(phys_bleed.flags, ModFlags::SPELL | ModFlags::HIT);

    let strike_cull = single("Critical Strikes have Culling Strike");
    assert_eq!(strike_cull.name, "CritCanCull");
}

#[test]
fn one_zero_unique_offense_wordings_parse() {
    assert_names(
        "Chaos Incarnate",
        &[
            "NonChaosDamageConvertToChaos",
            "ChaosCanIgnite",
            "IgniteToChaos",
            "SkillData",
        ],
    );
    let inevitable = single("Inevitable Attack Critical Hits");
    assert_eq!(inevitable.name, "InevitableCriticalHits");
    assert_eq!(inevitable.flags, ModFlags::ATTACK);

    let pen =
        single("Hits with this Weapon Penetrate Infinite Fire Resistance of Ignited Monsters");
    assert_eq!(pen.name, "FirePenetration");
    assert_eq!(pen.value, ModValue::Number(f64::INFINITY));

    assert_eq!(
        single("Hits with this Weapon always Ignite Targets that are on Full Life").name,
        "EnemyIgniteChance"
    );
    assert_eq!(
        single("Spells have +0.5 seconds to Total Cast Time").name,
        "TotalCastTime"
    );
    assert_eq!(
        single("Gain 10% of Physical Damage as Extra Fire Damage per Ruby Socketed").name,
        "PhysicalDamageGainAsFire"
    );
    assert_names(
        "Gain 5% of Physical Damage as each Damage Types per Ruby Socketed",
        &[
            "PhysicalDamageGainAsPhysical",
            "PhysicalDamageGainAsLightning",
            "PhysicalDamageGainAsCold",
            "PhysicalDamageGainAsFire",
            "PhysicalDamageGainAsChaos",
        ],
    );
    assert_eq!(
        single("Ignites you inflict on Blinded Targets deal Damage 25% faster").name,
        "IgniteFaster"
    );
    assert_eq!(
        single("10% increased Damage per Sacrificial Flame").tags,
        [ModTag::multiplier("SacrificialFlame")]
    );
    assert_eq!(
        single("5% increased Damage per 10% chance to Deflect that Hit").name,
        "Damage"
    );
    assert_eq!(
        single("+10 Life gained per Enemy killed").name,
        "LifeOnKill"
    );
    assert_eq!(
        single("20% increased Damage against Targets in your Presence").tags,
        [ModTag::condition("EnemyInPresence")]
    );
    let melee_fire = parse_ok("Adds 5 to 10 Fire Damage to Melee Attacks");
    assert_eq!(melee_fire.len(), 2);
    assert!(melee_fire.iter().all(|m| m.flags == ModFlags::MELEE));
    assert_eq!(
        single("20% more Damage for 8 seconds when you are Hit by an Enemy when on Low Life").tags,
        [
            ModTag::condition("LowLife"),
            ModTag::condition("BeenHitRecently")
        ]
    );
}

#[test]
fn one_zero_unique_defense_and_charm_wordings_parse() {
    assert_eq!(
        single("20% of Evasion Rating also grants Chaos Damage Reduction").name,
        "EvasionAppliesToChaosDamageTaken"
    );
    assert_eq!(single("You count as on Low Life").name, "Condition:LowLife");
    assert_eq!(
        single("Chaos Resistance of Enemies in your Presence is 0").name,
        "EnemyModifier"
    );
    assert_eq!(
        single("You have no Lightning Resistance").value,
        ModValue::Number(0.0)
    );
    assert_names(
        "Gain 1 Leviathan Scale every 4 seconds",
        &["Armour", "ArmourAppliesToLightningDamageTaken"],
    );
    assert_eq!(
        parse_ok("Gain 3 Leviathan Scales for each Endurance Charge you consume"),
        []
    );
    assert_names(
        "Targets Blinded by you cannot inflict Damaging Ailments",
        &["IgniteImmune", "BleedImmune", "PoisonImmune"],
    );
    assert_eq!(
        single("Gain 1 Dark Whisper every second there is a Cursed Enemy in your Presence").name,
        "Condition:CanGainDarkWhispers"
    );
    assert_eq!(
        single("Targets you Fully Armour Break count as on Full Life").name,
        "EnemyModifier"
    );
    assert_eq!(single("Charms cannot be used").name, "CannotUseCharms");
    assert_eq!(
        single("Grants Wildwood Empowerment bonuses based on your Charms").name,
        "WildwoodEmpowermentsFromCharms"
    );
}

#[test]
fn passives_and_runes_of_patch_1_0_1_parse() {
    let regen = single("Regenerate Mana equal to 0.5% of maximum Life per second");
    assert_eq!(regen.name, "ManaRegen");
    assert_eq!(regen.tags, [percent_stat("Life", 0.5)]);

    let cost = single("Non-Channelling Spells cost an additional 2% of your maximum Mana");
    assert_eq!(cost.name, "ManaCostBase");
    assert_eq!(cost.keyword_flags, KeywordFlags::SPELL);

    let traps = single("Skills which Throw Traps have +1 Cooldown use");
    assert_eq!(traps.name, "AdditionalCooldownUses");
    assert_eq!(traps.keyword_flags, KeywordFlags::TRAP);
    let cooldowns = single("Non-Instant Skills with Cooldowns have +1 Cooldown use");
    assert_eq!(cooldowns.name, "AdditionalCooldownUses");
    assert_eq!(cooldowns.tags.len(), 2);

    let maximum = parse_ok(
        "+2% to Maximum Resistances of each Elemental Damage Type you have been Hit with Recently",
    );
    for (modifier, element) in maximum.iter().zip(["Fire", "Cold", "Lightning"]) {
        assert_eq!(modifier.name, format!("{element}ResistMax"));
        let condition = format!("HitBy{element}DamageRecently");
        assert_eq!(modifier.tags, [ModTag::condition(&condition)]);
    }
    assert_eq!(maximum.len(), 3);

    let chain = single("Projectiles have 45% additional chance to Chain");
    assert_eq!(
        (chain.name.as_str(), chain.value),
        ("ChainChance", ModValue::Number(45.0))
    );
    assert_names(
        "Hulking Form",
        &["Life", "DamageGainAsPhysical", "AreaOfEffect"],
    );

    assert_names(
        "Minions Leech 8% of Physical Attack Damage as Life",
        &["MinionModifier"],
    );
}
