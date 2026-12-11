//! Conditions that a line can turn on (`flagTypes`).

use pob_core::mod_db::Mod;

use crate::mod_parser::modifier::{flag, more};
use crate::mod_parser::scan::Entry;

#[derive(Debug, Clone, Copy)]
pub(in crate::mod_parser) enum FlagName {
    /// A flag modifier with this name.
    Flag(&'static str),
    /// Curses have no effect.
    Hexproof,
}

impl FlagName {
    pub(in crate::mod_parser) fn to_mod(self) -> Mod {
        match self {
            Self::Flag(name) => flag(name),
            Self::Hexproof => more("CurseEffectOnSelf", -100.0),
        }
    }
}

pub(in crate::mod_parser) static FLAG_NAMES: &[Entry<FlagName>] = &[
    ("phasing", FlagName::Flag("Condition:Phasing")),
    ("onslaught", FlagName::Flag("Condition:Onslaught")),
    ("rampage", FlagName::Flag("Condition:Rampage")),
    ("soul eater", FlagName::Flag("Condition:CanHaveSoulEater")),
    ("adrenaline", FlagName::Flag("Condition:Adrenaline")),
    ("elusive", FlagName::Flag("Condition:CanBeElusive")),
    ("arcane surge", FlagName::Flag("Condition:ArcaneSurge")),
    ("fortify", FlagName::Flag("Condition:Fortified")),
    ("fortified", FlagName::Flag("Condition:Fortified")),
    ("unholy might", FlagName::Flag("Condition:UnholyMight")),
    ("chaotic might", FlagName::Flag("Condition:ChaoticMight")),
    (
        "lesser brutal shrine buff",
        FlagName::Flag("Condition:LesserBrutalShrine"),
    ),
    (
        "lesser massive shrine buff",
        FlagName::Flag("Condition:LesserMassiveShrine"),
    ),
    ("tailwind", FlagName::Flag("Condition:Tailwind")),
    ("intimidated", FlagName::Flag("Condition:Intimidated")),
    ("crushed", FlagName::Flag("Condition:Crushed")),
    ("chilled", FlagName::Flag("Condition:Chilled")),
    ("blinded", FlagName::Flag("Condition:Blinded")),
    ("no life regeneration", FlagName::Flag("NoLifeRegen")),
    ("hexproof", FlagName::Hexproof),
    (
        "hindered,? with (%d+)%% reduced movement speed",
        FlagName::Flag("Condition:Hindered"),
    ),
    ("unnerved", FlagName::Flag("Condition:Unnerved")),
    ("malediction", FlagName::Flag("HasMalediction")),
    ("debilitated", FlagName::Flag("Condition:Debilitated")),
    (
        "acceleration shrine buff",
        FlagName::Flag("Condition:AccelerationShrine"),
    ),
    (
        "brutal shrine buff",
        FlagName::Flag("Condition:BrutalShrine"),
    ),
    (
        "diamond shrine buff",
        FlagName::Flag("Condition:DiamondShrine"),
    ),
    (
        "echoing shrine buff",
        FlagName::Flag("Condition:EchoingShrine"),
    ),
    ("gloom shrine buff", FlagName::Flag("Condition:GloomShrine")),
    (
        "greater freezing shrine buff",
        FlagName::Flag("Condition:GreaterFreezingShrine"),
    ),
    (
        "greater shocking shrine buff",
        FlagName::Flag("Condition:GreaterShockingShrine"),
    ),
    (
        "greater skeletal shrine buff",
        FlagName::Flag("Condition:GreaterSkeletalShrine"),
    ),
    (
        "impenetrable shrine buff",
        FlagName::Flag("Condition:ImpenetrableShrine"),
    ),
    (
        "massive shrine buff",
        FlagName::Flag("Condition:MassiveShrine"),
    ),
    (
        "replenishing shrine buff",
        FlagName::Flag("Condition:ReplenishingShrine"),
    ),
    (
        "resistance shrine buff",
        FlagName::Flag("Condition:ResistanceShrine"),
    ),
    (
        "resonating shrine buff",
        FlagName::Flag("Condition:ResonatingShrine"),
    ),
];
