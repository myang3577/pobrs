//! What a Timeless Jewel can do to the passives that it conquers. The seed of a jewel decides which
//! of it a passive gets, and the finder of the Tree page searches the seeds.

use std::collections::HashSet;

use pob_build::{GameData, timeless_conqueror};
use pob_data_gen::game_data::{
    LegionNodeDef, LegionTarget, TimelessConquerorDef, TimelessJewelTypeDef,
};

use crate::database::entries::{item_lines, title_case};
use crate::database::{DetailSection, SectionBody};

/// The line that each Timeless Jewel has.
const HISTORIC: &str = "Limited to: 1 Historic";
/// The notables that Glorious Vanity makes of bonuses instead of stats of their own.
const MIXED_NOTABLES: [&str; 2] = ["vaal_notable_random_offense", "vaal_notable_random_defence"];

/// What a conquered passive becomes or gets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ConqueredPassive {
    /// The name of the new passive, or the passives that get a bonus. `None` for one of many
    /// bonuses, whose lines say everything.
    pub name: Option<String>,
    /// More about the name, for example the conqueror of a keystone.
    pub note: Option<String>,
    /// The stats.
    pub lines: Vec<String>,
}

impl ConqueredPassive {
    /// The passive that `def` puts in the place of another one.
    fn replacement(def: &LegionNodeDef) -> Self {
        let lines = if MIXED_NOTABLES.contains(&def.id.as_str()) {
            vec!["3 or 4 random bonuses".to_owned()]
        } else {
            def.stat_lines.clone()
        };
        Self {
            name: Some(def.name.trim().to_owned()),
            note: None,
            lines,
        }
    }

    /// The bonus that `def` adds to a passive.
    fn bonus(def: &LegionNodeDef) -> Self {
        Self {
            lines: def.stat_lines.clone(),
            ..Self::default()
        }
    }
}

/// The jewel type of a unique item with its conquerors, in the order of the item.
struct Jewel<'a> {
    game_data: &'a GameData,
    kind: &'a TimelessJewelTypeDef,
    conquerors: Vec<&'static TimelessConquerorDef>,
}

impl<'a> Jewel<'a> {
    /// The jewel with the item text `raw`. `None` for another unique item.
    fn read(game_data: &'a GameData, raw: &str) -> Option<Self> {
        if !raw.contains(HISTORIC) {
            return None;
        }
        let lines = item_lines(raw).into_iter();
        let conquerors: Vec<_> = lines
            .filter_map(|line| timeless_conqueror(game_data.game, &line))
            .collect();
        let kind = game_data
            .data
            .timeless_jewel_type(conquerors.first()?.jewel_type)?;
        Some(Self {
            game_data,
            kind,
            conquerors,
        })
    }

    /// The Legion passives of `all` that change the passives of `target`, by name.
    fn passives(&self, all: &'a [LegionNodeDef], target: LegionTarget) -> Vec<&'a LegionNodeDef> {
        let mut passives: Vec<_> = all
            .iter()
            .filter(|def| def.target() == target && self.kind.has_passive(def))
            .collect();
        passives.sort_by_key(|def| def.name.as_str());
        passives
    }

    fn replacements(&self, target: LegionTarget) -> Vec<&'a LegionNodeDef> {
        self.passives(&self.game_data.data.legion.nodes, target)
    }

