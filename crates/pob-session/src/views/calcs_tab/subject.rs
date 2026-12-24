//! The subjects of the Calcs tab, which group the sections of upstream.

use pob_build::{CalcRowView, CalcSectionView, TextSpan};

/// A subject of the Calcs tab. Each section belongs to one subject.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CalcSubject {
    /// The hits and the damage over time of the skill.
    #[default]
    Damage,
    /// The rate and the accuracy of the skill.
    Speed,
    /// Critical hits.
    Crits,
    /// Ailments that the skill inflicts.
    Ailments,
    /// The other stats of the skill.
    Skill,
    /// The damage that the character takes and survives.
    DamageTaken,
    /// Elemental and chaos resistances.
    Resistances,
    /// Armour, evasion, avoidance, and the other defenses.
    Defense,
    /// Life, mana, spirit, and their recovery.
    LifeAndMana,
    /// Energy shield and ward.
    EnergyShield,
    /// Strength, dexterity, and intelligence.
    Attributes,
    /// Charges and rage.
    Charges,
    /// Flasks and tinctures.
    Flasks,
    /// The buffs, the curses, and the debuffs that apply. No section of upstream has them.
    Effects,
}

/// The sections of each subject, by the section id of upstream.
const SECTIONS: [(CalcSubject, &[&str]); 14] = [
    (
        CalcSubject::Damage,
        &["HitDamage", "Dot", "Warcries", "Pacts"],
    ),
    (CalcSubject::Speed, &["Speed", "HitChance"]),
    (CalcSubject::Crits, &["Crit"]),
    (
        CalcSubject::Ailments,
        &[
            "Bleed",
            "Poison",
            "Ignite",
            "EleAilments",
            "Impale",
            "Decay",
            "DecayDebuff",
        ],
    ),
    (CalcSubject::Skill, &["SkillTypeStats", "MiscEffects"]),
    (CalcSubject::DamageTaken, &["DamageTaken"]),
    (CalcSubject::Resistances, &["Resist"]),
    (
        CalcSubject::Defense,
        &["Armour", "Evasion", "DamageAvoidance", "MiscDefences"],
    ),
    (
        CalcSubject::LifeAndMana,
        &["Life", "Mana", "Spirit", "LeechGain"],
    ),
    (CalcSubject::EnergyShield, &["EnergyShield", "Ward"]),
    (CalcSubject::Attributes, &["Attributes"]),
    (CalcSubject::Charges, &["Charges", "Rage"]),
    (CalcSubject::Flasks, &["Flasks"]),
    (CalcSubject::Effects, &[]),
];

/// Label of the row with the damage per second of the skill.
const SKILL_DPS: &str = "Skill DPS";
/// Upstream color names of the rows of the resistances, in order.
const RESISTANCE_COLORS: [&str; 4] = ["FIRE", "COLD", "LIGHTNING", "CHAOS"];

impl CalcSubject {
    /// Every subject, in the order of the list.
    pub const ALL: [Self; SECTIONS.len()] = {
        let mut all = [Self::Damage; SECTIONS.len()];
        let mut index = 0;
        while index < SECTIONS.len() {
            all[index] = SECTIONS[index].0;
            index += 1;
        }
        all
    };

    /// The name in the list.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Damage => "Damage",
            Self::Speed => "Speed and accuracy",
            Self::Crits => "Critical hits",
            Self::Ailments => "Ailments",
            Self::Skill => "Skill stats",
            Self::DamageTaken => "Damage taken",
            Self::Resistances => "Resistances",
            Self::Defense => "Defense",
            Self::LifeAndMana => "Life and mana",
            Self::EnergyShield => "Energy shield",
            Self::Attributes => "Attributes",
            Self::Charges => "Charges and rage",
            Self::Flasks => "Flasks",
            Self::Effects => "Buffs and curses",
        }
    }

    /// The subject of the section with the id `section`, if it is known.
    fn known(section: &str) -> Option<Self> {
        SECTIONS
            .iter()
            .find(|(_, sections)| sections.contains(&section))
            .map(|(subject, _)| *subject)
    }

    /// The subject of the section with the id `section`. A section that a new upstream version
    /// adds shows with the stats of the skill.
    #[must_use]
    pub fn of(section: &str) -> Self {
        Self::known(section).unwrap_or(Self::Skill)
    }

    /// The sections of the subject, in its order. Sections that are not known come last.
    #[must_use]
    pub fn sections(self, sections: &[CalcSectionView]) -> Vec<&CalcSectionView> {
        let known = SECTIONS.iter().find(|(subject, _)| *subject == self);
        let order = known.map_or(&[][..], |(_, ids)| *ids);
        let mut own: Vec<_> = sections
            .iter()
            .filter(|section| Self::of(&section.id) == self)
            .collect();
        own.sort_by_key(|section| {
            let place = order.iter().position(|id| *id == section.id);
            place.unwrap_or(order.len())
        });
        own
    }

    /// The main value of the subject, which the list shows. Empty when no single value stands for
    /// the subject.
    #[must_use]
    pub fn value(self, sections: &[CalcSectionView]) -> Vec<TextSpan> {
        let first = |id: &str| sections.iter().find(|section| section.id == id);
        let summary = |id: &str| {
            first(id)
                .and_then(|section| {
                    section
                        .sub_sections
                        .iter()
                        .map(|sub| &sub.extra)
                        .find(|extra| !extra.is_empty())
                })
                .cloned()
                .unwrap_or_default()
        };
        match self {
            Self::Damage => first("HitDamage").map_or_default(skill_dps),
            Self::Speed => summary("Speed"),
            Self::Crits => summary("Crit"),
            Self::DamageTaken => summary("DamageTaken"),
            Self::Resistances => first("Resist").map_or_default(resistances),
            Self::LifeAndMana => summary("Life"),
            Self::EnergyShield => summary("EnergyShield"),
            Self::Attributes => summary("Attributes"),
            Self::Charges => summary("Charges"),
            Self::Ailments | Self::Skill | Self::Defense | Self::Flasks | Self::Effects => {
                Vec::new()
            }
        }
    }
}

