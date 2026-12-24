//! The groups of the stats list: a stat is found by its subject, not by its place in one long
//! list.

use std::collections::HashSet;

use pob_build::{SidebarBlocks, SidebarRow, SidebarView};
use rubigo::IconName;

/// The main damage number, which the first of these that the build has shows large.
const MAIN_DAMAGE: [&str; 5] = [
    "FullDPS",
    "CombinedDPS",
    "TotalDPS",
    "TotalDot",
    "CombinedAvg",
];
/// The main survival number.
const MAIN_SURVIVAL: [&str; 1] = ["TotalEHP"];
/// Text in the name of an output about survival.
const SURVIVAL: [&str; 14] = [
    "TotalEHP",
    "HitTaken",
    "TotalTakenHit",
    "Evasion",
    "Evade",
    "Deflect",
    "Armour",
    "PhysicalDamageReduction",
    "BlockChance",
    "DodgeChance",
    "SuppressionChance",
    "Resist",
    "GuardAbsorb",
    "MovementSpeed",
];
/// The start of the name of an output about a resource.
const RESOURCES: [&str; 11] = [
    "Life",
    "Mana",
    "EnergyShield",
    "Ward",
    "Rage",
    "Spirit",
    "Net",
    "TotalBuildDegen",
    "TotalNetRegen",
    "Nightguard",
    "ReservedNightguard",
];
const ATTRIBUTES: [&str; 11] = [
    "Str",
    "Dex",
    "Int",
    "Omni",
    "ReqStr",
    "ReqDex",
    "ReqInt",
    "ReqOmni",
    "Devotion",
    "Tribute",
    "PresenceRadiusMetres",
];

/// The subject of a stat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatGroup {
    Damage,
    Survival,
    Resources,
    Attributes,
}

impl StatGroup {
    pub(crate) const ALL: [Self; 4] = [
        Self::Damage,
        Self::Survival,
        Self::Resources,
        Self::Attributes,
    ];

    /// The group of the output `key`, such as `Life` or `Minion.Life`. The stats of a skill, with
    /// its costs, are in the damage group.
    pub(crate) fn of(key: &str) -> Self {
        let name = output_name(key);
        if ATTRIBUTES.contains(&name) {
            Self::Attributes
        } else if name.contains("Cost") {
            Self::Damage
        } else if SURVIVAL.iter().any(|part| name.contains(part)) {
            Self::Survival
        } else if RESOURCES.iter().any(|start| name.starts_with(start)) {
            Self::Resources
        } else {
            Self::Damage
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Damage => "Damage",
            Self::Survival => "Survival",
            Self::Resources => "Resources",
            Self::Attributes => "Attributes",
        }
    }

    pub(crate) const fn icon(self) -> IconName {
        match self {
            Self::Damage => IconName::Swords,
            Self::Survival => IconName::Shield,
            Self::Resources => IconName::Droplet,
            Self::Attributes => IconName::Activity,
        }
    }

    /// The stats that show large, in the order of preference.
    const fn main_stats(self) -> &'static [&'static str] {
        match self {
            Self::Damage => &MAIN_DAMAGE,
            Self::Survival => &MAIN_SURVIVAL,
            Self::Resources | Self::Attributes => &[],
        }
    }

    /// The position of the main stat of the group in `keys`.
    pub(crate) fn main_position(self, keys: &[&str]) -> Option<usize> {
        self.main_stats()
            .iter()
            .find_map(|stat| keys.iter().position(|key| output_name(key) == *stat))
    }
}

/// The name of the output of `key` without its actor (`Minion.`), its hand (`MainHand.`), and the
/// prefix of a sum of the tree (`Spec:`).
fn output_name(key: &str) -> &str {
    let name = key.rsplit_once('.').map_or(key, |(_, name)| name);
    name.strip_prefix("Spec:").unwrap_or(name)
}

/// The rows of one group.
#[derive(Debug, PartialEq)]
pub(super) struct GroupRows<'a> {
    pub(super) group: StatGroup,
    /// The row that shows large, before the others.
    pub(super) main: Option<&'a SidebarRow>,
    pub(super) rows: Vec<&'a SidebarRow>,
    /// The rows that the build had at the pin and lost.
    pub(super) lost: Vec<&'a SidebarRow>,
}

/// The first damage number of the stats list, with the rows of its actor.
pub(crate) struct MainDamage<'a> {
    pub(crate) row: &'a SidebarRow,
    /// Whether the damage is of the minion, whose stats come first.
    pub(crate) is_minion: bool,
    rows: Vec<&'a SidebarRow>,
}

