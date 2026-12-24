//! The subjects that group the options of the tab, with their titles, icons, and colors.

mod art;
mod icons;
mod pattern;
mod rules;
#[cfg(test)]
mod tests;

use gpui::{Hsla, rgb};
use rubigo::IconName;

pub(super) use art::{art_names, art_of, sprite_key};
pub(super) use icons::icon_of;
pub(super) use rules::{subject_of, tile_of_count};

/// What a group of options is about. The order is the order of the panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Subject {
    Charges,
    Calculation,
    Buffs,
    Enemy,
    Character,
    State,
    Recently,
    Skill,
    Minions,
    Map,
    CustomModifiers,
}

impl Subject {
    #[cfg(test)]
    pub(super) const ALL: [Self; 11] = [
        Self::Charges,
        Self::Calculation,
        Self::Buffs,
        Self::Enemy,
        Self::Character,
        Self::State,
        Self::Recently,
        Self::Skill,
        Self::Minions,
        Self::Map,
        Self::CustomModifiers,
    ];

    /// The title of the panel. A tile completes some of them: "The enemy is" and "Chilled".
    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Charges => "Charges",
            Self::Calculation => "Enemy and calculation",
            Self::Buffs => "Your buffs",
            Self::Enemy => "The enemy is",
            Self::Character => "Character",
            Self::State => "You are",
            Self::Recently => "Recently you have",
            Self::Skill => "Skill options",
            Self::Minions => "Minions and totems",
            Self::Map => "Map modifiers",
            Self::CustomModifiers => "Custom modifiers",
        }
    }

    pub(super) const fn icon(self) -> IconName {
        match self {
            Self::Charges => IconName::Sparkles,
            Self::Calculation => IconName::Crosshair,
            Self::Buffs => IconName::Wind,
            Self::Enemy => IconName::Target,
            Self::Character => IconName::Users,
            Self::State => IconName::PersonStanding,
            Self::Recently => IconName::History,
            Self::Skill => IconName::Gem,
            Self::Minions => IconName::Ghost,
            Self::Map => IconName::Map,
            Self::CustomModifiers => IconName::SquarePen,
        }
    }

    /// The color of the icons and of the tiles that are on.
    pub(super) fn color(self) -> Hsla {
        rgb(match self {
            Self::Charges => 0x7e_ae_fc,
            Self::Calculation => 0xf2_c1_4e,
            Self::Buffs => 0x69_cf_8f,
            Self::Enemy => 0xf2_80_6f,
            Self::Character | Self::Recently => 0xc7_9b_f2,
            Self::State => 0x86_e3_cf,
            Self::Skill | Self::Map => 0x5f_d0_cf,
            Self::Minions => 0xf0_a3_5e,
            Self::CustomModifiers => 0x9f_b4_cf,
        })
        .into()
    }
}
