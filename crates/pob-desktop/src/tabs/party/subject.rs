//! What each Party box holds: its icon, its color, and one sentence for the player.

use gpui::{Hsla, rgb};
use pob_core::build_xml::PartyBox;
use rubigo::IconName;

/// The icon, the color, and the sentence of a box.
pub(super) struct Subject {
    pub icon: IconName,
    pub color: Hsla,
    pub sentence: &'static str,
}

/// The subject of `name`.
pub(super) fn subject(name: PartyBox) -> Subject {
    let (icon, color, sentence) = match name {
        PartyBox::PartyMemberStats => (
            IconName::Activity,
            0x9f_b4_cf,
            "The stats of the party member that links and shared effects use, such as life.",
        ),
        PartyBox::Aura => (
            IconName::Wind,
            0x69_cf_8f,
            "Buffs around the party member. They count for your build while you stand near them.",
        ),
        PartyBox::Curse => (
            IconName::Skull,
            0xe5_7b_bd,
            "Curses and marks that the party member puts on enemies.",
        ),
        PartyBox::Warcry => (
            IconName::Megaphone,
            0xf2_c1_4e,
            "Buffs that you get when the party member uses a warcry.",
        ),
        PartyBox::Link => (
            IconName::Link,
            0x5f_d0_cf,
            "Buffs of the link skills that the party member uses on you.",
        ),
        PartyBox::EnemyConditions => (
            IconName::Target,
            0xf0_a3_5e,
            "Conditions that the party member puts on enemies, such as shocked or blinded.",
        ),
        PartyBox::EnemyMods => (
            IconName::Crosshair,
            0xf2_7f_92,
            "Other changes to enemies, such as less resistance or more damage taken.",
        ),
    };
    Subject {
        icon,
        color: rgb(color).into(),
        sentence,
    }
}
