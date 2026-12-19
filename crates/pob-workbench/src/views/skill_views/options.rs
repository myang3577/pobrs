//! Gem Options display choices, tooltips, and sort-field mappings.

use pob_build::GemRankStat;
use pob_core::Game;
use pob_core::build_xml::{DefaultGemLevel, GemSortField, SupportGemTypes};

/// One selectable option in a Gem Options dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionChoice<T> {
    /// Typed option value.
    pub value: T,
    /// Display label.
    pub label: &'static str,
    /// Optional tooltip explanation.
    pub description: Option<&'static str>,
}

const NORMAL_MAXIMUM: OptionChoice<DefaultGemLevel> = OptionChoice {
    value: DefaultGemLevel::NormalMaximum,
    label: "Normal Maximum",
    description: Some("All gems default to their highest valid non-corrupted gem level."),
};

const CORRUPTED_MAXIMUM: OptionChoice<DefaultGemLevel> = OptionChoice {
    value: DefaultGemLevel::CorruptedMaximum,
    label: "Corrupted Maximum",
    description: Some(
        "Normal gems default to their highest valid corrupted gem level.\n\
         Awakened gems default to their highest valid non-corrupted gem level.",
    ),
};

const AWAKENED_MAXIMUM: OptionChoice<DefaultGemLevel> = OptionChoice {
    value: DefaultGemLevel::AwakenedMaximum,
    label: "Awakened Maximum",
    description: Some("All gems default to their highest valid corrupted gem level."),
};

const CHARACTER_LEVEL: OptionChoice<DefaultGemLevel> = OptionChoice {
    value: DefaultGemLevel::CharacterLevel,
    label: "Match Character Level",
    description: Some(
        "All gems default to their highest valid non-corrupted gem level that your character meets \
         the level requirement for.\n\
         This hides gems with a minimum level requirement above your character level, preventing \
         them from showing up in the dropdown list.",
    ),
};

const LEVEL_ONE: OptionChoice<DefaultGemLevel> = OptionChoice {
    value: DefaultGemLevel::LevelOne,
    label: "Level 1",
    description: Some("All gems default to level 1."),
};

const POE1_DEFAULT_LEVEL_CHOICES: &[OptionChoice<DefaultGemLevel>] = &[
    NORMAL_MAXIMUM,
    CORRUPTED_MAXIMUM,
    AWAKENED_MAXIMUM,
    CHARACTER_LEVEL,
    LEVEL_ONE,
];

const POE2_DEFAULT_LEVEL_CHOICES: &[OptionChoice<DefaultGemLevel>] =
    &[NORMAL_MAXIMUM, CORRUPTED_MAXIMUM, CHARACTER_LEVEL];

const POE1_SUPPORT_TYPE_CHOICES: &[OptionChoice<SupportGemTypes>] = &[
    OptionChoice {
        value: SupportGemTypes::All,
        label: "All",
        description: None,
    },
    OptionChoice {
        value: SupportGemTypes::Normal,
        label: "Non-Exceptional",
        description: None,
    },
    OptionChoice {
        value: SupportGemTypes::Exceptional,
        label: "Exceptional",
        description: None,
    },
];

const POE2_SUPPORT_TYPE_CHOICES: &[OptionChoice<SupportGemTypes>] = &[
    OptionChoice {
        value: SupportGemTypes::All,
        label: "All",
        description: None,
    },
    OptionChoice {
        value: SupportGemTypes::Lineage,
        label: "Lineage",
        description: None,
    },
    OptionChoice {
        value: SupportGemTypes::Normal,
        label: "Non-Lineage",
        description: None,
    },
];

/// All choices for the `Sort gems by DPS:` stat dropdown.
pub const SORT_FIELD_CHOICES: &[OptionChoice<GemSortField>] = &[
    OptionChoice {
        value: GemSortField::FullDps,
        label: "Full DPS",
        description: None,
    },
    OptionChoice {
        value: GemSortField::CombinedDps,
        label: "Combined DPS",
        description: None,
    },
    OptionChoice {
        value: GemSortField::TotalDps,
        label: "Hit DPS",
        description: None,
    },
    OptionChoice {
        value: GemSortField::AverageDamage,
        label: "Average Hit",
        description: None,
    },
    OptionChoice {
        value: GemSortField::TotalDot,
        label: "DoT DPS",
        description: None,
    },
    OptionChoice {
        value: GemSortField::BleedDps,
        label: "Bleed DPS",
        description: None,
    },
    OptionChoice {
        value: GemSortField::IgniteDps,
        label: "Ignite DPS",
        description: None,
    },
    OptionChoice {
        value: GemSortField::TotalPoisonDps,
        label: "Poison DPS",
        description: None,
    },
    OptionChoice {
        value: GemSortField::TotalEhp,
        label: "Effective Hit Pool",
        description: None,
    },
];

/// Valid `Default gem level:` choices for `game`.
#[must_use]
pub const fn default_level_choices(game: Game) -> &'static [OptionChoice<DefaultGemLevel>] {
    match game {
        Game::Poe1 => POE1_DEFAULT_LEVEL_CHOICES,
        Game::Poe2 => POE2_DEFAULT_LEVEL_CHOICES,
    }
}

/// Valid `Show support gems:` choices for `game`.
#[must_use]
pub const fn support_type_choices(game: Game) -> &'static [OptionChoice<SupportGemTypes>] {
    match game {
        Game::Poe1 => POE1_SUPPORT_TYPE_CHOICES,
        Game::Poe2 => POE2_SUPPORT_TYPE_CHOICES,
    }
}

/// Maps a [`GemSortField`] option to its [`GemRankStat`] ranking target.
#[must_use]
pub const fn sort_field_rank_stat(field: GemSortField) -> GemRankStat {
    match field {
        GemSortField::FullDps => GemRankStat::FullDps,
        GemSortField::CombinedDps => GemRankStat::CombinedDps,
        GemSortField::TotalDps => GemRankStat::HitDps,
        GemSortField::AverageDamage => GemRankStat::AverageHit,
        GemSortField::TotalDot => GemRankStat::Dot,
        GemSortField::BleedDps => GemRankStat::Bleed,
        GemSortField::IgniteDps => GemRankStat::Ignite,
        GemSortField::TotalPoisonDps => GemRankStat::Poison,
        GemSortField::TotalEhp => GemRankStat::Ehp,
    }
}

#[cfg(test)]
mod tests {
    use pob_build::GemRankStat;
    use pob_core::Game;
    use pob_core::build_xml::{DefaultGemLevel, GemSortField, SupportGemTypes};

    use super::{
        SORT_FIELD_CHOICES, default_level_choices, sort_field_rank_stat, support_type_choices,
    };

    #[test]
    fn exposes_game_specific_option_lists_and_stat_mappings() {
        assert_eq!(default_level_choices(Game::Poe1).len(), 5);
        assert_eq!(default_level_choices(Game::Poe2).len(), 3);
        assert_eq!(
            default_level_choices(Game::Poe1)[4].value,
            DefaultGemLevel::LevelOne
        );
        assert_eq!(
            support_type_choices(Game::Poe1)[2].value,
            SupportGemTypes::Exceptional
        );
        assert_eq!(
            support_type_choices(Game::Poe2)[1].value,
            SupportGemTypes::Lineage
        );
        assert_eq!(SORT_FIELD_CHOICES.len(), 9);
        assert_eq!(
            sort_field_rank_stat(GemSortField::TotalEhp),
            GemRankStat::Ehp
        );
    }
}