/// The rows of `section`.
fn rows(section: &CalcSectionView) -> impl Iterator<Item = &CalcRowView> {
    section.sub_sections.iter().flat_map(|sub| &sub.rows)
}

fn skill_dps(section: &CalcSectionView) -> Vec<TextSpan> {
    rows(section)
        .find(|row| row.label.as_deref() == Some(SKILL_DPS))
        .and_then(|row| row.cells.first())
        .map_or_default(|cell| cell.text.clone())
}

/// The resistances without the amounts over the caps, each in the color of its damage type.
fn resistances(section: &CalcSectionView) -> Vec<TextSpan> {
    let mut spans = Vec::new();
    for (row, color) in rows(section).zip(RESISTANCE_COLORS) {
        let Some(value) = row.cells.first().and_then(|cell| cell.text.first()) else {
            continue;
        };
        if !spans.is_empty() {
            spans.push(TextSpan {
                text: "/".to_owned(),
                color: None,
            });
        }
        let amount = value.text.split('%').next().unwrap_or_default();
        spans.push(TextSpan {
            text: amount.to_owned(),
            color: Some(color.to_owned()),
        });
    }
    spans
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use pob_build::CalcSubSectionView;
    use pob_core::Game;
    use pob_data_gen::display::DisplayData;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn each_section_of_both_games_belongs_to_one_subject() -> TestResult {
        let listed: Vec<&str> = SECTIONS.iter().flat_map(|(_, ids)| *ids).copied().collect();
        let unique: HashSet<&str> = listed.iter().copied().collect();
        assert_eq!(listed.len(), unique.len(), "a section has one subject");

        let mut shipped = HashSet::new();
        for game in [Game::Poe1, Game::Poe2] {
            let path = pob_fixtures::workspace_data_dir().join(format!("display-{game}.json"));
            let data = DisplayData::from_path(&path)?;
            for section in data.calc_sections {
                let known = CalcSubject::known(&section.id);
                assert!(known.is_some(), "{game}: {} has no subject", section.id);
                shipped.insert(section.id);
            }
        }
        let gone: Vec<&str> = listed
            .into_iter()
            .filter(|id| !shipped.contains(*id))
            .collect();
        assert_eq!(gone, [""; 0], "neither game has these sections");
        Ok(())
    }

    fn text(value: &str) -> Vec<TextSpan> {
        vec![TextSpan {
            text: value.to_owned(),
            color: None,
        }]
    }

    fn row(label: &str, value: &str) -> CalcRowView {
        CalcRowView {
            label: Some(label.to_owned()),
            color: None,
            cells: vec![pob_build::CalcCellView {
                text: text(value),
                id: None,
            }],
        }
    }

    fn section(id: &str, extra: &str, rows: Vec<CalcRowView>) -> CalcSectionView {
        CalcSectionView {
            id: id.to_owned(),
            width: 1,
            group: 1,
            color: String::new(),
            sub_sections: vec![CalcSubSectionView {
                id: id.to_owned(),
                label: id.to_owned(),
                extra: if extra.is_empty() {
                    Vec::new()
                } else {
                    text(extra)
                },
                collapsed: false,
                col_width: None,
                rows,
            }],
        }
    }

    #[test]
    fn the_sections_have_the_order_of_the_subject() {
        let sections = [
            "LeechGain",
            "Crit",
            "NewSection",
            "Mana",
            "Life",
            "MiscEffects",
        ]
        .map(|id| section(id, "", Vec::new()));
        let ids = |subject: CalcSubject| -> Vec<&str> {
            let own = subject.sections(&sections);
            own.into_iter().map(|section| section.id.as_str()).collect()
        };
        assert_eq!(ids(CalcSubject::LifeAndMana), ["Life", "Mana", "LeechGain"]);
        assert_eq!(ids(CalcSubject::Skill), ["MiscEffects", "NewSection"]);
    }

    #[test]
    fn a_subject_shows_its_main_value() {
        let sections = [
            section("HitDamage", "1 to 2", vec![row("Skill DPS", "300")]),
            section("Life", "40/50", Vec::new()),
            section(
                "Resist",
                "75+5/60+0",
                vec![
                    row("Fire Resist", "75% (+5%)"),
                    row("Cold Resist", "60% (+0%)"),
                ],
            ),
        ];
        let value = |subject: CalcSubject| -> String {
            subject
                .value(&sections)
                .iter()
                .map(|span| span.text.as_str())
                .collect()
        };
        assert_eq!(value(CalcSubject::Damage), "300");
        assert_eq!(value(CalcSubject::LifeAndMana), "40/50");
        assert_eq!(value(CalcSubject::Resistances), "75/60");
        assert_eq!(value(CalcSubject::Crits), "");
        assert_eq!(value(CalcSubject::Ailments), "");
    }
}
