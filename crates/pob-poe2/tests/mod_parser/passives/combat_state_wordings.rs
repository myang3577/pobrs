//! Parser tests for the combat states of the passive tree: Readied, Opening Blows, Stealth, Ready
//! Stance, and Buried Blades.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModDB, ModStore, ModTag, ModType, ModValue};

use crate::{parse_ok, single};

/// Sum of the `INC` modifiers `name` of `lines` with the multiplier `BuriedBladesInPresence`.
fn sum_with_blades(lines: &[&str], name: &str, blades: f64) -> f64 {
    let mut db = ModDB::new();
    for line in lines {
        db.add_list(&parse_ok(line));
    }
    db.state.set_multiplier("BuriedBladesInPresence", blades);
    db.sum(ModType::Inc, &[name], &EvalConfig::default())
}

#[test]
fn readied_skills_have_the_readied_condition() {
    for line in [
        "Skills used while Readied have 50% increased Critical Damage Bonus",
        "Skills used while Readied have 10% increased Area of Effect",
        "Skills used while Readied Gain 5% of Damage as Extra Physical Damage",
        "25% reduced Movement Speed Penalty while Readied",
    ] {
        assert_eq!(single(line).tags, [ModTag::condition("Readied")], "{line}");
    }
    let leech = parse_ok("Skills used while Readied have 30% increased amount Leeched");
    let names: Vec<&str> = leech.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "LifeLeechAmount",
            "ManaLeechAmount",
            "EnergyShieldLeechAmount"
        ]
    );
    let bleeding = single("Skills used while Readied have 40% increased Bleeding Magnitude");
    assert_eq!(bleeding.name, "AilmentMagnitude");
    assert_eq!(bleeding.keyword_flags, KeywordFlags::BLEED);
    let penalty = single("25% reduced Movement Speed Penalty while Readied");
    assert_eq!(
        (penalty.name.as_str(), penalty.value),
        ("MovementSpeedPenalty", ModValue::Number(-25.0))
    );
}

#[test]
fn opening_blows_apply_to_hits() {
    let damage = single("Opening Blows deal 60% increased Damage");
    assert_eq!(damage.keyword_flags, KeywordFlags::HIT);
    assert_eq!(damage.tags, [ModTag::condition("OpeningBlow")]);
    let crit = single("Opening Blows have 45% increased Critical Damage Bonus");
    assert_eq!(crit.name, "CritMultiplier");
    let life = single("Gain 10 Life on dealing an Opening Blow");
    assert_eq!(
        (life.name.as_str(), life.value),
        ("LifeOnHit", ModValue::Number(10.0))
    );
    assert_eq!(life.tags, [ModTag::condition("OpeningBlow")]);
}

#[test]
fn stealth_and_ready_stance_have_their_conditions() {
    for (line, condition) in [
        ("8% increased Movement Speed while in Stealth", "InStealth"),
        (
            "40% increased Mana Regeneration rate while in Stealth",
            "InStealth",
        ),
        (
            "30% increased Evasion Rating if Stealth has broken Recently",
            "StealthBrokenRecently",
        ),
        (
            "15% increased Damage if you have used a skill from Ready Stance Recently",
            "UsedSkillFromReadyStanceRecently",
        ),
    ] {
        assert_eq!(single(line).tags, [ModTag::condition(condition)], "{line}");
    }
}

#[test]
fn buried_blades_in_presence_set_thresholds_and_scale() {
    let lines = [
        "12% increased Damage while a Buried Blade is in your Presence",
        "35% increased Damage while at least 5 Buried Blades are in your Presence",
        "35% increased Lightning Damage while at least 5 Buried Blades are in your Presence",
        "2% increased Rage effect per Buried Blade in your Presence",
    ];
    let sums = |blades: f64| {
        ["Damage", "LightningDamage", "RageEffect"]
            .map(|name| sum_with_blades(&lines, name, blades))
    };
    assert_eq!(sums(0.0), [0.0, 0.0, 0.0]);
    assert_eq!(sums(1.0), [12.0, 0.0, 2.0]);
    assert_eq!(sums(5.0), [47.0, 35.0, 10.0]);
}
