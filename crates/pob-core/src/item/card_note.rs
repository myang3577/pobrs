//! What an item card shows below a modifier line: the bonuses of a `PoE` 2 affinity and the
//! Wildwood Empowerments of the equipped charms (`ItemsTabClass:AddItemTooltip`), and the
//! reminder texts of a `PoE` 1 modifier.

/// A stat line of a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteStat {
    /// The stat line.
    pub text: String,
    /// Whether the calculation reads the whole line.
    pub supported: bool,
}

/// The note below a modifier line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardNote {
    /// The bonuses of an affinity (`Grants Lesser Agility Affinity`): bonus `n` (from 1) needs
    /// `n` equipped items with a modifier of `tag`. A bonus without a stat line has an empty
    /// line.
    Affinity {
        /// The modifier tag that counts the items, such as `energy_shield`.
        tag: String,
        /// The bonuses in order.
        bonuses: Vec<NoteStat>,
        /// The number of equipped items with a modifier of `tag`.
        item_count: u32,
    },
    /// The Wildwood Empowerments of the equipped charms, by charm name.
    CharmEmpowerments(Vec<(String, Vec<NoteStat>)>),
    /// The reminder texts of the stat description of the line, which the game shows while Alt is
    /// held. A text can have line breaks (`\n`).
    Reminders(Vec<String>),
}

/// The color of a line of a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteTone {
    /// Grey text: a heading, or a bonus that the build does not get.
    Muted,
    /// A bonus that the build gets.
    Magic,
    /// A stat line that the calculation does not read.
    Unsupported,
    /// A line of a reminder text, which shows only while Alt is held.
    Reminder,
}

/// A line of a note as the card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteLine {
    /// The text.
    pub text: String,
    /// The byte where the stat line or the reminder starts, after a label such as `2: `.
    pub stat_start: usize,
    /// The color.
    pub tone: NoteTone,
}

impl NoteLine {
    /// A line of `text` without a label.
    const fn new(text: String, tone: NoteTone) -> Self {
        Self {
            text,
            stat_start: 0,
            tone,
        }
    }

    /// The stat line `stat` after `label: `.
    fn labeled(label: &str, stat: &str, tone: NoteTone) -> Self {
        let text = format!("{label}: {stat}");
        Self {
            stat_start: text.len() - stat.len(),
            text,
            tone,
        }
    }
}

/// `energy_shield` as `Energy shield`.
fn tag_label(tag: &str) -> String {
    let text = tag.replace('_', " ");
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

impl CardNote {
    /// The lines that the card shows.
    #[must_use]
    pub fn lines(&self) -> Vec<NoteLine> {
        match self {
            Self::Affinity {
                tag,
                bonuses,
                item_count,
            } => {
                let heading = format!(
                    "Per Equipped Item with a {} modifier ({item_count}):",
                    tag_label(tag)
                );
                let bonuses = (1_u32..)
                    .zip(bonuses)
                    .filter(|(_, bonus)| !bonus.text.is_empty());
                std::iter::once(NoteLine::new(heading, NoteTone::Muted))
                    .chain(bonuses.map(|(index, bonus)| {
                        let tone = if !bonus.supported {
                            NoteTone::Unsupported
                        } else if index <= *item_count {
                            NoteTone::Magic
                        } else {
                            NoteTone::Muted
                        };
                        NoteLine::labeled(&index.to_string(), &bonus.text, tone)
                    }))
                    .collect()
            }
            Self::CharmEmpowerments(charms) => {
                let heading = if charms.is_empty() {
                    "No equipped Charms grant Empowerment"
                } else {
                    "From your Charms:"
                };
                std::iter::once(NoteLine::new(heading.to_owned(), NoteTone::Muted))
                    .chain(charms.iter().flat_map(|(name, stats)| {
                        stats.iter().map(move |stat| {
                            let tone = if stat.supported {
                                NoteTone::Magic
                            } else {
                                NoteTone::Unsupported
                            };
                            NoteLine::labeled(name, &stat.text, tone)
                        })
                    }))
                    .collect()
            }
            Self::Reminders(texts) => texts
                .iter()
                .flat_map(|text| text.split('\n'))
                .map(|text| NoteLine::new(text.to_owned(), NoteTone::Reminder))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CardNote, NoteLine, NoteStat, NoteTone};

    fn stat(text: &str, supported: bool) -> NoteStat {
        NoteStat {
            text: text.to_owned(),
            supported,
        }
    }

    fn line(text: &str, tone: NoteTone) -> NoteLine {
        NoteLine::new(text.to_owned(), tone)
    }

    #[test]
    fn an_affinity_shows_the_bonuses_that_the_equipped_items_reach() {
        let note = CardNote::Affinity {
            tag: "energy_shield".to_owned(),
            bonuses: vec![
                stat("+10 to maximum Energy Shield", true),
                stat("", true),
                stat("Gain a rare thing", false),
                stat("+20 to maximum Energy Shield", true),
            ],
            item_count: 3,
        };
        assert_eq!(
            note.lines(),
            [
                line(
                    "Per Equipped Item with a Energy shield modifier (3):",
                    NoteTone::Muted
                ),
                NoteLine::labeled("1", "+10 to maximum Energy Shield", NoteTone::Magic),
                NoteLine::labeled("3", "Gain a rare thing", NoteTone::Unsupported),
                NoteLine::labeled("4", "+20 to maximum Energy Shield", NoteTone::Muted),
            ]
        );
    }

    #[test]
    fn charm_empowerments_name_their_charm_or_say_that_none_grant_one() {
        let note = CardNote::CharmEmpowerments(vec![(
            "Ruby Charm".to_owned(),
            vec![stat("+20% to Fire Resistance", true)],
        )]);
        assert_eq!(
            note.lines(),
            [
                line("From your Charms:", NoteTone::Muted),
                NoteLine::labeled("Ruby Charm", "+20% to Fire Resistance", NoteTone::Magic),
            ]
        );
        assert_eq!(
            CardNote::CharmEmpowerments(Vec::new()).lines(),
            [line(
                "No equipped Charms grant Empowerment",
                NoteTone::Muted
            )]
        );
    }

    #[test]
    fn reminders_show_one_line_for_each_line_of_their_texts() {
        let note = CardNote::Reminders(vec![
            "(Fortify grants 20% less damage taken from Hits)".to_owned(),
            "(First line\nSecond line)".to_owned(),
        ]);
        assert_eq!(
            note.lines(),
            [
                line(
                    "(Fortify grants 20% less damage taken from Hits)",
                    NoteTone::Reminder
                ),
                line("(First line", NoteTone::Reminder),
                line("Second line)", NoteTone::Reminder),
            ]
        );
    }
}