impl<'a> MainDamage<'a> {
    /// `None` when no actor of `sidebar` deals damage.
    pub(crate) fn of(sidebar: &'a SidebarView) -> Option<Self> {
        let minion = sidebar.minion.iter().map(|blocks| (true, blocks));
        minion
            .chain([(false, &sidebar.player)])
            .find_map(|(is_minion, blocks)| {
                let rows: Vec<_> = blocks.iter().flatten().collect();
                let keys: Vec<_> = rows.iter().map(|row| row.key.as_str()).collect();
                let row = rows[StatGroup::Damage.main_position(&keys)?];
                Some(Self {
                    row,
                    is_minion,
                    rows,
                })
            })
    }

    /// The name of the main output, such as `CombinedDPS`.
    pub(crate) fn output(&self) -> &'a str {
        output_name(&self.row.key)
    }

    /// The first row of the output `name` of the actor.
    pub(crate) fn find(&self, name: &str) -> Option<&'a SidebarRow> {
        self.rows
            .iter()
            .copied()
            .find(|row| output_name(&row.key) == name)
    }

    /// The parts of Full DPS, with the strongest first.
    pub(crate) fn skills(&self) -> impl Iterator<Item = &'a SidebarRow> {
        self.rows
            .iter()
            .copied()
            .filter(|row| row.key.starts_with("SkillDPS:"))
    }
}

/// The rows of `blocks` by group, in the order of `blocks`, with the rows of `pinned` that
/// `is_lost`. A group without rows is left out.
pub(super) fn group_rows<'a>(
    blocks: &'a SidebarBlocks,
    pinned: &'a SidebarBlocks,
    is_lost: impl Fn(&SidebarRow) -> bool,
) -> Vec<GroupRows<'a>> {
    let shown: HashSet<&str> = blocks
        .iter()
        .flatten()
        .map(|row| row.key.as_str())
        .collect();
    let in_group = |blocks: &'a SidebarBlocks, group: StatGroup| {
        blocks
            .iter()
            .flatten()
            .filter(move |row| StatGroup::of(&row.key) == group)
    };
    StatGroup::ALL
        .into_iter()
        .map(|group| {
            let mut rows: Vec<_> = in_group(blocks, group).collect();
            let keys: Vec<_> = rows.iter().map(|row| row.key.as_str()).collect();
            let main = group.main_position(&keys).map(|index| rows.remove(index));
            let lost = in_group(pinned, group)
                .filter(|row| !shown.contains(row.key.as_str()) && is_lost(row))
                .collect();
            GroupRows {
                group,
                main,
                rows,
                lost,
            }
        })
        .filter(|group| group.main.is_some() || !group.rows.is_empty() || !group.lost.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::baseline::tests::row;
    use super::{StatGroup, group_rows};

    #[test]
    fn a_stat_is_in_the_group_of_its_subject() {
        for (group, keys) in [
            (
                StatGroup::Damage,
                &[
                    "TotalDPS",
                    "Minion.CombinedDPS",
                    "ManaPerSecondCost",
                    "LifePercentCost",
                    "ReservationDPS",
                    "MainHand.Accuracy",
                    "CombinedAvgToMonsterLife",
                    "SkillDPS:0",
                ][..],
            ),
            (
                StatGroup::Survival,
                &[
                    "TotalEHP",
                    "FireMaximumHitTaken",
                    "Spec:EvasionInc",
                    "MeleeEvadeChance",
                    "ChaosResist:Immune",
                    "EffectiveSpellSuppressionChance",
                    "EffectiveMovementSpeedMod",
                ],
            ),
            (
                StatGroup::Resources,
                &[
                    "Life",
                    "Minion.Life",
                    "Spec:ManaInc",
                    "SpiritUnreserved",
                    "NetLifeRegen",
                    "WardRegenRecovery",
                ],
            ),
            (StatGroup::Attributes, &["Str", "ReqInt", "Tribute"]),
        ] {
            for key in keys {
                assert_eq!(StatGroup::of(key), group, "{key}");
            }
        }
    }

    #[test]
    fn a_group_starts_with_its_main_stat_and_ends_with_the_lost_rows() {
        let blocks = vec![
            vec![row("Speed"), row("TotalDPS"), row("CombinedDPS")],
            vec![row("Life")],
        ];
        let pinned = vec![vec![row("BleedDPS"), row("Speed"), row("PoisonDPS")]];
        let groups = group_rows(&blocks, &pinned, |row| row.key == "BleedDPS");
        let keys = |rows: &[&pob_build::SidebarRow]| {
            rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>()
        };
        assert_eq!(groups.len(), 2, "a group without rows does not show");
        assert_eq!(groups[0].group, StatGroup::Damage);
        assert_eq!(
            groups[0].main.map(|row| row.key.as_str()),
            Some("CombinedDPS")
        );
        assert_eq!(keys(&groups[0].rows), ["Speed", "TotalDPS"]);
        assert_eq!(keys(&groups[0].lost), ["BleedDPS"]);
        assert_eq!(groups[1].group, StatGroup::Resources);
        assert_eq!(groups[1].main, None);
    }
}
