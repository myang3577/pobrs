//! Base items and affix pools of a ring for the crafting tests.

use pob_build::{AffixGroupOption, AffixSource, AffixTierOption, AffixType, BaseItemOption};

/// A level 1 ring base named `name`.
pub(super) fn ring_base(name: &str) -> BaseItemOption {
    BaseItemOption {
        name: name.to_owned(),
        label: name.to_owned(),
        search_text: String::new(),
        base_id: None,
        shares_name: false,
        item_type: "Ring".to_owned(),
        sub_type: None,
        req_level: 1,
        default_slot: Some("Ring 1".to_owned()),
        lines: vec!["Implicits: 0".to_owned()],
    }
}

/// A base named `name` of `item_type` with `lines`.
pub(super) fn base(name: &str, item_type: &str, lines: &[&str]) -> BaseItemOption {
    BaseItemOption {
        item_type: item_type.to_owned(),
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        ..ring_base(name)
    }
}

fn tier(id: &str, affix_name: &str, line: &str) -> AffixTierOption {
    AffixTierOption {
        id: id.to_owned(),
        affix_name: affix_name.to_owned(),
        level: 1,
        lines: vec![line.to_owned()],
        rolls: 1,
        weight: 1,
    }
}

fn group(
    affix_type: AffixType,
    source: AffixSource,
    name: &str,
    tiers: Vec<AffixTierOption>,
) -> AffixGroupOption {
    AffixGroupOption {
        group: name.to_owned(),
        families: vec![name.to_owned()],
        affix_type,
        source,
        display_label: tiers
            .first()
            .and_then(|tier| tier.lines.first())
            .cloned()
            .unwrap_or_default(),
        mod_tags: Vec::new(),
        tiers,
    }
}

/// Two tiers of maximum life prefixes, highest level first.
pub(super) fn life() -> AffixGroupOption {
    group(
        AffixType::Prefix,
        AffixSource::Explicit,
        "IncreasedLife",
        vec![
            tier("Life9", "Athlete's", "+(100-109) to maximum Life"),
            tier("Life8", "Virile", "+(70-79) to maximum Life"),
        ],
    )
}

/// Added fire damage of `PoE` 2: a tier with one roll and a tier whose two values roll
/// separately, highest level first.
pub(super) fn fire() -> AffixGroupOption {
    group(
        AffixType::Prefix,
        AffixSource::Explicit,
        "FireDamage",
        vec![
            AffixTierOption {
                rolls: 2,
                ..tier(
                    "Fire2",
                    "Heated",
                    "Adds (3-5) to (6-9) Fire damage to Attacks",
                )
            },
            tier("Fire1", "Hot", "Adds (1-2) to 3 Fire damage to Attacks"),
        ],
    )
}

/// One tier of an armor prefix.
pub(super) fn armor() -> AffixGroupOption {
    group(
        AffixType::Prefix,
        AffixSource::Explicit,
        "Armour",
        vec![tier("Armour1", "Plated", "+(130-160) to Armour")],
    )
}

/// The crafting bench life prefix.
pub(super) fn bench_life() -> AffixGroupOption {
    group(
        AffixType::Prefix,
        AffixSource::Master,
        "IncreasedLife",
        vec![tier("MasterLife", "Upgraded", "+(45-55) to maximum Life")],
    )
}

/// One tier of a Bloodmarked suffix.
pub(super) fn bloodmarked_blind() -> AffixGroupOption {
    group(
        AffixType::Suffix,
        AffixSource::Bloodmarked,
        "BlindOnWarcry",
        vec![tier("Blind1", "of Blood", "Warcries inflict Blind")],
    )
}

/// One tier of a strength suffix.
pub(super) fn strength() -> AffixGroupOption {
    group(
        AffixType::Suffix,
        AffixSource::Explicit,
        "Strength",
        vec![tier("Strength2", "of the Wrestler", "+(13-17) to Strength")],
    )
}
