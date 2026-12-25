//! Parser tests for charges consumed and flasks used in the past seconds, and martial weapons.

use pob_core::mod_db::{ModTag, ModValue};
use pob_core::mod_parser::tags::percent_stat;

use crate::single;

#[test]
fn consumed_charges_in_the_past_seconds_count_once() {
    for (line, charge) in [
        (
            "20% increased Armour if you've consumed an Endurance Charge in the past 8 seconds",
            "RemovableEnduranceCharge",
        ),
        (
            "Gain 15% of Damage as Extra Fire Damage if you've consumed an Endurance Charge in the past 8 seconds",
            "RemovableEnduranceCharge",
        ),
        (
            "15% increased Damage if you have consumed a Frenzy Charge in the past 4 seconds",
            "RemovableFrenzyCharge",
        ),
    ] {
        assert!(
            matches!(
                single(line).tags.as_slice(),
                [ModTag::Multiplier(m)] if m.var == charge && m.limit == Some(1.0)
            ),
            "{line}"
        );
    }
}

#[test]
fn flasks_used_in_the_past_seconds_count_as_active() {
    let cases: [(&str, &[&str]); 5] = [
        (
            "30% increased Spell Damage if you've used a Mana Flask in the past 8 seconds",
            &["UsingManaFlask", "UsedManaFlaskInPast8Sec"],
        ),
        (
            "20% of Damage is taken from Mana before Life if you've used a Mana Flask in the past 8 seconds",
            &["UsingManaFlask", "UsedManaFlaskInPast8Sec"],
        ),
        (
            "10% increased Attack Speed if you've used a Flask in the past 8 seconds",
            &["UsingFlask", "UsedManaFlaskInPast8Sec"],
        ),
        (
            "20% increased Damage if you've used a Life Flask in the past 10 seconds",
            &["UsingLifeFlask"],
        ),
        (
            "30% increased Spell Damage while wielding a Martial Weapon",
            &["UsingMartialWeapon"],
        ),
    ];
    for (line, conditions) in cases {
        let expected = match conditions {
            [condition] => ModTag::condition(condition),
            _ => ModTag::ConditionList {
                var_list: conditions.iter().map(|&var| var.to_owned()).collect(),
                neg: false,
            },
        };
        assert_eq!(single(line).tags, [expected], "{line}");
    }
    let kill = single(
        "Recover 3% of maximum Life on Kill if you've used a Life Flask in the past 8 seconds",
    );
    assert_eq!(
        (kill.name.as_str(), kill.value),
        ("LifeOnKill", ModValue::Number(1.0))
    );
    assert_eq!(
        kill.tags,
        [
            percent_stat("Life", 3.0),
            ModTag::condition("UsingLifeFlask")
        ]
    );
}
