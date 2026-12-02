//! Abyss jewel threshold tags and rage gain lines.

use pob_core::mod_db::ModTag;
use pob_core::mod_db::ModType::{Inc, More};

use crate::support::{assert_mod, single};

#[test]
fn abyss_jewel_rarity_lines_need_one_such_jewel() {
    let m = assert_mod(
        "24% increased Movement Speed while affected by a Magic Abyss Jewel",
        "MovementSpeed",
        Inc,
        24.0,
    );
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::MultiplierThreshold(tag)
            if tag.var == "MagicAbyssJewels" && tag.threshold == Some(1.0)
    )));
}

#[test]
fn per_abyss_jewel_lines_use_the_abyss_jewel_multiplier() {
    let m = single("1% increased Damage per Abyss Jewel affecting you");
    assert!(m.tags.iter().any(|t| matches!(
        t,
        ModTag::Multiplier(tag) if tag.var == "AbyssJewel"
    )));
}

#[test]
fn rage_gain_lines_allow_gaining_rage() {
    for line in [
        "Gain 1 Rage on Attack Hit",
        "Gain 1 Rage when you Kill an Enemy",
        "Gain 1 Rage on Melee Hit",
    ] {
        assert_eq!(single(line).name, "Condition:CanGainRage", "{line}");
    }
}

#[test]
fn maximum_rage_is_halved_is_a_more_modifier() {
    assert_mod("Maximum Rage is Halved", "MaximumRage", More, -50.0);
}
