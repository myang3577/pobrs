//! Secondary-group totems, blind and chill overrides, and projectile speed.

use crate::common::builders::{num, weapon_base};
use crate::common::{eval_build, fire_spell, gem_slot, skill_with_stat_map};
use crate::offence::totems::totem_skill;
use crate::skills::skill_base_mods::base_mod;
use serde_json::json;

fn custom(lines: &str) -> String {
    format!(r#"<CustomModifierBlock title="T" enabled="true">{lines}</CustomModifierBlock>"#)
}

#[test]
fn totem_in_a_secondary_group_publishes_the_summoned_totems() -> Result<(), String> {
    let skills = json!([fire_spell("MainSpell", 100.0, 100.0), totem_skill(2.0)]);
    let blocks = format!(
        "{}{}",
        gem_slot("MainSpell", false),
        gem_slot("TotemSkill", true)
    );
    let cfg = r#"<Input name="TotemsSummoned" number="2"/>"#;
    let out = eval_build(&skills, &json!([]), "", &blocks, cfg)?;
    assert_eq!(num(&out, "TotemsSummoned")?, 2.0);
    // Without any totem skill, nothing is published.
    let plain = eval_build(
        &json!([fire_spell("MainSpell", 100.0, 100.0)]),
        &json!([]),
        "",
        &gem_slot("MainSpell", false),
        cfg,
    )?;
    assert_eq!(plain.number("TotemsSummoned"), None);
    Ok(())
}

#[test]
fn blind_effect_override_caps_the_enemy_blind_penalty() -> Result<(), String> {
    let evade = |blinded: bool, extra: &str| -> Result<f64, String> {
        let blind = if blinded {
            r#"<Input name="conditionEnemyBlinded" boolean="true"/>"#
        } else {
            ""
        };
        let config = format!("{blind}{extra}{}", custom("+300 to Evasion Rating"));
        let out = eval_build(
            &json!([fire_spell("MainSpell", 100.0, 100.0)]),
            &json!([]),
            "",
            &gem_slot("MainSpell", false),
            &config,
        )?;
        num(&out, "EvadeChance")
    };
    let full = evade(true, "")?;
    let half = evade(true, r#"<Input name="overrideBuffBlinded" number="50"/>"#)?;
    let none = evade(false, "")?;
    // Full Blind is -20% enemy accuracy. A 50% effect cap gives -10%, which raises evade less.
    assert!(none < half && half < full, "{none} {half} {full}");
    Ok(())
}

#[test]
fn chill_magnitude_uses_the_skill_flags_and_gem_level() -> Result<(), String> {
    let chill = |flags: u64| -> Result<f64, String> {
        let mut skill = fire_spell("MainSpell", 100.0, 100.0);
        let mut m = base_mod("EnemyChillMagnitude", "MORE", 50.0);
        m["flags"] = json!(flags);
        skill["stat_sets"][0]["base_mods"] = json!([m]);
        let cfg = r#"<Input name="conditionEnemyChilled" boolean="true"/>"#;
        let out = eval_build(
            &json!([skill]),
            &json!([]),
            "",
            &gem_slot("MainSpell", false),
            cfg,
        )?;
        num(&out, "CurrentChill")
    };
    // A mod that needs the spell flag matches the main skill configuration, not a blank one.
    assert_eq!(chill(0x2)?, 45.0);
    // An attack-only mod does not match the spell.
    assert_eq!(chill(0x1)?, 30.0);
    Ok(())
}

#[test]
fn projectile_speed_applies_to_bow_hit_damage_without_arrow_speed() -> Result<(), String> {
    let mut attack = skill_with_stat_map(
        "BowShot",
        None,
        &["Attack", "Projectile"],
        &["attack", "hit", "projectile"],
        &json!([{ "key": "min_physical", "value": 100.0 }, { "key": "max_physical", "value": 100.0 }]),
        &json!({}),
    );
    attack["stat_sets"][0]["base_mods"] = json!([]);
    let bases = json!([weapon_base("Test Bow", "Bow", 10.0, 5.0, 1.0, None)]);
    let items = r#"<Items activeItemSet="1">
        <Item id="1">Rarity: NORMAL
Test Bow
</Item>
        <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet>
    </Items>"#;
    let hit = |lines: &str| -> Result<f64, String> {
        let out = eval_build(
            &json!([attack.clone()]),
            &bases,
            items,
            &gem_slot("BowShot", false),
            &custom(lines),
        )?;
        num(&out, "MainHand.AverageHit")
    };
    let flag = "Increases and Reductions to Projectile Speed also apply to Damage with Bows";
    let plain = hit("")?;
    // Mitigation makes the hit non-linear, so compare with the same increase written as damage.
    let direct = hit("50% increased Damage")?;
    let copied = hit(&format!("50% increased Projectile Speed\n{flag}"))?;
    let keyworded = hit(&format!("100% increased Arrow Speed\n{flag}"))?;
    let without_flag = hit("50% increased Projectile Speed")?;
    assert!(direct > plain, "{plain} {direct}");
    assert!((copied - direct).abs() < 1e-9, "{copied} {direct}");
    assert!((keyworded - plain).abs() < 1e-9, "{keyworded} {plain}");
    assert!(
        (without_flag - plain).abs() < 1e-9,
        "{without_flag} {plain}"
    );
    Ok(())
}

#[test]
fn parity_wordings_parse_like_upstream() {
    use pob_poe2::mod_parser::parse_mod;

    for (line, name) in [
        (
            "Debuffs on you expire 10% faster",
            "SelfDebuffExpirationRate",
        ),
        (
            "Poisons on you expire 20% slower",
            "SelfPoisonDebuffExpirationRate",
        ),
        ("Immune to Hinder", "HinderImmune"),
        ("Immune to Maim", "MaimImmune"),
        ("Culling Strike", "CanCull"),
        ("10 Life gained when you Block", "LifeOnBlock"),
        (
            "40% increased Elemental Damage with Attack Skills during any Flask Effect",
            "ElementalDamage",
        ),
        ("Cannot Leech Mana", "CannotLeechMana"),
        ("Cannot Leech Life", "CannotLeechLife"),
        (
            "40% increased Endurance, Frenzy and Power Charge Duration",
            "PowerChargesDuration",
        ),
        (
            "35% reduced Effect of Non-Damaging Ailments on you",
            "SelfChillEffect",
        ),
        (
            "48% reduced Duration of Bleeding on You",
            "SelfBleedDuration",
        ),
        ("20% increased Minion Duration", "Duration"),
        (
            "8% additional Physical Damage Reduction",
            "PhysicalDamageReduction",
        ),
        ("115% increased Culling Strike Threshold", "CullPercent"),
        (
            "Regenerate 5.0% of maximum Runic Ward per second during Effect",
            "WardRegenPercent",
        ),
        ("No inherent loss of rage", "InherentRageLossIsPrevented"),
        (
            "Inherent Rage loss starts 1 second later",
            "InherentRageLossDelay",
        ),
        ("Inherent loss of Rage is 20% slower", "InherentRageLoss"),
        ("50% increased Surrounded Area of Effect", "SurroundedArea"),
        ("10% increased Area Damage", "Damage"),
        ("Channelling Skills deal 12% increased Damage", "Damage"),
        ("40% increased Damage with Two Handed Weapons", "Damage"),
        (
            "10% increased Cast Speed if you've Attacked Recently",
            "Speed",
        ),
        (
            "30% increased Spell Damage while you have Arcane Surge",
            "Damage",
        ),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        assert_eq!(result.mods[0].name, name, "{line}");
    }
    let poison = parse_mod("Poisons on you expire 20% slower");
    assert_eq!(poison.mods[0].value.as_number(), Some(-20.0));
    let reduced = parse_mod("20% reduced Minion Duration");
    assert_eq!(reduced.mods[0].name, "Duration");
    assert_eq!(reduced.mods[0].value.as_number(), Some(-20.0));
    let slower = parse_mod("Inherent loss of Rage is 20% slower");
    assert_eq!(slower.mods[0].value.as_number(), Some(-20.0));
}