    fn additions(&self, target: LegionTarget) -> Vec<&'a LegionNodeDef> {
        self.passives(&self.game_data.data.legion.additions, target)
    }

    /// The keystone of each conqueror, the ones that no new jewel has last.
    fn keystones(&self) -> Vec<ConqueredPassive> {
        let conquerors = self.conquerors.iter().copied();
        let (current, old): (Vec<&TimelessConquerorDef>, Vec<_>) =
            conquerors.partition(|conqueror| conqueror.is_current);
        let conquerors = current.into_iter().chain(old);
        conquerors
            .filter_map(|conqueror| {
                let (index, version) = conqueror.keystone;
                let data = &self.game_data.data;
                let keystone = data.timeless_keystone(conqueror.jewel_type, index, version)?;
                let name = title_case(conqueror.name);
                Some(ConqueredPassive {
                    note: Some(if conqueror.is_current {
                        name
                    } else {
                        format!("{name}, old version")
                    }),
                    ..ConqueredPassive::replacement(keystone)
                })
            })
            .collect()
    }

    /// The change of the small passives, when it is the same for each seed.
    fn fixed_small_passives(&self) -> Vec<ConqueredPassive> {
        let targets = [LegionTarget::AttributePassive, LegionTarget::SmallPassive];
        let [attribute, small] = targets.map(|target| {
            let replacements = self.replacements(target).into_iter().map(|def| (def, true));
            let additions = self.additions(target).into_iter().map(|def| (def, false));
            replacements.chain(additions).collect::<Vec<_>>()
        });
        let label = if attribute.is_empty() {
            "Small passives"
        } else {
            "Other small passives"
        };
        let rows = attribute.into_iter().map(|row| ("Attribute passives", row));
        let rows = rows.chain(small.into_iter().map(|row| (label, row)));
        rows.map(|(label, (def, is_replacement))| ConqueredPassive {
            name: Some(label.to_owned()),
            note: Some(if is_replacement {
                format!("Become {}", def.name)
            } else {
                "Added to their stats".to_owned()
            }),
            lines: if def.stat_lines.is_empty() {
                vec!["No stats".to_owned()]
            } else {
                def.stat_lines.clone()
            },
        })
        .collect()
    }

    fn sections(&self) -> Vec<DetailSection> {
        let replacements = |target| -> Vec<_> {
            let passives = self.replacements(target).into_iter();
            passives.map(ConqueredPassive::replacement).collect()
        };
        let additions = |target| -> Vec<_> {
            let passives = self.additions(target).into_iter();
            passives.map(ConqueredPassive::bonus).collect()
        };
        let small = replacements(LegionTarget::SmallPassive);
        // One small passive is the same for each seed.
        let small = if small.len() > 1 {
            [
                ("New small passives", small),
                // Only Glorious Vanity has them, for the notables without stats of their own.
                (
                    "Bonuses of Might of the Vaal and Legacy of the Vaal",
                    additions(LegionTarget::SmallPassive),
                ),
            ]
        } else {
            [
                ("Small passives", self.fixed_small_passives()),
                ("", Vec::new()),
            ]
        };
        [
            ("Keystones", self.keystones()),
            ("New notables", replacements(LegionTarget::Notable)),
            (
                "New ascendancy notables",
                replacements(LegionTarget::AscendancyNotable),
            ),
            ("Bonuses for notables", additions(LegionTarget::Notable)),
        ]
        .into_iter()
        .chain(small)
        .filter_map(|(title, rows)| section(title, rows))
        .collect()
    }
}

/// The section `title` with each of `rows` once. `None` without a row.
fn section(title: &str, mut rows: Vec<ConqueredPassive>) -> Option<DetailSection> {
    let mut seen = HashSet::new();
    rows.retain(|row| seen.insert(row.clone()));
    (!rows.is_empty()).then(|| DetailSection {
        title: title.to_owned(),
        body: SectionBody::Conquered(rows),
    })
}

/// What the unique item with the text `raw` does to passives. Empty when it is not a Timeless
/// Jewel.
pub(in crate::database) fn sections(game_data: &GameData, raw: &str) -> Vec<DetailSection> {
    Jewel::read(game_data, raw).map_or_default(|jewel| jewel.sections())
}

/// The names and the stats of [`sections`], which a search finds.
pub(in crate::database) fn search_lines(game_data: &GameData, raw: &str) -> Vec<String> {
    let sections = sections(game_data, raw).into_iter();
    let rows = sections.flat_map(|section| match section.body {
        SectionBody::Conquered(rows) => rows,
        _ => Vec::new(),
    });
    rows.flat_map(|row| row.name.into_iter().chain(row.note).chain(row.lines))
        .collect()
}
